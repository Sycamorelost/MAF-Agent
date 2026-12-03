//! 附件保存 / 文本预览 / 字节读取命令。

use base64::Engine as _;

use crate::attachment::{self, AttachmentKind};

use super::meta::{
    AttachmentMeta, MAX_ATTACHMENT_BYTES, attachments_root, ensure_in_attachments_dir,
    extract_and_index, sanitize_name,
};

/// 保存附件:base64 → 落盘 → 分类 → 文本类立即提取文本。返回元数据(不含 base64)。
/// 改为 async 避免阻塞主线程(WebView2 大文件场景),catch_unwind 捕获解析 panic 防进程崩溃。
#[tauri::command]
pub async fn save_attachment(
    session_id: String,
    file_name: String,
    data_base64: String,
) -> Result<AttachmentMeta, String> {
    crate::memory::validate_id(&session_id)?;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(&data_base64)
        .map_err(|e| format!("base64 解码失败: {e}"))?;
    save_bytes(session_id, file_name, bytes).await
}

/// 从本地绝对路径导入附件(系统文件拖放 / 工作区「插入对话框」)。
/// 与 save_attachment 共用同一套安全闸、配额与提取管线。
#[tauri::command]
pub async fn save_attachment_from_path(
    session_id: String,
    path: String,
) -> Result<AttachmentMeta, String> {
    crate::memory::validate_id(&session_id)?;
    let p = std::path::Path::new(&path);
    let meta = std::fs::metadata(p).map_err(|e| format!("读取文件失败: {e}"))?;
    if !meta.is_file() {
        return Err("拖入的不是文件".into());
    }
    if meta.len() > MAX_ATTACHMENT_BYTES {
        return Err("附件超过 20MB 上限".into());
    }
    let file_name = p
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .ok_or_else(|| "缺少文件名".to_string())?;
    let bytes = std::fs::read(p).map_err(|e| format!("读取文件失败: {e}"))?;
    save_bytes(session_id, file_name, bytes).await
}

/// 保存字节的唯一实现:base64 与路径入口都走这里。
async fn save_bytes(
    session_id: String,
    file_name: String,
    bytes: Vec<u8>,
) -> Result<AttachmentMeta, String> {
    if bytes.is_empty() {
        return Err("附件内容为空".into());
    }
    // 单文件 20MB 护栏
    if bytes.len() as u64 > MAX_ATTACHMENT_BYTES {
        return Err("附件超过 20MB 上限".into());
    }
    // 权威安全闸:扩展名黑名单 + 可执行魔数(前端预检可被绕过,以此为准)
    let blocked = crate::settings::load().attachment_blocked_ext;
    crate::attachment_guard::check_attachment_allowed(&file_name, &bytes, &blocked)?;
    let kind = attachment::classify(&file_name);
    // 同一内容只登记一个资产；配额也按资产去重。
    let asset = {
        let conn = crate::db::conn().lock().map_err(|e| e.to_string())?;
        let asset_id = crate::attachment_assets::sha256_bytes(&bytes);
        crate::commands::attachment_quota::check_asset_quota_on(
            &conn,
            &session_id,
            &asset_id,
            bytes.len() as u64,
        )?;
        crate::attachment_assets::store_bytes_on(
            &conn,
            &attachments_root(),
            &file_name,
            kind,
            &bytes,
        )?
    };

    // 文本类立即提取并分块驻留(失败不阻塞附件保存,仅无 extracted_text)。
    let path_str = asset.stored_path.clone();
    let (extracted_text, extract_note, chunk_count, summary, doc_id) =
        extract_and_index(&session_id, &file_name, kind, &path_str);

    Ok(AttachmentMeta {
        name: file_name,
        doc_id,
        path: path_str,
        kind: kind.as_str().to_string(),
        size: bytes.len() as u64,
        extracted_text,
        chunk_count,
        summary,
        extract_note,
        asset_id: Some(asset.id),
        reference_id: None,
    })
}

