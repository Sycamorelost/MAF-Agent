//! 截图多模态回传:把工具落盘的截图转成一条 user 图片消息。
//!
//! 单独作为 user 消息而不是塞进 `role=tool`,兼容所有 OpenAI 方言;
//! 图片只存在于本轮请求上下文,不写入会话数据库正文。
//! 模型未声明视觉能力时不回传图片,由工具结果里的降级提示引导改用 OCR / 结构核对。

use serde_json::Value;

use crate::provider::ChatMessage;

/// 最多回传 2 张截图(去重);单张超过上限时由 `data_url_png` 自动降采样或放弃。
pub(crate) fn screenshot_message(
    messages: &[ChatMessage],
    session_id: Option<&str>,
) -> Option<ChatMessage> {
    if !crate::gui::tools::vision_enabled(session_id) {
        return None;
    }
    let root =
        session_id.and_then(|sid| crate::fs::paths::resolve_workspace_root(Some(sid)).ok())?;
    let mut seen: Vec<String> = Vec::new();
    let mut images = Vec::new();
    'outer: for msg in messages {
        if msg.role != "tool" {
            continue;
        }
        for path in screenshot_paths(&msg.content) {
            if seen.iter().any(|p| p == &path) {
                continue;
            }
            seen.push(path.clone());
            let Ok(abs) = crate::fs::paths::resolve(&root, &path, true) else {
                continue;
            };
            if let Ok(url) = crate::gui::screenshot::data_url_png(&abs) {
                images.push(url);
            }
            if images.len() >= 2 {
                break 'outer;
            }
        }
    }
    if images.is_empty() {
        return None;
    }
    Some(ChatMessage {
        role: "user".into(),
        content: "以下是刚采集的界面截图(路径见工具结果)。请对照设计契约逐条核对:\
                  布局与横向溢出、空/加载/错误/成功四态、文字对比度、关键按钮可见性;\
                  先指出具体问题(含位置与依据),再决定是否修改;改完重新截图对比。"
            .into(),
        images,
        ..Default::default()
    })
}

/// 组装本轮工具结果消息:助手消息 + 各工具结果 + 可选截图消息(user 角色)。
pub(crate) fn merge(
    assistant: ChatMessage,
    tools: Vec<ChatMessage>,
    session_id: Option<&str>,
) -> Vec<ChatMessage> {
    let visual = screenshot_message(&tools, session_id);
    let mut out = vec![assistant];
    out.extend(tools);
    if let Some(message) = visual {
        out.push(message);
    }
    out
}

/// 提取截图路径:`ui_screenshot` 返回 JSON(`path`),
/// `design_check` / `debug_run` 返回文本(`[screenshot] <path>`)。
fn screenshot_paths(content: &str) -> Vec<String> {
    let mut out = Vec::new();
    if let Ok(value) = serde_json::from_str::<Value>(content)
        && let Some(path) = value.get("path").and_then(Value::as_str)
        && is_screenshot_path(path)
    {
        out.push(path.to_string());
    }
    for line in content.lines() {
        if let Some(path) = line.trim().strip_prefix("[screenshot] ") {
            let path = path.trim();
            if is_screenshot_path(path) {
                out.push(path.to_string());
            }
        }
    }
    out
}

fn is_screenshot_path(path: &str) -> bool {
    path.contains("outputs/screenshots") || path.contains("outputs\\screenshots")
}

#[cfg(test)]
mod tests {
    use super::screenshot_paths;

    #[test]
    fn extracts_json_and_text_paths() {
        let json = r#"{"path":"outputs/screenshots/shot-1.png","width":1280}"#;
        assert_eq!(
            screenshot_paths(json),
            vec!["outputs/screenshots/shot-1.png".to_string()]
        );
        let text = "[probe] url=http://localhost:5173\n[screenshot] outputs\\screenshots\\shot-2.png\n[note] x";
        assert_eq!(
            screenshot_paths(text),
            vec!["outputs\\screenshots\\shot-2.png".to_string()]
        );
        assert!(screenshot_paths("no shots here").is_empty());
        assert!(screenshot_paths(r#"{"path":"src/a.png"}"#).is_empty());
    }
}
