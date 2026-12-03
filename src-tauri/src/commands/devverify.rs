//! M5 开发验证 —— HTTP 健康探测(§8.3.3 / §8.4)。
//!
//! 只做单次探测:配置端口 → 实际监听 → HTTP 状态。
//! 不做:固定 sleep 后宣称成功、静默切换端口、读取响应正文中的秘密。

use std::time::{Duration, Instant};

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct HttpProbe {
    pub url: String,
    pub ok: bool,
    /// HTTP 状态码;连接失败时为 None
    pub status: Option<u16>,
    pub latency_ms: u64,
    pub error: Option<String>,
}

/// 探测一个 HTTP 端点是否可用。
///
/// `expect_status`:允许的状态码列表,空则按 2xx/3xx 判定。
#[tauri::command]
pub async fn dev_http_probe(
    url: String,
    timeout_ms: Option<u64>,
    expect_status: Option<Vec<u16>>,
) -> Result<HttpProbe, String> {
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return Err("仅允许 http/https 探测".into());
    }
    // 只允许本机回环,避免变成任意出网探针
    let host_ok = url.starts_with("http://127.0.0.1")
        || url.starts_with("http://localhost")
        || url.starts_with("https://127.0.0.1")
        || url.starts_with("https://localhost")
        || url.starts_with("http://[::1]");
    if !host_ok {
        return Err("仅允许探测本机地址".into());
    }

    let timeout = Duration::from_millis(timeout_ms.unwrap_or(3000).clamp(200, 30_000));
    let started = Instant::now();

    let client = reqwest::Client::builder()
        .timeout(timeout)
        .no_proxy()
        .build()
        .map_err(|e| format!("构造客户端失败: {e}"))?;

    let result = client.get(&url).send().await;
    let latency_ms = started.elapsed().as_millis() as u64;

    // 回环地址族兜底:Vite 默认 host 是 `localhost`,Windows 上常只绑定 `::1`;
    // 只探 `127.0.0.1` 会误报"连接失败: error sending request"(实测缺陷)。
    if result.is_err()
        && let Some(alt) = fallback_loopback(&url)
        && let Ok(resp) = client.get(&alt).send().await
    {
        let status = resp.status().as_u16();
        let ok = match &expect_status {
            Some(list) if !list.is_empty() => list.contains(&status),
            _ => (200..400).contains(&status),
        };
        return Ok(HttpProbe {
            url: alt,
            ok,
            status: Some(status),
            latency_ms: started.elapsed().as_millis() as u64,
            error: None,
        });
    }

    match result {
        Ok(resp) => {
            let status = resp.status().as_u16();
            let ok = match &expect_status {
                Some(list) if !list.is_empty() => list.contains(&status),
                _ => (200..400).contains(&status),
            };
            Ok(HttpProbe {
                url,
                ok,
                status: Some(status),
                latency_ms,
                error: None,
            })
        }
        Err(e) => Ok(HttpProbe {
            url,
            ok: false,
            status: None,
            latency_ms,
            error: Some(e.to_string()),
        }),
    }
}

/// 回环地址族互相兜底:IPv4 ↔ IPv6。
///
/// `localhost` 不做映射(reqwest 会自行逐个尝试解析结果)。
fn fallback_loopback(url: &str) -> Option<String> {
    if url.starts_with("http://127.0.0.1") {
        Some(url.replacen("http://127.0.0.1", "http://[::1]", 1))
    } else if url.starts_with("https://127.0.0.1") {
        Some(url.replacen("https://127.0.0.1", "https://[::1]", 1))
    } else if url.starts_with("http://[::1]") {
        Some(url.replacen("http://[::1]", "http://127.0.0.1", 1))
    } else if url.starts_with("https://[::1]") {
        Some(url.replacen("https://[::1]", "https://127.0.0.1", 1))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    /// 服务只绑 `::1` 时,探 `127.0.0.1` 必须回退到 `[::1]` 而不是误报连接失败。
    #[tokio::test]
    async fn probe_falls_back_to_ipv6_loopback() {
        let listener = match std::net::TcpListener::bind("[::1]:0") {
            Ok(l) => l,
            Err(e) => {
                eprintln!("跳过: 环境不支持 IPv6 回环 ({e})");
                return;
            }
        };
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            if let Ok((mut s, _)) = listener.accept() {
                let mut buf = [0u8; 1024];
                let _ = s.read(&mut buf);
                let _ = s.write_all(
                    b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok",
                );
            }
        });

        let probe = dev_http_probe(format!("http://127.0.0.1:{port}/"), Some(3000), None)
            .await
            .unwrap();
        assert!(probe.ok, "应回退到 [::1] 成功: {probe:?}");
        assert_eq!(probe.status, Some(200));
        assert!(probe.url.contains("[::1]"), "返回的 url 应是实际成功的地址");
    }
}
