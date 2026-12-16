//! 影响面扫描:目录遍历与路径归一(跳过依赖 / 构建目录)。

use std::path::{Component, Path, PathBuf};

/// 扫描文件上限;超过即视为可能不完整(confidence=low)。
pub(super) const MAX_FILES: usize = 20_000;
const SKIP_DIRS: [&str; 8] = [
    ".git",
    "target",
    "node_modules",
    "dist",
    "build",
    ".next",
    "coverage",
    "out",
];
const TS_EXT: [&str; 4] = [".ts", ".tsx", ".js", ".jsx"];

fn is_source(path: &Path) -> bool {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    TS_EXT.contains(&format!(".{ext}").as_str()) || ext == "rs"
}

/// 词法归一:去掉 `.` 与可消的 `..`(不做磁盘解析,避免 Windows `\\?\` 前缀破坏前缀比较)。
pub(super) fn normalize(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

pub(super) fn rel(root: &Path, path: &Path) -> String {
    let root = normalize(root);
    let path = normalize(path);
    path.strip_prefix(&root)
        .unwrap_or(&path)
        .to_string_lossy()
        .replace('\\', "/")
}

/// 收集源文件(跳过依赖 / 构建目录),返回绝对路径列表与是否被截断。
pub(super) fn walk_sources(root: &Path) -> (Vec<PathBuf>, bool) {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    let mut truncated = false;
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            if path.is_dir() {
                if SKIP_DIRS.contains(&name.as_str()) || name.starts_with('.') {
                    continue;
                }
                stack.push(path);
            } else if is_source(&path) {
                if out.len() >= MAX_FILES {
                    truncated = true;
                    return (out, truncated);
                }
                out.push(path);
            }
        }
    }
    (out, truncated)
}
