//! 渲染采集:用应用内隐藏 WebView 打开 dev server,取回 console / 溢出 / 关键元素 / a11y。
//!
//! 设计取舍:
//! - 不走 CDP,也不引入 Playwright:复用已打包的 WebView2;
//! - 数据回传不依赖 IPC 权限:采集脚本把结果编码进 `document.title`,Rust 侧轮询读取;
//! - axe-core 随安装包内置(MPL-2.0,见 NOTICE),只在采集时注入,不进前端首屏 bundle;
//! - 隐藏窗口默认不截图(隐藏窗口截图为黑屏);需要截图时传 `capture=true` 短暂显示后截取。

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::probe_scripts::{AXE_RUN_JS, AXE_SRC, COLLECT_JS, HOOK_JS};

/// 三档视口(与设计契约一致)。
pub const VIEWPORTS: [u32; 3] = [1280, 768, 420];

/// 串行化预览采集:每次 probe 都会实例化一个 WebView2,并发会显著抬升内存;
/// 只读工具可以并发调度,这里用全局锁把窗口创建串起来。
static PROBE_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ViewportReport {
    pub width: u32,
    pub overflow: Vec<String>,
    pub counts: Value,
    pub states: Value,
    pub a11y: Vec<Value>,
    pub text_sample: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ProbeReport {
    pub url: String,
    pub title: String,
    pub viewports: Vec<ViewportReport>,
    pub console_errors: Vec<String>,
    /// axe-core 结果;未注入/失败时为 None
    pub a11y: Option<Value>,
    /// 采集环境说明(隐藏窗口 / 截图路径 / 降级原因)
    pub notes: Vec<String>,
    pub screenshot: Option<String>,
}

impl ProbeReport {
    /// 供工具结果使用的紧凑文本。
    pub fn to_text(&self) -> String {
        let mut out = Vec::new();
        out.push(format!("[probe] url={} title={}", self.url, self.title));
        for v in &self.viewports {
            let states = &v.states;
            out.push(format!(
                "- {}px: overflow={} counts(buttons={}, inputs={}, headings={}, images={}) states(empty={}, loading={}, error={}, success={})",
                v.width,
                if v.overflow.is_empty() { "无".to_string() } else { v.overflow.join(" | ") },
                v.counts.get("buttons").map(|x| x.to_string()).unwrap_or_default(),
                v.counts.get("inputs").map(|x| x.to_string()).unwrap_or_default(),
                v.counts.get("headings").map(|x| x.to_string()).unwrap_or_default(),
                v.counts.get("images").map(|x| x.to_string()).unwrap_or_default(),
                states.get("empty").map(|x| x.to_string()).unwrap_or_default(),
                states.get("loading").map(|x| x.to_string()).unwrap_or_default(),
                states.get("error").map(|x| x.to_string()).unwrap_or_default(),
                states.get("success").map(|x| x.to_string()).unwrap_or_default(),
            ));
        }
        let errors: Vec<String> = self
            .console_errors
            .iter()
            .take(10)
            .map(|e| e.chars().take(220).collect())
            .collect();
        out.push(format!(
            "[console-errors] {} 条{}",
            self.console_errors.len(),
            if errors.is_empty() {
                String::new()
            } else {
                format!(":{}", errors.join(" || "))
            }
        ));
        match &self.a11y {
            Some(v) if v.get("available").and_then(Value::as_bool) == Some(true) => {
                let list = v
                    .get("violations")
                    .and_then(Value::as_array)
                    .cloned()
                    .unwrap_or_default();
                let ids: Vec<String> = list
                    .iter()
                    .map(|x| {
                        format!(
                            "{}×{}",
                            x.get("id").and_then(Value::as_str).unwrap_or("?"),
                            x.get("nodes").and_then(Value::as_u64).unwrap_or(0)
                        )
                    })
                    .collect();
                out.push(format!(
                    "[a11y] critical/serious {} 项:{}",
                    list.len(),
                    if ids.is_empty() {
                        "无".to_string()
                    } else {
                        ids.join(", ")
                    }
                ));
            }
            _ => out.push("[a11y] 未执行(axe-core 未注入或运行失败)".into()),
        }
        if let Some(shot) = &self.screenshot {
            out.push(format!("[screenshot] {shot}"));
        }
        for note in &self.notes {
            out.push(format!("[note] {note}"));
        }
        out.join("\n")
    }
}

/// 兜底关闭隐藏窗口:命令 future 被取消(用户停止生成/会话关闭)时也要销毁 WebView。
struct CloseOnDrop(Option<tauri::WebviewWindow>);

impl Drop for CloseOnDrop {
    fn drop(&mut self) {
        if let Some(webview) = self.0.take() {
            let _ = webview.close();
        }
    }
}

/// 打开隐藏 WebView 采集指定地址。
pub async fn probe(
    url: &str,
    capture: bool,
    session_id: Option<&str>,
) -> Result<ProbeReport, String> {
    let target = url.trim();
    validate_url(target)?;
    let _serial = PROBE_LOCK.lock().await;
    let app = super::app_handle().ok_or_else(|| "应用尚未就绪,无法创建预览窗口".to_string())?;
    static SEQ: AtomicU64 = AtomicU64::new(1);
    let label = format!("probe-{}", SEQ.fetch_add(1, Ordering::Relaxed));
    let loaded = Arc::new(AtomicBool::new(false));
    let loaded_flag = loaded.clone();
    let parsed: tauri::Url = target.parse().map_err(|e| format!("URL 解析失败: {e}"))?;

    let webview =
        tauri::WebviewWindowBuilder::new(app, &label, tauri::WebviewUrl::External(parsed))
            .title("myAgent 预览采集")
            .visible(false)
            .skip_taskbar(true)
            .inner_size(1280.0, 900.0)
            .initialization_script(HOOK_JS)
            .initialization_script(AXE_SRC)
            .on_page_load(move |_, _| {
                loaded_flag.store(true, Ordering::Relaxed);
            })
            .build()
            .map_err(|e| format!("创建隐藏预览窗口失败: {e}"))?;

    let _guard = CloseOnDrop(Some(webview.clone()));
    collect(&webview, loaded, capture, session_id).await
}

async fn collect(
    webview: &tauri::WebviewWindow,
    loaded: Arc<AtomicBool>,
    capture: bool,
    session_id: Option<&str>,
) -> Result<ProbeReport, String> {
    // 页面加载:最多等 12s,超时后仍尝试采集(SPA 可能已经渲染)
    for _ in 0..60 {
        if loaded.load(Ordering::Relaxed) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    let mut notes = Vec::new();
    if !loaded.load(Ordering::Relaxed) {
        notes.push("页面加载信号超时,以下结果可能不完整".into());
    }
    tokio::time::sleep(Duration::from_millis(700)).await;

    let mut report = ProbeReport {
        url: webview.url().map(|u| u.to_string()).unwrap_or_default(),
        notes,
        ..Default::default()
    };
    let mut seen_errors: Vec<String> = Vec::new();

    for width in VIEWPORTS {
        let _ = webview.set_size(tauri::Size::Logical(tauri::LogicalSize::new(
            width as f64,
            900.0,
        )));
        tokio::time::sleep(Duration::from_millis(350)).await;
        // 先清标题,避免读到上一档视口的旧结果
        let _ = webview.eval("document.title='MAF-PENDING'");
        let _ = webview.eval(COLLECT_JS);
        let Some(payload) = read_title(webview, "MAF-PROBE:", 25).await else {
            report.notes.push(format!("{width}px 采集超时(脚本未回传)"));
            continue;
        };
        report.title = payload
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        if let Some(errors) = payload.get("errors").and_then(Value::as_array) {
            for e in errors {
                let text = e.as_str().unwrap_or("").to_string();
                if !text.is_empty() && !seen_errors.contains(&text) {
                    seen_errors.push(text);
                }
            }
        }
        report.viewports.push(ViewportReport {
            width,
            overflow: str_list(payload.get("overflow")),
            counts: payload.get("counts").cloned().unwrap_or(json!({})),
            states: payload.get("states").cloned().unwrap_or(json!({})),
            a11y: payload
                .get("a11y")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default(),
            text_sample: payload
                .get("textSample")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
        });
    }
    report.console_errors = seen_errors;

    // a11y:axe 运行较慢,单独给 6s
    let _ = webview.eval("document.title='MAF-PENDING'");
    let _ = webview.eval(AXE_RUN_JS);
    report.a11y = read_title(webview, "MAF-AXE:", 60).await;

    if capture {
        #[cfg(windows)]
        {
            // 采集循环最后停在 420px;截图前切回桌面档,避免给出的截图是移动端布局。
            let _ = webview.set_size(tauri::Size::Logical(tauri::LogicalSize::new(
                VIEWPORTS[0] as f64,
                900.0,
            )));
            tokio::time::sleep(Duration::from_millis(250)).await;
            // HWND 不是 Send,必须在 await 前转成整数,否则整个命令 future 无法跨线程。
            let hwnd_id = webview.hwnd().ok().map(|h| h.0 as isize as i64);
            if let Some(hwnd) = hwnd_id {
                let _ = webview.show();
                tokio::time::sleep(Duration::from_millis(300)).await;
                match crate::gui::screenshot::capture_window(hwnd, session_id, None) {
                    Ok(info) => {
                        report.screenshot = Some(info.path);
                        report.notes.push(format!(
                            "截图在 {}px 视口下采集(窗口含标题栏);如需其他档位请传 capture=false 后用 ui_screenshot",
                            VIEWPORTS[0]
                        ));
                    }
                    Err(e) => report.notes.push(format!("预览截图失败: {e}")),
                }
                let _ = webview.hide();
            }
        }
        #[cfg(not(windows))]
        report.notes.push("预览截图仅支持 Windows".into());
    } else {
        report
            .notes
            .push("隐藏窗口不截图;需要截图时传 capture=true 或对目标窗口调用 ui_screenshot".into());
    }
    Ok(report)
}

/// 轮询窗口标题,直到出现指定前缀;返回解码后的 JSON。
async fn read_title(webview: &tauri::WebviewWindow, prefix: &str, tries: usize) -> Option<Value> {
    for _ in 0..tries {
        if let Ok(title) = webview.title()
            && let Some(rest) = title.strip_prefix(prefix)
        {
            return decode_payload(rest);
        }
        tokio::time::sleep(Duration::from_millis(120)).await;
    }
    None
}

fn decode_payload(encoded: &str) -> Option<Value> {
    use base64::Engine as _;
    let raw = base64::engine::general_purpose::STANDARD
        .decode(encoded.trim())
        .ok()?;
    let percent = String::from_utf8_lossy(&raw);
    let json_text = percent_decode(&percent);
    serde_json::from_str(&json_text).ok()
}

/// 只期望 UTF-8 百分比编码(%E4%BD%A0 形式)。
fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).ok();
            if let Some(v) = hex.and_then(|h| u8::from_str_radix(h, 16).ok()) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

fn str_list(value: Option<&Value>) -> Vec<String> {
    value
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(|x| x.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default()
}

/// 只允许回环地址:预览采集不应变成任意外站抓取器。
fn validate_url(url: &str) -> Result<(), String> {
    let parsed: tauri::Url = url.parse().map_err(|e| format!("URL 解析失败: {e}"))?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err("只支持 http/https 地址".into());
    }
    let host = parsed.host_str().unwrap_or("");
    if matches!(host, "localhost" | "127.0.0.1" | "::1" | "[::1]") {
        Ok(())
    } else {
        Err(format!(
            "只允许采集本机 dev server(localhost / 127.0.0.1),收到 `{host}`;外站页面请用 web_fetch"
        ))
    }
}