/// 只提取文本、不落盘:供「去 AI 味」工作台等页面把拖入的文件直接填进输入区。
/// 写临时文件后复用统一提取管线(编码/格式处理一致),用完即删。
#[tauri::command]
pub async fn extract_text_preview(
    file_name: String,
    data_base64: String,
) -> Result<String, String> {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(&data_base64)
        .map_err(|e| format!("base64 解码失败: {e}"))?;
    if bytes.is_empty() {
        return Err("文件内容为空".into());
    }
    if bytes.len() as u64 > MAX_ATTACHMENT_BYTES {
        return Err("文件超过 20MB 上限".into());
    }
    // 与 save_attachment 同一套安全闸,防止预览入口被用来读可执行文件
    let blocked = crate::settings::load().attachment_blocked_ext;
    crate::attachment_guard::check_attachment_allowed(&file_name, &bytes, &blocked)?;
    let kind = attachment::classify(&file_name);
    if matches!(kind, AttachmentKind::Image | AttachmentKind::Other) {
        return Err("该格式不支持文本提取(请直接粘贴文本)".into());
    }
    let tmp = std::env::temp_dir().join(format!(
        "maf-preview-{}-{}",
        std::process::id(),
        sanitize_name(&file_name)
    ));
    std::fs::write(&tmp, &bytes).map_err(|e| format!("写入临时文件失败: {e}"))?;
    let raw = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        attachment::extract_text(&tmp, kind)
    }))
    .ok()
    .and_then(|r| r.ok())
    .flatten();
    let _ = std::fs::remove_file(&tmp);
    match raw {
        Some(t) if !t.trim().is_empty() => {
            Ok(attachment::clamp_text(&t, attachment::EXTRACT_BUDGET_CHARS)
                .trim()
                .to_string())
        }
        _ => Err(if kind == AttachmentKind::Pdf {
            "未提取到文本:可能是扫描版 PDF(需 OCR / 视觉模型)".into()
        } else {
            "文本提取失败或该格式无文本层".into()
        }),
    }
}

/// 读取附件字节并返回 data URL(前端渲染历史图片附件用)。
#[tauri::command]
pub async fn read_attachment_data(path: String) -> Result<String, String> {
    let p = std::path::Path::new(&path);
    // 白名单校验:只允许读 attachments 目录内的文件(防任意文件读取)
    ensure_in_attachments_dir(p)?;
    {
        let conn = crate::db::conn().lock().map_err(|e| e.to_string())?;
        if let Some(asset) = crate::attachment_assets::find_asset_by_path_on(&conn, &path)? {
            crate::attachment_assets::verify_asset_on(&conn, &asset)?;
        }
    }
    let bytes = std::fs::read(p).map_err(|e| format!("读取附件失败: {e}"))?;
    Ok(format!(
        "data:{};base64,{}",
        crate::commands::preview_source::data_url_mime(&path),
        base64::engine::general_purpose::STANDARD.encode(&bytes)
    ))
}

/// PreviewHost 元信息查询:通过 asset_id 返回物理路径、大小、mime、mtime。
/// 供 descriptor 推断 renderer / capability / cache version 使用。
#[tauri::command]
pub fn preview_get_asset_info(asset_id: String) -> Result<AssetPreviewInfo, String> {
    let conn = crate::db::conn().lock().map_err(|e| e.to_string())?;
    let asset = crate::attachment_assets::get_asset_on(&conn, &asset_id)?;
    crate::attachment_assets::verify_asset_on(&conn, &asset)?;

    let p = std::path::Path::new(&asset.stored_path);
    let size = std::fs::metadata(p)
        .map_err(|_| "附件文件丢失".to_string())?
        .len();
    let mtime_ms = std::fs::metadata(p)
        .ok()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);

    let mime = asset.mime.clone().unwrap_or_else(|| {
        // 后端 classify 能覆盖图片/常见文本,兜底 application/octet-stream
        let name = asset.display_name.as_str();
        crate::attachment::classify(name).as_str().to_string()
    });

    Ok(AssetPreviewInfo {
        asset_id: asset.id.clone(),
        stored_path: asset.stored_path,
        display_name: asset.display_name,
        mime,
        size,
        mtime_ms,
        available: asset.available,
    })
}

