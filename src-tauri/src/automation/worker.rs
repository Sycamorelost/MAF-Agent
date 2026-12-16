//! 生产执行环境:目录扫描、追加笔记、系统通知与取消检查。
//!
//! 所有路径都限制在工作区内;通知走 `tauri-plugin-notification`(本机系统通知),
//! 同时向前端广播 `automation://notify` 供状态岛展示。

use std::fs;
use std::path::{Path, PathBuf};

use tauri::AppHandle;

use super::runner::StepEnv;
use super::trigger;

/// 扫描深度与命中上限,避免误扫超大目录。
const MAX_DEPTH: usize = 8;

/// 生产环境。
pub struct RealEnv {
    app: AppHandle,
    run_id: String,
    workspace: PathBuf,
}

impl RealEnv {
    pub fn new(app: AppHandle, run_id: String, workspace: PathBuf) -> Self {
        Self {
            app,
            run_id,
            workspace,
        }
    }
}

impl StepEnv for RealEnv {
    fn scan(&mut self, dir: &str, pattern: &str, limit: usize) -> Result<Vec<String>, String> {
        let base = PathBuf::from(dir);
        let inside =
            trigger::relative_under(&self.workspace, &base).is_some() || base == self.workspace;
        if !inside {
            return Err(format!("目录不在工作区内:{dir}"));
        }
        if !base.is_dir() {
            return Err(format!("目录不存在:{dir}"));
        }
        let mut out = Vec::new();
        walk(&base, base.as_path(), pattern, 0, limit.max(1), &mut out)?;
        out.sort();
        out.truncate(limit.max(1));
        Ok(out)
    }

    /// P1-1 / B6:模型节点。与 `summarize_memory` 同口径——
    /// - 显式 `provider_id` / `model` 入参(step JSON 里写死,不读当前会话预设);
    /// - 用 `tauri::async_runtime::block_on` 桥接同步 runner 与 async chat_stream;
    /// - 流式收全量正文,忽略 reasoning / usage;
    /// - 单次上限 `max_tokens` 已在 runner 侧 clamp 到 [1, 4096]。
    fn chat_completion(
        &mut self,
        provider_id: &str,
        model: &str,
        prompt: &str,
        max_tokens: u32,
    ) -> Result<String, String> {
        use futures::StreamExt;
        let provider = crate::commands::provider::build_provider(provider_id, model, None, None, false)?;
        let req = crate::provider::ChatRequest {
            model: model.to_string(),
            messages: vec![crate::provider::ChatMessage {
                role: "user".into(),
                content: prompt.to_string(),
                images: vec![],
                ..Default::default()
            }],
            temperature: Some(0.3),
            max_tokens: Some(max_tokens),
            top_p: None,
            reasoning: None,
            stream: true,
            ..Default::default()
        };
        let mut stream = tauri::async_runtime::block_on(provider.chat_stream(req))
            .map_err(|e| format!("模型节点调用失败: {e}"))?;
        let mut out = String::new();
        while let Some(chunk) = tauri::async_runtime::block_on(async { stream.next().await }) {
            match chunk {
                crate::provider::StreamChunk::Delta { content } => out.push_str(&content),
                crate::provider::StreamChunk::Error { message } => {
                    return Err(format!("模型节点流错误: {message}"));
                }
                _ => {}
            }
        }
        if out.trim().is_empty() {
            return Err("模型节点返回为空".into());
        }
        Ok(out)
    }

    fn write_note(&mut self, title: &str, body: &str) -> Result<String, String> {
        use crate::commands::notes::{
            NoteFrontmatter, index_note, notes_dir, parse_note, render_note,
        };
        let dir = notes_dir();
        fs::create_dir_all(&dir).map_err(|e| format!("创建笔记目录失败: {e}"))?;
        let title = title.trim();
        let mut found: Option<(String, String, Vec<String>, String)> = None;
        if let Ok(rd) = fs::read_dir(&dir) {
            for entry in rd.flatten() {
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) != Some("md") {
                    continue;
                }
                let Ok(text) = fs::read_to_string(&path) else {
                    continue;
                };
                let (fm, old_body) = parse_note(&text);
                if fm.title.trim() == title {
                    let id = path
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or_default()
                        .to_string();
                    found = Some((id, fm.created, fm.tags, old_body));
                    break;
                }
            }
        }
        let now = chrono::Local::now().to_rfc3339();
        let (id, created, tags, old_body) = match found {
            Some((id, created, tags, old)) => (id, created, tags, old),
            None => (
                crate::memory::new_session_id(),
                now.clone(),
                Vec::new(),
                String::new(),
            ),
        };
        let merged = if old_body.trim().is_empty() {
            body.trim().to_string()
        } else {
            format!("{}\n\n{}", old_body.trim_end(), body.trim_start())
        };
        let fm = NoteFrontmatter {
            id: id.clone(),
            title: title.to_string(),
            tags: tags.clone(),
            created: created.clone(),
            updated: now.clone(),
        };
        let path = dir.join(format!("{id}.md"));
        fs::write(&path, render_note(&fm, &merged)).map_err(|e| format!("写入笔记失败: {e}"))?;
        let tags_db = tags.join(",");
        index_note(
            &id,
            title,
            &tags_db,
            &path.to_string_lossy(),
            &created,
            &now,
            &merged,
        )?;
        Ok(id)
    }

    fn notify(&mut self, title: &str, body: &str) -> Result<(), String> {
        notify_system(&self.app, title, body);
        Ok(())
    }

    fn cancelled(&self) -> bool {
        super::is_cancelled(&self.app, &self.run_id)
    }
}

fn walk(
    base: &Path,
    dir: &Path,
    pattern: &str,
    depth: usize,
    limit: usize,
    out: &mut Vec<String>,
) -> Result<(), String> {
    if depth > MAX_DEPTH || out.len() >= limit {
        return Ok(());
    }
    let rd = fs::read_dir(dir).map_err(|e| format!("读取目录失败 {}: {e}", dir.display()))?;
    for entry in rd.flatten() {
        if out.len() >= limit {
            break;
        }
        let path = entry.path();
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if meta.is_dir() {
            walk(base, &path, pattern, depth + 1, limit, out)?;
        } else if let Ok(rel) = path.strip_prefix(base) {
            let rel = rel.to_string_lossy().replace('\\', "/");
            if trigger::glob_match(pattern, &rel) {
                out.push(rel);
            }
        }
    }
    Ok(())
}

/// 发送本机系统通知,并广播事件;失败只记日志,不影响运行结果。
pub fn notify_system(app: &AppHandle, title: &str, body: &str) {
    use tauri_plugin_notification::NotificationExt;
    if let Err(e) = app.notification().builder().title(title).body(body).show() {
        log::warn!("系统通知发送失败: {e}");
    }
    crate::diagnostics::safe_emit(
        app,
        "automation://notify",
        serde_json::json!({ "title": title, "body": body }),
    );
}

/// 工作区根目录;不可用时返回空路径(扫描会明确报错,不静默成功)。
pub fn workspace_or_empty() -> PathBuf {
    crate::fs::paths::default_workspace_root().unwrap_or_default()
}
