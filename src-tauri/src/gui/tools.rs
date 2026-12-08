//! GUI 自动化内置工具:定义下发 + 执行入口。
//!
//! 两级权限:
//! - 只读(枚举窗口 / 查找元素 / 截图 / 等待 / 截图对比)不改变目标应用状态,免审批;
//! - 动作类(点击 / 写值 / 输入 / 聚焦)必须「完全信任」审批档。
//!
//! 无论哪一级,进程白名单 / 句柄 TTL / 字数上限等内容层约束都仍然生效。

use serde_json::{Value, json};

use super::registry::REGISTRY;
use super::{policy, uia};

/// 动作类 GUI 工具:会改变目标应用状态,必须完全信任。
pub const GUI_ACTION_TOOLS: [&str; 4] = [
    "ui_invoke",
    "ui_set_value",
    "ui_type_text",
    "ui_focus_window",
];

/// 全部 GUI 工具名(与 dispatcher 的白名单保持一致)。
pub const GUI_TOOL_NAMES: [&str; 9] = [
    "ui_list_windows",
    "ui_find_elements",
    "ui_invoke",
    "ui_set_value",
    "ui_type_text",
    "ui_focus_window",
    "ui_screenshot",
    "ui_wait",
    "ui_screenshot_diff",
];

pub fn is_gui_tool(name: &str) -> bool {
    GUI_TOOL_NAMES.contains(&name)
}

/// 工具定义:只读免审批、动作类需完全信任,由 `commands::mcp` 分档下发。
pub use super::tool_defs::{action_tool_defs, readonly_tool_defs};

/// 执行入口:返回 (给模型的内容, 是否成功)。
/// `session_id` 仅用于读取会话级审批档覆盖(审批档本身是全局永久设置)。
pub fn execute(name: &str, args: &Value, session_id: Option<&str>) -> (String, bool) {
    match run(name, args, session_id) {
        Ok(s) => (s, true),
        Err(e) => (e, false),
    }
}

