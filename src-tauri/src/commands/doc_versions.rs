//! W6 D-01:笔记 / 产物版本历史命令。
//!
//! 只接受文本文件快照(md/txt/html 等),单份 ≤512KB;读取与恢复都会校验
//! 路径位于数据目录或当前工作区内,避免把任意本地文件纳入版本库/写回。

use std::path::{Path, PathBuf};

use crate::doc_versions::{
    self, MAX_SNAPSHOT_BYTES, RestoreReport, VersionConfig, VersionDiff, VersionMeta,
};

/// 允许纳入版本历史的文本扩展名。
const TEXT_EXTS: &[&str] = &[
    "md", "markdown", "txt", "text", "log", "html", "htm", "css", "js", "mjs", "ts", "tsx", "jsx",
    "json", "yaml", "yml", "csv", "tsv", "xml", "svg", "mmd", "toml", "py", "rs", "sh",
];

fn is_text_path(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| TEXT_EXTS.contains(&e.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

/// 规范化路径:存在的文件直接 canonicalize;不存在的目标用「父目录 + 文件名」。
fn normalize(path: &Path) -> Result<PathBuf, String> {
    if let Ok(p) = path.canonicalize() {
        return Ok(p);
    }
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .ok_or_else(|| "路径无父目录".to_string())?;
    let parent = parent
        .canonicalize()
        .map_err(|e| format!("路径不可用: {e}"))?;
    Ok(parent.join(path.file_name().unwrap_or_default()))
}

/// 允许的根目录:数据目录 + 会话工作区 + 默认工作区。
fn allowed_roots(session_id: Option<&str>) -> Vec<PathBuf> {
    let mut roots = vec![crate::paths::data_dir()];
    if let Ok(root) = crate::fs::paths::resolve_workspace_root(session_id) {
        roots.push(root);
    }
    if session_id.is_some()
        && let Ok(root) = crate::fs::paths::resolve_workspace_root(None)
    {
        roots.push(root);
    }
    roots
        .into_iter()
        .filter_map(|p| p.canonicalize().ok())
        .collect()
}

fn ensure_allowed(path: &Path, session_id: Option<&str>) -> Result<PathBuf, String> {
    let normalized = normalize(path)?;
    let roots = allowed_roots(session_id);
    if roots.iter().any(|root| normalized.starts_with(root)) {
        Ok(normalized)
    } else {
        Err("路径不在数据目录或工作区内,已拒绝".into())
    }
}

/// 读取待快照文本:校验扩展名、大小与可读性。
fn read_text_source(path: &str, session_id: Option<&str>) -> Result<String, String> {
    let raw = PathBuf::from(path.trim());
    if path.trim().is_empty() {
        return Err("缺少文件路径".into());
    }
    let abs = ensure_allowed(&raw, session_id)?;
    if !abs.is_file() {
        return Err("文件不存在或不是普通文件".into());
    }
    if !is_text_path(&abs) {
        return Err("仅支持文本文件(md/txt/html 等)的版本历史".into());
    }
    let size = std::fs::metadata(&abs).map_err(|e| e.to_string())?.len() as usize;
    if size > MAX_SNAPSHOT_BYTES {
        return Err(format!(
            "文件超过 {}KB,请使用备份/检查点",
            MAX_SNAPSHOT_BYTES / 1024
        ));
    }
    std::fs::read_to_string(&abs).map_err(|e| format!("读取文件失败(仅支持 UTF-8 文本): {e}"))
}

#[tauri::command]
pub async fn doc_version_settings_get() -> Result<VersionConfig, String> {
    Ok(doc_versions::load_config(&crate::paths::data_dir()))
}

#[tauri::command]
pub async fn doc_version_settings_save(config: VersionConfig) -> Result<VersionConfig, String> {
    doc_versions::save_config(&crate::paths::data_dir(), &config)
}

#[tauri::command]
pub async fn doc_version_snapshot(
    kind: String,
    doc_id: String,
    path: String,
    label: String,
    note: String,
    session_id: Option<String>,
) -> Result<VersionMeta, String> {
    let content = read_text_source(&path, session_id.as_deref())?;
    doc_versions::snapshot(&kind, &doc_id, &path, &label, &content, &note)
}

#[tauri::command]
pub async fn doc_version_list(kind: String, doc_id: String) -> Result<Vec<VersionMeta>, String> {
    doc_versions::list(&kind, &doc_id)
}

#[tauri::command]
pub async fn doc_version_read(version_id: i64) -> Result<String, String> {
    doc_versions::read(version_id)
}

#[tauri::command]
pub async fn doc_version_diff(
    version_id: i64,
    base_id: Option<i64>,
) -> Result<VersionDiff, String> {
    doc_versions::diff(version_id, base_id)
}

#[tauri::command]
pub async fn doc_version_restore(
    version_id: i64,
    session_id: Option<String>,
) -> Result<RestoreReport, String> {
    // 恢复前按登记路径再次校验,拒绝越界写回。
    let meta = doc_versions::get(version_id)?.ok_or_else(|| "版本不存在".to_string())?;
    let source = PathBuf::from(meta.source_path.trim());
    if meta.source_path.trim().is_empty() {
        return Err("该版本没有源文件路径,无法恢复".into());
    }
    ensure_allowed(&source, session_id.as_deref())?;
    doc_versions::restore(version_id)
}

#[tauri::command]
pub async fn doc_version_delete(version_id: i64) -> Result<(), String> {
    doc_versions::delete(version_id)
}

#[cfg(test)]
mod tests {
    use super::is_text_path;
    use std::path::Path;

    #[test]
    fn text_extensions_are_whitelisted_case_insensitively() {
        assert!(is_text_path(Path::new("a.md")));
        assert!(is_text_path(Path::new("A.MD")));
        assert!(is_text_path(Path::new("x/y.csv")));
        assert!(!is_text_path(Path::new("a.docx")));
        assert!(!is_text_path(Path::new("a.png")));
        assert!(!is_text_path(Path::new("noext")));
    }
}
