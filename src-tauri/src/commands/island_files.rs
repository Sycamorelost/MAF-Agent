//! 状态岛文件中转的图形化入口与「副本托管」。
//!
//! 设计要点:
//! - 拖入 / 选择文件都会被**复制**到 `<数据目录>/island_stash/` 下的独立副本,
//!   源文件只读不动,避免中转站里的打开、移动、另存为误伤原件;
//! - 数据库登记副本路径 + 源文件路径(`source_path`),中转站的所有操作都只对副本生效;
//! - 移除 / 清空只删副本,从不触碰源文件。
//!
//! 拆分说明:本文件负责「入库 + 公共工具」,对外的打开 / 定位 / 另存为 / 移除
//! 在 `island_transfer`;两处共享 `stash_dir` / `kind_of` / `delete_copy`。

use std::path::{Path, PathBuf};

use rusqlite::Connection;
use tauri::AppHandle;
use tauri_plugin_dialog::DialogExt;

use super::island_store;

/// 中转副本目录(不存在时创建)。整站文件都住在这里,便于一次性清理。
pub fn stash_dir() -> Result<PathBuf, String> {
    let dir = crate::paths::data_dir().join("island_stash");
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建中转目录失败: {e}"))?;
    Ok(dir)
}

/// 清理没有任何记录引用的缓存副本。
///
/// 拖出成功后记录立即删除,但缓存文件还要留给资源管理器的异步传输去读,
/// 所以本次运行里可能残留几个「无主」文件;下次启动统一清掉。
/// 用 `remove_file`,不进回收站。
pub fn purge_orphans() {
    let Ok(dir) = stash_dir() else { return };
    let mut keep = std::collections::HashSet::new();
    if let Ok(conn) = island_store::lock() {
        if let Ok(mut stmt) = conn.prepare("SELECT path FROM island_stash") {
            if let Ok(rows) = stmt.query_map([], |r| r.get::<_, String>(0)) {
                for p in rows.flatten() {
                    keep.insert(p);
                }
            }
        }
    }
    if let Ok(entries) = std::fs::read_dir(&dir) {
        for e in entries.flatten() {
            let path = e.path();
            if !path.is_file() {
                continue;
            }
            if !keep.contains(path.to_string_lossy().as_ref()) {
                let _ = std::fs::remove_file(&path);
            }
        }
    }
}

/// 按扩展名归类中转条目:image / text / archive / doc / file。
pub fn kind_of(path: &str) -> &'static str {
    let ext = Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "svg" | "ico" => "image",
        "md" | "txt" | "json" | "csv" | "log" | "yaml" | "yml" | "toml" | "xml" => "text",
        "zip" | "7z" | "rar" | "tar" | "gz" | "bz2" | "xz" => "archive",
        "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" => "doc",
        _ => "file",
    }
}

/// 同名文件重复拖入时追加序号,避免副本互相覆盖。
pub fn unique_path(dir: &Path, name: &str) -> PathBuf {
    let candidate = dir.join(name);
    if !candidate.exists() {
        return candidate;
    }
    let base = Path::new(name);
    let stem = base.file_stem().and_then(|s| s.to_str()).unwrap_or("file");
    let ext = base.extension().and_then(|s| s.to_str()).unwrap_or("");
    for i in 1..10_000 {
        let next = if ext.is_empty() {
            dir.join(format!("{stem}-{i}"))
        } else {
            dir.join(format!("{stem}-{i}.{ext}"))
        };
        if !next.exists() {
            return next;
        }
    }
    dir.join(name)
}

/// 只删除中转目录内部的副本(防止历史脏数据指到用户磁盘别处)。
pub fn delete_copy(path: &str) {
    let Ok(dir) = stash_dir() else { return };
    let p = Path::new(path);
    if p.starts_with(&dir) && p.exists() {
        let _ = std::fs::remove_file(p);
    }
}

/// 剔除副本文件已经丢失的中转记录,返回清理条数。
///
/// 这类脏数据常见于缓存被外部清理 / 上一轮异步删除未完成;若继续展示,用户拖出
/// 时只会拿到「副本不存在」的静默失败。列表和统计查询前都先做一次,保证横条计数
/// 与浮窗内容一致。
pub fn prune_missing(conn: &Connection) -> usize {
    let mut missing = Vec::new();
    if let Ok(mut stmt) = conn.prepare("SELECT id, path FROM island_stash") {
        if let Ok(rows) = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))
        {
            for row in rows.flatten() {
                let (id, path) = row;
                if !Path::new(&path).exists() {
                    missing.push(id);
                }
            }
        }
    }
    let mut removed = 0;
    for id in missing {
        if conn
            .execute("DELETE FROM island_stash WHERE id = ?1", [id])
            .is_ok()
        {
            removed += 1;
        }
    }
    removed
}

