//! V57:笔记 / 产物版本历史索引(D-01)。
//!
//! 正文快照落盘 `data/versions/{kind}/{key}/`,本表只存索引、大小、SHA-256
//! 与源文件路径;删除会话/笔记时不强制级联,由版本页手动清理或保留份数淘汰。

use rusqlite::Connection;

/// V57 迁移:幂等建表 + 索引。
pub(crate) fn migrate_v57(tx: &Connection) -> rusqlite::Result<()> {
    tx.execute_batch(crate::doc_versions::DDL)
}

#[cfg(test)]
mod tests {
    use super::migrate_v57;
    use rusqlite::Connection;

    #[test]
    fn creates_table_and_is_idempotent() {
        let conn = Connection::open_in_memory().unwrap();
        migrate_v57(&conn).unwrap();
        migrate_v57(&conn).unwrap();
        let n: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='doc_versions'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(n, 1);
        let idx: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='index' AND name='idx_doc_versions_doc'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(idx, 1);
    }
}
