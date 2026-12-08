//! `ui_wait`:等待窗口 / 元素出现(带超时与失败原因)。
//!
//! 只读轮询,默认 5s、最长 30s;每 250ms 一次,避免模型「截到旧画面」。
//! 不做点击或写值,找到后返回窗口/元素摘要供后续工具使用。

use std::time::{Duration, Instant};

use super::policy::GuiPolicy;
use super::uia::{self, ElementQuery};

const DEFAULT_TIMEOUT_MS: u64 = 5_000;
const MAX_TIMEOUT_MS: u64 = 30_000;
const POLL: Duration = Duration::from_millis(250);

/// 等待目标出现;`query` 为空时只等窗口。
pub fn wait(
    policy: &GuiPolicy,
    hwnd: Option<i64>,
    title: Option<&str>,
    query: &ElementQuery,
    timeout_ms: Option<u64>,
) -> Result<String, String> {
    if hwnd.is_none() && title.map(str::trim).unwrap_or("").is_empty() {
        return Err("ui_wait 需要 hwnd 或 title 之一".into());
    }
    let timeout = timeout_ms
        .unwrap_or(DEFAULT_TIMEOUT_MS)
        .clamp(1, MAX_TIMEOUT_MS);
    let deadline = Instant::now() + Duration::from_millis(timeout);
    let has_query =
        query.name.is_some() || query.automation_id.is_some() || query.control_type.is_some();

    loop {
        let reason = match probe_once(policy, hwnd, title, query, has_query) {
            Ok(message) => return Ok(message),
            Err(reason) => reason,
        };
        if Instant::now() >= deadline {
            return Err(format!(
                "等待超时({timeout}ms):{reason}。当前可见窗口:{}",
                candidates()
            ));
        }
        std::thread::sleep(POLL);
    }
}

/// 单次探测:命中返回摘要,未命中返回原因。
fn probe_once(
    policy: &GuiPolicy,
    hwnd: Option<i64>,
    title: Option<&str>,
    query: &ElementQuery,
    has_query: bool,
) -> Result<String, String> {
    let window = resolve(policy, hwnd, title)?;
    if !has_query {
        return Ok(format!(
            "窗口已就绪:hwnd={} title={} process={}",
            window.0, window.1, window.2
        ));
    }
    match uia::find_elements(window.0, query, 5) {
        Ok(found) if !found.is_empty() => {
            let first = &found[0];
            Ok(format!(
                "目标已出现:hwnd={} title={};element_id={} type={} name={} rect={},{},{},{} (共 {} 个匹配)",
                window.0,
                window.1,
                first.element_id,
                first.control_type,
                first.name,
                first.rect[0],
                first.rect[1],
                first.rect[2],
                first.rect[3],
                found.len()
            ))
        }
        Ok(_) => Err(format!("窗口 `{}` 存在,但未找到匹配元素", window.1)),
        Err(e) => Err(e),
    }
}

/// 返回 (hwnd, title, process)。
fn resolve(
    policy: &GuiPolicy,
    hwnd: Option<i64>,
    title: Option<&str>,
) -> Result<(i64, String, String), String> {
    let window = match hwnd {
        Some(h) => uia::window_info(h).ok_or_else(|| format!("窗口 {h} 不存在"))?,
        None => {
            let want = title.unwrap_or("").trim().to_lowercase();
            uia::list_windows()
                .into_iter()
                .find(|w| w.title.to_lowercase().contains(&want))
                .ok_or_else(|| format!("未找到标题包含 `{want}` 的可见窗口"))?
        }
    };
    policy.ensure_app(&window.process)?;
    Ok((window.hwnd, window.title, window.process))
}

fn candidates() -> String {
    let list = uia::list_windows();
    if list.is_empty() {
        return "(无可见窗口)".into();
    }
    list.iter()
        .take(10)
        .map(|w| format!("{} [{}]", w.title, w.process))
        .collect::<Vec<_>>()
        .join(" / ")
}
