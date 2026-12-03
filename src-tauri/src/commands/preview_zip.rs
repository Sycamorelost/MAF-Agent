//! ZIP 统一预览 —— 三种来源(附件/产物/工作区)共用一套列目录实现。
//!
//! 只读目录,不解压;条目数上限挡在返回侧,`total` 保留真实条目数供界面提示。

use serde::Serialize;

use crate::commands::preview_source::{PreviewReadInput, resolve_source};

/// 预览前文件大小上限:超过直接拒绝,避免把超大压缩包读进内存。
pub const MAX_FILE_BYTES: u64 = 100 * 1024 * 1024;
/// 单次返回的条目上限。
pub const MAX_ENTRIES: usize = 500;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ZipPreviewEntry {
    pub path: String,
    pub size: u64,
    pub compressed: u64,
    pub is_dir: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ZipPreview {
    pub name: String,
    pub entries: Vec<ZipPreviewEntry>,
    /// 压缩包真实条目总数(可能大于 `entries.len()`)
    pub total: usize,
    pub truncated: bool,
}

/// 列出 ZIP 目录。路径解析与安全校验由 [`resolve_source`] 完成。
#[tauri::command]
pub fn preview_read_zip(input: PreviewReadInput) -> Result<ZipPreview, String> {
    let (path, name) = resolve_source(&input)?;
    let size = std::fs::metadata(&path)
        .map_err(|_| "文件不存在或不可读".to_string())?
        .len();
    if size > MAX_FILE_BYTES {
        return Err(format!(
            "文件 {}MB 超过 ZIP 预览上限 {}MB",
            size / 1024 / 1024,
            MAX_FILE_BYTES / 1024 / 1024
        ));
    }
    list_zip(&path, &name)
}

/// 纯解析核心:给定物理路径列目录,便于用真实 zip 单测。
pub fn list_zip(path: &std::path::Path, name: &str) -> Result<ZipPreview, String> {
    let file = std::fs::File::open(path).map_err(|e| format!("打开压缩包失败: {e}"))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| format!("解析 zip 失败: {e}"))?;
    let total = archive.len();
    let take = total.min(MAX_ENTRIES);
    let mut entries = Vec::with_capacity(take);
    for i in 0..take {
        let entry = archive
            .by_index(i)
            .map_err(|e| format!("读取条目失败: {e}"))?;
        entries.push(ZipPreviewEntry {
            path: entry
                .name()
                .map_err(|e| format!("读取条目名失败: {e}"))?
                .to_string(),
            size: entry.size(),
            compressed: entry.compressed_size(),
            is_dir: entry.is_dir(),
        });
    }
    Ok(ZipPreview {
        name: name.to_string(),
        entries,
        total,
        truncated: total > take,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::path::{Path, PathBuf};

    fn tmp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("maf-zip-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn make_zip(path: &Path, files: &[(&str, &str)]) {
        let file = std::fs::File::create(path).unwrap();
        let mut zw = zip::ZipWriter::new(file);
        let opts = zip::write::SimpleFileOptions::default();
        for (name, body) in files {
            zw.start_file(*name, opts).unwrap();
            zw.write_all(body.as_bytes()).unwrap();
        }
        zw.finish().unwrap();
    }

    #[test]
    fn lists_entries_with_sizes_and_chinese_names() {
        let dir = tmp_dir("list");
        let path = dir.join("a.zip");
        make_zip(&path, &[("src/说明.txt", "hello"), ("README.md", "world!")]);

        let out = list_zip(&path, "a.zip").unwrap();
        assert_eq!(out.name, "a.zip");
        assert_eq!(out.total, 2);
        assert!(!out.truncated);
        let names: Vec<&str> = out.entries.iter().map(|e| e.path.as_str()).collect();
        assert!(names.contains(&"src/说明.txt"), "实际: {names:?}");
        let readme = out.entries.iter().find(|e| e.path == "README.md").unwrap();
        assert_eq!(readme.size, 6);
        assert!(!readme.is_dir);
    }

    #[test]
    fn truncates_beyond_entry_limit_but_keeps_total() {
        let dir = tmp_dir("trunc");
        let path = dir.join("big.zip");
        let bodies: Vec<(String, String)> = (0..MAX_ENTRIES + 5)
            .map(|i| (format!("f{i}.txt"), "x".to_string()))
            .collect();
        let refs: Vec<(&str, &str)> = bodies
            .iter()
            .map(|(n, b)| (n.as_str(), b.as_str()))
            .collect();
        make_zip(&path, &refs);

        let out = list_zip(&path, "big.zip").unwrap();
        assert_eq!(out.entries.len(), MAX_ENTRIES);
        assert_eq!(out.total, MAX_ENTRIES + 5);
        assert!(out.truncated);
    }

    #[test]
    fn corrupt_zip_returns_error_not_panic() {
        let dir = tmp_dir("bad");
        let path = dir.join("bad.zip");
        std::fs::write(&path, b"not a zip").unwrap();
        let err = list_zip(&path, "bad.zip").unwrap_err();
        assert!(err.contains("解析 zip 失败"), "实际: {err}");
    }
}