/// PreviewHost 附件元信息 —— 前端 content.ts 路由和 descriptor 推断使用。
#[derive(Debug, Clone, serde::Serialize)]
pub struct AssetPreviewInfo {
    pub asset_id: String,
    pub stored_path: String,
    pub display_name: String,
    pub mime: String,
    pub size: u64,
    pub mtime_ms: i64,
    pub available: bool,
}

/// 通过路径反查 asset info（Inspector ArtifactsTab 只存 path）。
#[tauri::command]
pub fn preview_get_asset_info_by_path(path: String) -> Result<AssetPreviewInfo, String> {
    let conn = crate::db::conn().lock().map_err(|e| e.to_string())?;
    let asset = crate::attachment_assets::find_asset_by_path_on(&conn, &path)?
        .ok_or_else(|| "附件资产不存在".to_string())?;
    crate::attachment_assets::verify_asset_on(&conn, &asset)?;

    let p = std::path::Path::new(&asset.stored_path);
    let size = std::fs::metadata(p)
        .map_err(|_| "附件文件丢失".to_string())?
        .len();
    let mtime_ms = std::fs::metadata(p)
        .ok()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0);
    let mime = asset.mime.clone().unwrap_or_else(|| {
        let name = asset.display_name.as_str();
        crate::attachment::classify(name).as_str().to_string()
    });

    Ok(AssetPreviewInfo {
        asset_id: asset.id,
        stored_path: asset.stored_path,
        display_name: asset.display_name,
        mime,
        size,
        mtime_ms,
        available: asset.available,
    })
}

/// 附件文本分页读取 —— 参照 fs_text_page 的 byte_offset 续读设计。
/// 返回 (文本, 下一页 byte_offset / 无更多则 None, 总字节数)。
#[tauri::command]
pub fn preview_read_attachment_text(
    asset_id: String,
    byte_offset: Option<u64>,
    max_chars: Option<usize>,
) -> Result<PreviewTextPage, String> {
    let conn = crate::db::conn().lock().map_err(|e| e.to_string())?;
    let asset = crate::attachment_assets::get_asset_on(&conn, &asset_id)?;
    crate::attachment_assets::verify_asset_on(&conn, &asset)?;

    let path = std::path::PathBuf::from(&asset.stored_path);
    let total_bytes = std::fs::metadata(&path)
        .map_err(|_| "附件文件丢失".to_string())?
        .len();

    let start = byte_offset.unwrap_or(0) as usize;
    let max = max_chars.unwrap_or(200_000);
    let cap = (max * 4).min(total_bytes as usize);
    if start >= total_bytes as usize {
        return Ok(PreviewTextPage {
            text: String::new(),
            next_byte: None,
            total_bytes,
        });
    }

    use std::io::{Read, Seek, SeekFrom};
    let mut file = std::fs::File::open(&path).map_err(|e| format!("读取附件失败: {e}"))?;
    file.seek(SeekFrom::Start(start as u64))
        .map_err(|e| format!("seek 失败: {e}"))?;
    let mut buf = vec![0u8; cap];
    let n = file.read(&mut buf).map_err(|e| format!("读取失败: {e}"))?;
    buf.truncate(n);

    let text = String::from_utf8_lossy(&buf).to_string();
    let consumed_bytes = text.len();
    let has_more = consumed_bytes >= buf.len() && start + consumed_bytes < total_bytes as usize;
    let next_byte = if has_more {
        Some((start + consumed_bytes) as u64)
    } else {
        None
    };

    let _ = n;
    Ok(PreviewTextPage {
        text,
        next_byte,
        total_bytes,
    })
}

/// 附件文本分页返回结构。
#[derive(Debug, Clone, serde::Serialize)]
pub struct PreviewTextPage {
    pub text: String,
    pub next_byte: Option<u64>,
    pub total_bytes: u64,
}