/// 复制单个源文件进中转目录并落库;目录 / 空路径 / 读不到的文件一律跳过。
fn import_one(conn: &Connection, dir: &Path, src: &str, created: &str) {
    let source = Path::new(src.trim());
    if src.trim().is_empty() || !source.is_file() {
        return;
    }
    let name = source
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("file")
        .to_string();
    let target = unique_path(dir, &name);
    if std::fs::copy(source, &target).is_err() {
        return;
    }
    let size = std::fs::metadata(&target)
        .map(|m| m.len() as i64)
        .unwrap_or(0);
    let copy_path = target.display().to_string();
    let _ = conn.execute(
        "INSERT INTO island_stash (name, kind, path, source_path, size, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        rusqlite::params![name, kind_of(&name), copy_path, src.trim(), size, created],
    );
}

/// 批量导入(复制)本地路径,返回成功条数。
fn import_paths(paths: &[String]) -> Result<usize, String> {
    let dir = stash_dir()?;
    let created = chrono::Utc::now().to_rfc3339();
    let conn = island_store::lock()?;
    let before: i64 = conn
        .query_row("SELECT COUNT(*) FROM island_stash", [], |r| r.get(0))
        .unwrap_or(0);
    for p in paths {
        import_one(&conn, &dir, p, &created);
    }
    let after: i64 = conn
        .query_row("SELECT COUNT(*) FROM island_stash", [], |r| r.get(0))
        .unwrap_or(before);
    Ok((after - before).max(0) as usize)
}

/// 打开系统文件选择器(多选),选中的文件复制进中转站;返回新增条数。
#[tauri::command]
pub async fn island_pick_files(app: AppHandle) -> Result<usize, String> {
    let picker = {
        let app = app.clone();
        move || {
            app.dialog()
                .file()
                .set_title("选择要中转的文件")
                .blocking_pick_files()
        }
    };
    let picked = tauri::async_runtime::spawn_blocking(picker)
        .await
        .map_err(|e| format!("打开文件选择器失败: {e}"))?
        .unwrap_or_default()
        .into_iter()
        .filter_map(|p| p.into_path().ok())
        .map(|p| p.display().to_string())
        .collect::<Vec<_>>();
    let n = import_paths(&picked)?;
    super::island::emit_update(&app);
    Ok(n)
}

/// 拖入文件(前端 onDragDropEvent 传来的本地路径)批量复制入库;返回新增条数。
#[tauri::command]
pub fn island_drop_paths(app: AppHandle, paths: Vec<String>) -> Result<usize, String> {
    let n = import_paths(&paths)?;
    super::island::emit_update(&app);
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::{kind_of, prune_missing, unique_path};
    use rusqlite::Connection;

    /// 常见扩展名应归类到对应类型,未知扩展名回落到 file。
    #[test]
    fn kind_maps_by_extension() {
        assert_eq!(kind_of("D:/a/b.PNG"), "image");
        assert_eq!(kind_of("D:/a/readme.md"), "text");
        assert_eq!(kind_of("D:/a/pack.tar.gz"), "archive");
        assert_eq!(kind_of("D:/a/paper.pdf"), "doc");
        assert_eq!(kind_of("D:/a/run.exe"), "file");
        assert_eq!(kind_of("D:/a/noext"), "file");
    }

    /// 同名副本应追加序号,而不是覆盖已有文件。
    #[test]
    fn duplicate_names_get_suffix() {
        let dir = std::env::temp_dir().join("e2e-island-unique");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.txt"), b"1").unwrap();
        let second = unique_path(&dir, "a.txt");
        assert_eq!(second.file_name().unwrap().to_str().unwrap(), "a-1.txt");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 列表 / 统计前要剔除副本已丢失的记录,避免用户拖到无效条目。
    #[test]
    fn prune_missing_removes_only_missing_rows() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE island_stash (id INTEGER PRIMARY KEY, path TEXT NOT NULL)",
        )
        .unwrap();
        let dir = std::env::temp_dir().join("e2e-island-prune");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let valid = dir.join("valid.txt");
        std::fs::write(&valid, b"ok").unwrap();
        conn.execute(
            "INSERT INTO island_stash (id, path) VALUES (?1, ?2)",
            rusqlite::params![1, valid.to_string_lossy()],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO island_stash (id, path) VALUES (?1, ?2)",
            rusqlite::params![2, dir.join("missing.txt").to_string_lossy()],
        )
        .unwrap();

        assert_eq!(prune_missing(&conn), 1);
        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM island_stash", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 1);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
