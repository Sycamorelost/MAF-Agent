//! V54:状态岛文件中转改为「副本托管」——记录源文件路径,便于溯源与提示。
//!
//! 中转文件本体统一复制到 `<数据目录>/island_stash/` 下,不改动源文件;
//! 新增 `source_path` 记录来源位置(旧记录为空串,表示未托管副本)。

use rusqlite::Connection;

use super::migrate_v1::ensure_column;

/// V54 迁移:幂等加列。
pub(super) fn migrate_v54(tx: &Connection) -> rusqlite::Result<()> {
    ensure_column(
        tx,
        "island_stash",
        "source_path",
        "TEXT NOT NULL DEFAULT ''",
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::migrate_v54;
    use rusqlite::Connection;

    /// 空库执行迁移后应具备 source_path;重复执行不报错(幂等)。
    #[test]
    fn adds_source_path_column_idempotently() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE island_stash (id INTEGER PRIMARY KEY, name TEXT, kind TEXT,
             path TEXT, size INTEGER, created_at TEXT, expires_at TEXT);",
        )
        .unwrap();
        migrate_v54(&conn).unwrap();
        migrate_v54(&conn).unwrap();
        let mut st = conn.prepare("PRAGMA table_info(island_stash)").unwrap();
        let cols: Vec<String> = st
            .query_map([], |r| r.get::<_, String>(1))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        assert!(cols.iter().any(|c| c == "source_path"));
    }
}
