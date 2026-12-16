//! 附件内容资产：完整 SHA-256、规范存储路径与完整性校验。

mod migrate;

#[cfg(test)]
pub(crate) use migrate::migrate_legacy_from;
pub(crate) use migrate::{adopt_literature_files, migrate_legacy};

use std::io::Read;
use std::path::{Path, PathBuf};

use rusqlite::{Connection, OptionalExtension};
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::attachment::{AttachmentKind, sanitize_name};

pub(crate) const ASSET_COLUMNS: &str =
    "id,sha256,stored_path,display_name,kind,mime,size,created,last_verified,available";

#[derive(Debug, Clone, Serialize)]
pub(crate) struct AssetRecord {
    pub id: String,
    pub sha256: Option<String>,
    pub stored_path: String,
    pub display_name: String,
    pub kind: String,
    pub mime: Option<String>,
    pub size: u64,
    pub created: String,
    pub last_verified: Option<String>,
    pub available: bool,
}

pub(crate) fn asset_from_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<AssetRecord> {
    Ok(AssetRecord {
        id: r.get(0)?,
        sha256: r.get(1)?,
        stored_path: r.get(2)?,
        display_name: r.get(3)?,
        kind: r.get(4)?,
        mime: r.get(5)?,
        size: r.get::<_, i64>(6)?.max(0) as u64,
        created: r.get(7)?,
        last_verified: r.get(8)?,
        available: r.get::<_, i64>(9)? != 0,
    })
}