fn run(name: &str, args: &Value, session_id: Option<&str>) -> Result<String, String> {
    // 动作类(GUI 操作鼠标键盘)仍只在「完全信任」审批档下可用;
    // 只读的窗口枚举 / 元素查找 / 截图 / 等待 / 对比免审批,任何审批档都能用。
    if GUI_ACTION_TOOLS.contains(&name) {
        let dir = crate::paths::data_dir();
        let approval = crate::mcp::approval::load_policy(&dir);
        if crate::mcp::approval::effective_mode(&approval, &dir, session_id)
            != crate::mcp::approval::ApprovalMode::Full
        {
            return Err(
                "GUI 动作类工具(点击 / 写值 / 输入 / 聚焦)需要「完全信任」审批档:请在 设置 → MCP 工具 中切换;截图与窗口查询无需该档位"
                    .into(),
            );
        }
    }
    let policy = policy::load(&crate::paths::data_dir());

    match name {
        "ui_list_windows" => {
            let windows = uia::list_windows();
            if windows.is_empty() {
                return Ok("未发现可见窗口(可能全部最小化或没有打开的应用)".into());
            }
            Ok(windows
                .iter()
                .map(|w| format!("hwnd={} process={} title={}", w.hwnd, w.process, w.title))
                .collect::<Vec<_>>()
                .join("\n"))
        }
        "ui_find_elements" => {
            let hwnd = num_arg(args, "hwnd")?;
            let window = uia::find_window(hwnd)
                .ok_or_else(|| format!("窗口 {hwnd} 不存在或不可见,请重新执行 ui_list_windows"))?;
            policy.ensure_app(&window.process)?;
            let limit = args
                .get("limit")
                .and_then(|v| v.as_u64())
                .map(|n| (n as usize).clamp(1, 200))
                .unwrap_or(policy.max_elements());
            let query = uia::ElementQuery {
                name: str_arg(args, "name"),
                automation_id: str_arg(args, "automation_id"),
                control_type: str_arg(args, "control_type"),
            };
            let found = uia::find_elements(hwnd, &query, limit)?;
            if found.is_empty() {
                return Ok("未找到匹配元素;可放宽 name / control_type 条件后重试".into());
            }
            Ok(found
                .iter()
                .map(|e| {
                    format!(
                        "element_id={} type={} name={} automation_id={} rect={},{},{},{} enabled={}",
                        e.element_id,
                        e.control_type,
                        e.name,
                        e.automation_id,
                        e.rect[0],
                        e.rect[1],
                        e.rect[2],
                        e.rect[3],
                        e.enabled
                    )
                })
                .collect::<Vec<_>>()
                .join("\n"))
        }
        "ui_invoke" => {
            let el = element_arg(&policy, args)?;
            let how = uia::invoke_element(&el)?;
            Ok(format!("{} `{}`", how, el.name))
        }
        "ui_set_value" => {
            let el = element_arg(&policy, args)?;
            let value = args
                .get("value")
                .and_then(|v| v.as_str())
                .ok_or_else(|| "缺少 value 参数".to_string())?;
            if value.chars().count() > policy.max_text_len() {
                return Err(format!(
                    "value 超过长度上限({} 字符)",
                    policy.max_text_len()
                ));
            }
            let how = uia::set_value(&el, value)?;
            Ok(format!("{} `{}`", how, el.name))
        }
        "ui_type_text" => {
            let hwnd = num_arg(args, "hwnd")?;
            let window =
                uia::find_window(hwnd).ok_or_else(|| format!("窗口 {hwnd} 不存在或不可见"))?;
            policy.ensure_app(&window.process)?;
            let text = args
                .get("text")
                .and_then(|v| v.as_str())
                .ok_or_else(|| "缺少 text 参数".to_string())?;
            let max = policy.max_text_len();
            let text = if text.chars().count() > max {
                text.chars().take(max).collect::<String>()
            } else {
                text.to_string()
            };
            super::input::focus_window(hwnd)?;
            super::input::type_unicode(&text)?;
            Ok(format!(
                "已向 `{}` 输入 {} 个字符",
                window.title,
                text.chars().count()
            ))
        }
        "ui_focus_window" => {
            let hwnd = num_arg(args, "hwnd")?;
            let window =
                uia::find_window(hwnd).ok_or_else(|| format!("窗口 {hwnd} 不存在或不可见"))?;
            policy.ensure_app(&window.process)?;
            super::input::focus_window(hwnd)?;
            Ok(format!("已切换到 `{}`", window.title))
        }
        "ui_screenshot" => {
            let hwnd = target_hwnd(args)?;
            let region = region_arg(args)?;
            let info = super::screenshot::capture_window(hwnd, session_id, region)?;
            let mut out =
                serde_json::to_value(&info).map_err(|e| format!("序列化截图信息失败: {e}"))?;
            // 模型无视觉时明确标注降级,避免它「假装看过截图」
            out["vision"] = if vision_enabled(session_id) {
                json!({ "enabled": true, "hint": "截图已作为图片同轮回传,可直接观察" })
            } else {
                json!({
                    "enabled": false,
                    "hint": "当前模型未启用视觉:截图仅落盘,请改用 ocr_extract 读取文字或 ui_find_elements 核对结构,并如实说明未做视觉核对"
                })
            };
            Ok(out.to_string())
        }
        "ui_wait" => {
            let hwnd = args.get("hwnd").and_then(|v| {
                v.as_i64()
                    .or_else(|| v.as_str().and_then(|s| s.trim().parse().ok()))
            });
            let query = uia::ElementQuery {
                name: str_arg(args, "name"),
                automation_id: str_arg(args, "automation_id"),
                control_type: str_arg(args, "control_type"),
            };
            super::wait::wait(
                &policy,
                hwnd,
                str_arg(args, "title").as_deref(),
                &query,
                args.get("timeout_ms").and_then(|v| v.as_u64()),
            )
        }
        "ui_screenshot_diff" => {
            let root = crate::fs::paths::resolve_workspace_root(session_id)?;
            let baseline = crate::fs::paths::resolve(
                &root,
                &str_arg(args, "baseline").ok_or_else(|| "缺少 baseline 参数".to_string())?,
                true,
            )?;
            let current = crate::fs::paths::resolve(
                &root,
                &str_arg(args, "current").ok_or_else(|| "缺少 current 参数".to_string())?,
                true,
            )?;
            let tolerance = args
                .get("tolerance")
                .and_then(|v| v.as_u64())
                .map(|n| n.clamp(0, 80) as u8)
                .unwrap_or(12);
            let info = super::screenshot::compare(&baseline, &current, tolerance, session_id)?;
            serde_json::to_string(&info).map_err(|e| format!("序列化对比结果失败: {e}"))
        }
        _ => Err(format!("未知 GUI 工具 `{name}`")),
    }
}

