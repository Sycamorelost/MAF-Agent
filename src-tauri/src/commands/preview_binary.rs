//! 统一二进制预览读取 —— 附件 / 产物 / 工作区共用一套 MIME 与体积护栏。
//!
//! 之前只有图片能读(8MB、仅图片),导致工作区/产物里的 PDF、音频、视频预览失败;
//! 这里按来源解析 + MIME 映射统一返回 data URL。

use std::path::Path;

use base64::Engine as _;

use crate::commands::preview_source::{PreviewReadInput, data_url_mime, resolve_source};

/// 单次二进制预览的字节上限。
pub const MAX_BINARY_BYTES: u64 = 50 * 1024 * 1024;

#[derive(Debug, Clone, serde::Serialize)]
pub struct BinaryPreview {
    pub mime: String,
    pub size: u64,
    pub data_url: String,
}

/// 读取任意受支持来源的二进制文件为 data URL。
#[tauri::command]
pub fn preview_read_binary(input: PreviewReadInput) -> Result<BinaryPreview, String> {
    let (path, _name) = resolve_source(&input)?;
    read_binary_at(&path)
}

/// 纯读取核心:给定物理路径生成 data URL,便于用真实文件单测。
pub fn read_binary_at(path: &Path) -> Result<BinaryPreview, String> {
    let size = std::fs::metadata(path)
        .map_err(|_| "文件不存在或不可读".to_string())?
        .len();
    if size > MAX_BINARY_BYTES {
        return Err(format!(
            "文件 {}MB 超过二进制预览上限 {}MB",
            size / 1024 / 1024,
            MAX_BINARY_BYTES / 1024 / 1024
        ));
    }
    let bytes = std::fs::read(path).map_err(|e| format!("读取文件失败: {e}"))?;
    let mime = data_url_mime(&path.to_string_lossy());
    Ok(BinaryPreview {
        mime: mime.to_string(),
        size,
        data_url: format!(
            "data:{mime};base64,{}",
            base64::engine::general_purpose::STANDARD.encode(&bytes)
        ),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::preview_source::data_url_mime;

    fn tmp_file(tag: &str, ext: &str, body: &[u8]) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("maf-bin-{tag}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(format!("sample.{ext}"));
        std::fs::write(&path, body).unwrap();
        path
    }

    #[test]
    fn mime_mapping_covers_media_and_pdf() {
        assert_eq!(data_url_mime("a.pdf"), "application/pdf");
        assert_eq!(data_url_mime("a.MP3"), "audio/mpeg");
        assert_eq!(data_url_mime("a.webm"), "video/webm");
        assert_eq!(data_url_mime("a.bin"), "application/octet-stream");
    }

    #[test]
    fn reads_real_file_with_matching_mime() {
        let path = tmp_file("pdf", "pdf", b"%PDF-1.4 fake");
        let out = read_binary_at(&path).unwrap();
        assert_eq!(out.mime, "application/pdf");
        assert_eq!(out.size, 13);
        assert!(out.data_url.starts_with("data:application/pdf;base64,"));
    }

    #[test]
    fn missing_file_returns_error() {
        let missing = std::env::temp_dir().join("maf-bin-missing-file.bin");
        let _ = std::fs::remove_file(&missing);
        assert!(read_binary_at(&missing).is_err());
    }
}
