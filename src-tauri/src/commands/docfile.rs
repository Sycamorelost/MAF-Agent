//! 文件阅读器专用读盘命令。
//!
//! `fs_read_text` 的 32k 默认上限是给 Agent 上下文用的;阅读/编辑面板不能截断,
//! 否则保存会把半截内容写回原文件。这里整份读取,长度只受内存限制。

use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct DocText {
    pub text: String,
    pub bytes: u64,
}

#[tauri::command]
pub fn doc_read_text(path: String, session_id: Option<String>) -> Result<DocText, String> {
    let root = crate::fs::text::root_for_session(session_id.as_deref())?;
    let abs = crate::fs::paths::resolve_guarded(&root, &path)?;
    let bytes = std::fs::read(&abs).map_err(|e| format!("读取文件失败:{e}"))?;
    let size = bytes.len() as u64;
    Ok(DocText {
        text: String::from_utf8_lossy(&bytes).to_string(),
        bytes: size,
    })
}