/// 解析截图目标:hwnd 优先,其次标题包含匹配。截图是只读能力,不受进程白名单限制。
fn target_hwnd(args: &Value) -> Result<i64, String> {
    if let Some(h) = args.get("hwnd").and_then(|v| {
        v.as_i64()
            .or_else(|| v.as_str().and_then(|s| s.trim().parse().ok()))
    }) {
        if uia::window_info(h).is_some() {
            return Ok(h);
        }
        return Err(format!("窗口 {h} 不存在,请重新执行 ui_list_windows"));
    }
    if let Some(want) = str_arg(args, "title") {
        let lower = want.to_lowercase();
        if let Some(w) = uia::list_windows()
            .into_iter()
            .find(|w| w.title.to_lowercase().contains(&lower))
        {
            return Ok(w.hwnd);
        }
        return Err(format!(
            "未找到标题包含 `{want}` 的窗口;候选:{}",
            uia::list_windows()
                .iter()
                .take(10)
                .map(|w| w.title.as_str())
                .collect::<Vec<_>>()
                .join(" / ")
        ));
    }
    Err("ui_screenshot 需要 hwnd 或 title".into())
}

/// region 参数:[x, y, 宽, 高]。
fn region_arg(args: &Value) -> Result<Option<[i32; 4]>, String> {
    let Some(items) = args.get("region").and_then(|v| v.as_array()) else {
        return Ok(None);
    };
    if items.len() != 4 {
        return Err("region 必须是 4 个数字 [x, y, 宽, 高]".into());
    }
    let mut out = [0i32; 4];
    for (i, v) in items.iter().enumerate() {
        out[i] = v
            .as_i64()
            .ok_or_else(|| "region 的每一项都必须是整数".to_string())? as i32;
    }
    if out[2] <= 0 || out[3] <= 0 {
        return Err("region 的宽高必须为正数".into());
    }
    Ok(Some(out))
}

/// 当前会话模型是否声明了 vision 能力(用于决定截图是否作为图片回传)。
pub(crate) fn vision_enabled(session_id: Option<&str>) -> bool {
    let Some(sid) = session_id.filter(|s| !s.trim().is_empty()) else {
        return false;
    };
    let model = crate::db::sessions::get(sid)
        .ok()
        .flatten()
        .and_then(|s| s.model_id)
        .unwrap_or_default();
    if model.trim().is_empty() {
        return false;
    }
    crate::provider::model_cards::list_model_cards()
        .iter()
        .any(|c| (model == c.id || model.ends_with(&c.id)) && c.tags.iter().any(|t| t == "vision"))
}

/// 取 hwnd 参数(兼容数字与数字字符串)。
fn num_arg(args: &Value, key: &str) -> Result<i64, String> {
    match args.get(key) {
        Some(v) => v
            .as_i64()
            .or_else(|| v.as_str().and_then(|s| s.trim().parse::<i64>().ok()))
            .ok_or_else(|| format!("参数 `{key}` 必须是整数句柄")),
        None => Err(format!("缺少 `{key}` 参数")),
    }
}

fn str_arg(args: &Value, key: &str) -> Option<String> {
    args.get(key)
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// 从注册表取出元素并复核进程白名单。
fn element_arg(policy: &policy::GuiPolicy, args: &Value) -> Result<super::ElementInfo, String> {
    let id = str_arg(args, "element_id").ok_or_else(|| "缺少 element_id 参数".to_string())?;
    let el = REGISTRY.get(&id, policy.ttl_secs()).ok_or_else(|| {
        "element_id 已失效(过期或窗口已刷新),请重新执行 ui_find_elements".to_string()
    })?;
    policy.ensure_app(&el.process)?;
    Ok(el)
}
