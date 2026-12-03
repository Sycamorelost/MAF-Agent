//! 预览读取的统一来源解析 —— attachment / deliverable → 物理路径 + 展示名。
//!
//! Office、ZIP、二进制预览共用这一套校验,避免每个预览命令各写一份路径规则:
//! - attachment 走附件资产表 + 完整性校验;
//! - deliverable 走会话工作区根 + `resolve_guarded`(相对路径不得越界)。

use std::path::PathBuf;

use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct PreviewReadInput {
    /// attachment | deliverable
    pub source: String,
    pub asset_id: Option<String>,
    pub path: Option<String>,
    pub session_id: Option<String>,
}

/// 把预览来源解析成物理路径和展示名。
pub fn resolve_source(input: &PreviewReadInput) -> Result<(PathBuf, String), String> {
    match input.source.as_str() {
        "attachment" => {
            let conn = crate::db::conn().lock().map_err(|e| e.to_string())?;
            // asset_id 优先;只有旧路径时按 stored_path 反查,避免入口各自处理
            let asset = match input.asset_id.as_deref() {
                Some(asset_id) => crate::attachment_assets::get_asset_on(&conn, asset_id)?,
                None => {
                    let path = input
                        .path
                        .as_deref()
                        .ok_or_else(|| "缺少 asset_id 或 path".to_string())?;
                    crate::attachment_assets::find_asset_by_path_on(&conn, path)?
                        .ok_or_else(|| "附件资产不存在".to_string())?
                }
            };
            crate::attachment_assets::verify_asset_on(&conn, &asset)?;
            Ok((PathBuf::from(&asset.stored_path), asset.display_name))
        }
        "deliverable" => {
            let rel = input
                .path
                .as_deref()
                .ok_or_else(|| "缺少 path".to_string())?;
            let root = crate::fs::text::root_for_session(input.session_id.as_deref())?;
            let full = crate::fs::paths::resolve_guarded(&root, rel)?;
            let name = full
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| rel.to_string());
            Ok((full, name))
        }
        other => Err(format!("未知 source: {other}")),
    }
}

/// data URL 使用的 MIME —— 预览与附件读取共用一份映射。
///
/// 音视频必须给具体类型:若返回 `application/octet-stream`,
/// WebView 的 `<audio>`/`<video>` 会直接判定“无法播放媒体”。
pub fn data_url_mime(path: &str) -> &'static str {
    let ext = path.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        "svg" => "image/svg+xml",
        "ico" => "image/x-icon",
        "pdf" => "application/pdf",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "m4a" => "audio/mp4",
        "aac" => "audio/aac",
        "flac" => "audio/flac",
        "ogg" | "oga" | "opus" => "audio/ogg",
        "weba" => "audio/webm",
        "mp4" | "m4v" => "video/mp4",
        "webm" => "video/webm",
        "mov" => "video/quicktime",
        "mkv" => "video/x-matroska",
        "ogv" => "video/ogg",
        "zip" => "application/zip",
        "json" => "application/json",
        "txt" | "md" | "log" | "csv" => "text/plain",
        _ => "application/octet-stream",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn audio_mimes_are_playable_types() {
        assert_eq!(data_url_mime("tone440.wav"), "audio/wav");
        assert_eq!(data_url_mime("a.MP3"), "audio/mpeg");
        assert_eq!(data_url_mime("voice.m4a"), "audio/mp4");
        assert_ne!(data_url_mime("clip.webm"), "application/octet-stream");
        assert_eq!(data_url_mime("clip.webm"), "video/webm");
    }

    #[test]
    fn unknown_and_image_mimes_stay_explicit() {
        assert_eq!(data_url_mime("a.png"), "image/png");
        assert_eq!(data_url_mime("a.JPG"), "image/jpeg");
        assert_eq!(data_url_mime("paper.pdf"), "application/pdf");
        assert_eq!(data_url_mime("blob.bin"), "application/octet-stream");
    }
}
