//! V61：文献模块（文献库 / 文献中心）删除后的收尾迁移。
//!
//! - 历史 `attachment_assets.scope='literature'` 归还附件分区；同内容资产先并引用再删行，
//!   避免 `(sha256, scope)` 唯一索引冲突（列可能不存在，先查 `pragma_table_info`）；
//! - 删除文献域遗留表（含 FTS 影子表、标签、关联、导入/合并日志）。
//!
//! 全部语句幂等；磁盘字节搬移由 `attachment_assets::adopt_literature_files` 完成。

use rusqlite::Connection;

/// V61 迁移：资产归并 + 清表。
pub(crate) fn migrate_v61(tx: &Connection) -> rusqlite::Result<()> {
    let has_scope: i64 = tx.query_row(
        "SELECT COUNT(*) FROM pragma_table_info('attachment_assets') WHERE name='scope'",
        [],
        |r| r.get(0),
    )?;
    if has_scope > 0 {
        tx.execute_batch(
            "DROP TABLE IF EXISTS _lit_dup;
             CREATE TEMP TABLE _lit_dup AS
               SELECT a.id AS old_id,
                      (SELECT a2.id FROM attachment_assets a2
                        WHERE a2.sha256=a.sha256 AND a2.scope='attachment' LIMIT 1) AS new_id
                 FROM attachment_assets a
                WHERE a.scope='literature' AND a.sha256 IS NOT NULL
                  AND EXISTS(SELECT 1 FROM attachment_assets a2
                              WHERE a2.sha256=a.sha256 AND a2.scope='attachment');
             UPDATE OR IGNORE attachment_references
                SET asset_id=(SELECT d.new_id FROM _lit_dup d
                               WHERE d.old_id=attachment_references.asset_id)
              WHERE asset_id IN (SELECT old_id FROM _lit_dup);
             DELETE FROM attachment_references WHERE asset_id IN (SELECT old_id FROM _lit_dup);
             DELETE FROM attachment_assets WHERE id IN (SELECT old_id FROM _lit_dup);
             DROP TABLE _lit_dup;
             UPDATE attachment_assets SET scope='attachment' WHERE scope='literature';",
        )?;
    }
    tx.execute_batch(
        "DROP TABLE IF EXISTS literature_excerpts_fts;
         DROP TABLE IF EXISTS literature_excerpt_tags;
         DROP TABLE IF EXISTS literature_excerpts;
         DROP TABLE IF EXISTS literature_item_tags;
         DROP TABLE IF EXISTS literature_links;
         DROP TABLE IF EXISTS literature_tags;
         DROP TABLE IF EXISTS literature_import_log;
         DROP TABLE IF EXISTS literature_merge_log;
         DROP TABLE IF EXISTS literature_items;",
    )
}

#[cfg(test)]
mod tests {
    use rusqlite::Connection;

    fn migrated() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        crate::db::schema::migrate(&conn).unwrap();
        conn
    }

    fn table_exists(conn: &Connection, name: &str) -> bool {
        conn.query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE name=?1",
            [name],
            |r| r.get::<_, i64>(0),
        )
        .unwrap()
            > 0
    }

    #[test]
    fn fresh_db_has_no_literature_tables() {
        let conn = migrated();
        for name in [
            "literature_items",
            "literature_links",
            "literature_excerpts",
            "literature_merge_log",
        ] {
            assert!(!table_exists(&conn, name), "新库不应再建 {name}");
        }
    }

    #[test]
    fn drops_legacy_tables_and_merges_duplicate_assets() {
        let conn = migrated();
        conn.execute_batch("PRAGMA foreign_keys=OFF;").unwrap();
        conn.execute_batch(
            "ALTER TABLE attachment_assets ADD COLUMN scope TEXT NOT NULL DEFAULT 'attachment';
             CREATE TABLE literature_items(id TEXT PRIMARY KEY);
             CREATE TABLE literature_links(item_id TEXT,kind TEXT,target_id TEXT,created TEXT);
             CREATE TABLE literature_excerpts(id TEXT PRIMARY KEY);
             CREATE TABLE literature_merge_log(id TEXT PRIMARY KEY);
             INSERT INTO attachment_assets(id,sha256,stored_path,display_name,kind,size,created,available,scope)
               VALUES('att-sha','sha-1','a.pdf','a.pdf','pdf',10,'now',1,'attachment'),
                     ('lit:sha-1','sha-1','p.pdf','p.pdf','pdf',10,'now',1,'literature'),
                     ('lit:sha-2','sha-2','q.pdf','q.pdf','pdf',10,'now',1,'literature');
             INSERT INTO attachment_references(id,asset_id,session_id,message_id,display_name,created)
               VALUES('r1','lit:sha-1','s1',1,'p.pdf','now');",
        )
        .unwrap();

        super::migrate_v61(&conn).unwrap();

        // 同 sha 的文献资产并入附件资产，会话引用不丢。
        let moved: String = conn
            .query_row(
                "SELECT asset_id FROM attachment_references WHERE id='r1'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(moved, "att-sha");
        let n: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM attachment_assets WHERE id='lit:sha-1'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(n, 0);
        // 无重复的文献资产直接归还附件分区。
        let scope: String = conn
            .query_row(
                "SELECT scope FROM attachment_assets WHERE id='lit:sha-2'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(scope, "attachment");
        for name in [
            "literature_items",
            "literature_links",
            "literature_excerpts",
            "literature_merge_log",
        ] {
            assert!(!table_exists(&conn, name), "应删除 {name}");
        }
        // 幂等：再跑一次不报错。
        super::migrate_v61(&conn).unwrap();
        conn.execute_batch("PRAGMA foreign_keys=ON;").unwrap();
        let version: i32 = conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(version, crate::db::schema::SCHEMA_VERSION);
    }
}