pub(crate) fn sha256_bytes(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn sha256_file(path: &Path) -> Result<String, String> {
    let mut file = std::fs::File::open(path).map_err(|e| format!("附件不可读: {e}"))?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let n = file
            .read(&mut buffer)
            .map_err(|e| format!("读取附件失败: {e}"))?;
        if n == 0 {
            break;
        }
        hasher.update(&buffer[..n]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

pub(crate) fn normalize_path(path: &Path) -> String {
    let text = path
        .canonicalize()
        .unwrap_or_else(|_| path.to_path_buf())
        .to_string_lossy()
        .replace('/', "\\");
    #[cfg(windows)]
    return text.to_lowercase();
    #[cfg(not(windows))]
    text
}

pub(crate) fn find_asset_on(conn: &Connection, id: &str) -> Result<Option<AssetRecord>, String> {
    conn.query_row(
        &format!("SELECT {ASSET_COLUMNS} FROM attachment_assets WHERE id=?1"),
        [id],
        asset_from_row,
    )
    .optional()
    .map_err(|e| e.to_string())
}

pub(crate) fn get_asset_on(conn: &Connection, id: &str) -> Result<AssetRecord, String> {
    find_asset_on(conn, id)?.ok_or_else(|| "附件资产不存在".into())
}

pub(crate) fn find_asset_by_path_on(
    conn: &Connection,
    path: &str,
) -> Result<Option<AssetRecord>, String> {
    let wanted = normalize_path(Path::new(path));
    let mut stmt = conn
        .prepare(&format!("SELECT {ASSET_COLUMNS} FROM attachment_assets"))
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], asset_from_row)
        .map_err(|e| e.to_string())?;
    for row in rows {
        let asset = row.map_err(|e| e.to_string())?;
        if normalize_path(Path::new(&asset.stored_path)) == wanted {
            return Ok(Some(asset));
        }
    }
    Ok(None)
}

/// 同一内容散列复用（按字节去重，不区分来源）。
fn find_asset_by_digest_on(conn: &Connection, digest: &str) -> Result<Option<AssetRecord>, String> {
    conn.query_row(
        &format!(
            "SELECT {ASSET_COLUMNS} FROM attachment_assets \
             WHERE sha256=?1 ORDER BY created LIMIT 1"
        ),
        rusqlite::params![digest],
        asset_from_row,
    )
    .optional()
    .map_err(|e| e.to_string())
}

fn insert_asset_on(conn: &Connection, asset: &AssetRecord) -> Result<(), String> {
    conn.execute(
        "INSERT INTO attachment_assets(id,sha256,stored_path,display_name,kind,mime,size,created,last_verified,available)
         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
        rusqlite::params![
            asset.id,
            asset.sha256,
            asset.stored_path,
            asset.display_name,
            asset.kind,
            asset.mime,
            asset.size as i64,
            asset.created,
            asset.last_verified,
            asset.available as i64
        ],
    )
    .map_err(|e| format!("保存附件资产失败: {e}"))?;
    Ok(())
}

/// 新上传按内容寻址；重复内容直接复用既有资产和磁盘字节。
pub(crate) fn store_bytes_on(
    conn: &Connection,
    root: &Path,
    name: &str,
    kind: AttachmentKind,
    bytes: &[u8],
) -> Result<AssetRecord, String> {
    store_in(conn, &root.join("assets"), name, kind, bytes)
}

fn store_in(
    conn: &Connection,
    base: &Path,
    name: &str,
    kind: AttachmentKind,
    bytes: &[u8],
) -> Result<AssetRecord, String> {
    let digest = sha256_bytes(bytes);
    if let Some(asset) = find_asset_by_digest_on(conn, &digest)? {
        let path = PathBuf::from(&asset.stored_path);
        if path.exists() {
            verify_asset_on(conn, &asset)?;
        } else {
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            std::fs::write(&path, bytes).map_err(|e| format!("恢复附件资产失败: {e}"))?;
            conn.execute(
                "UPDATE attachment_assets SET available=1,last_verified=?2 WHERE id=?1",
                rusqlite::params![asset.id, chrono::Local::now().to_rfc3339()],
            )
            .map_err(|e| e.to_string())?;
        }
        return get_asset_on(conn, &asset.id);
    }

    let id = digest.clone();
    let dir = base.join(&digest[..2]);
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建附件资产目录失败: {e}"))?;
    let path = dir.join(format!("{digest}_{}", sanitize_name(name)));
    if !path.exists() {
        std::fs::write(&path, bytes).map_err(|e| format!("写入附件资产失败: {e}"))?;
    }
    if sha256_file(&path)? != digest {
        return Err("附件写入后完整性校验失败".into());
    }
    let now = chrono::Local::now().to_rfc3339();
    let asset = AssetRecord {
        id: id.clone(),
        sha256: Some(digest),
        stored_path: path
            .canonicalize()
            .unwrap_or(path)
            .to_string_lossy()
            .into_owned(),
        display_name: name.into(),
        kind: kind.as_str().into(),
        mime: None,
        size: bytes.len() as u64,
        created: now.clone(),
        last_verified: Some(now),
        available: true,
    };
    insert_asset_on(conn, &asset)?;
    Ok(asset)
}

/// 显式创建独立物理副本；内容散列相同，但资产身份、路径和生命周期独立。
pub(crate) fn copy_asset_on(
    conn: &Connection,
    root: &Path,
    source: &AssetRecord,
    copy_id: &str,
) -> Result<AssetRecord, String> {
    let uuid = copy_id
        .strip_prefix("copy:")
        .expect("独立副本 id 由内部统一生成");
    let digest = source
        .sha256
        .clone()
        .ok_or_else(|| "离线附件不能创建独立副本".to_string())?;
    let dir = root.join("assets").join("copies");
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建独立副本目录失败: {e}"))?;
    let path = dir.join(format!("{uuid}_{}", sanitize_name(&source.display_name)));
    std::fs::copy(&source.stored_path, &path).map_err(|e| format!("创建独立副本失败: {e}"))?;
    let valid = std::fs::metadata(&path).map(|m| m.len()).ok() == Some(source.size)
        && sha256_file(&path).as_deref() == Ok(digest.as_str());
    if !valid {
        let _ = std::fs::remove_file(&path);
        return Err("独立副本写入后完整性校验失败".into());
    }
    let now = chrono::Local::now().to_rfc3339();
    let asset = AssetRecord {
        id: copy_id.into(),
        sha256: Some(digest),
        stored_path: path
            .canonicalize()
            .unwrap_or(path)
            .to_string_lossy()
            .into_owned(),
        display_name: source.display_name.clone(),
        kind: source.kind.clone(),
        mime: source.mime.clone(),
        size: source.size,
        created: now.clone(),
        last_verified: Some(now),
        available: true,
    };
    if let Err(error) = insert_asset_on(conn, &asset) {
        let _ = std::fs::remove_file(&asset.stored_path);
        return Err(error);
    }
    Ok(asset)
}

/// 使用资产前复检完整散列，禁止外部替换悄悄污染旧引用。
pub(crate) fn verify_asset_on(conn: &Connection, asset: &AssetRecord) -> Result<(), String> {
    if !asset.available {
        return Err("附件文件已丢失，请重新上传后再引用".into());
    }
    let path = Path::new(&asset.stored_path);
    let size = std::fs::metadata(path)
        .map_err(|_| "附件文件已丢失，请重新上传后再引用".to_string())?
        .len();
    let expected = asset
        .sha256
        .as_deref()
        .ok_or_else(|| "附件缺少内容散列，请重新上传后再引用".to_string())?;
    let matches = size == asset.size && sha256_file(path)? == expected;
    if !matches {
        return Err("附件已被外部修改，请重新上传为新附件；旧引用保持不变".into());
    }
    conn.execute(
        "UPDATE attachment_assets SET last_verified=?2 WHERE id=?1",
        rusqlite::params![asset.id, chrono::Local::now().to_rfc3339()],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

pub(crate) fn delete_asset_on(conn: &Connection, id: &str) -> Result<(), String> {
    conn.execute("DELETE FROM attachment_assets WHERE id=?1", [id])
        .map_err(|e| e.to_string())?;
    Ok(())
}
