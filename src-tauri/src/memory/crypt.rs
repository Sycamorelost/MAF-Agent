//! W2.5 记忆字段加密执行器:切换开关时同步既有正文,并提供只读统计。
//!
//! 与 [`crate::field_crypt`] 配合:关闭时 `sweep` 不做任何写入(逐字节不变);
//! 开启时把明文正文加密为 `enc:` 密文;关闭时把密文还原为明文,
//! 保证开关可以来回切换而不会留下不可读数据。

use rusqlite::{Connection, params};

use crate::field_crypt;

/// 一次同步的结果(设置页提示用)。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize)]
pub struct SweepReport {
    pub encrypted: usize,
    pub decrypted: usize,
}

/// 单表同步:`compute` 返回需要写入的新值,None 表示跳过。
fn sweep_table(
    tx: &Connection,
    select: &str,
    update: &str,
    enabled: bool,
    report: &mut SweepReport,
) -> Result<(), String> {
    let rows: Vec<(i64, String)> = {
        let mut stmt = tx.prepare(select).map_err(|e| e.to_string())?;
        let iter = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(|e| e.to_string())?;
        iter.collect::<rusqlite::Result<_>>()
            .map_err(|e| e.to_string())?
    };
    for (id, content) in rows {
        if enabled {
            if field_crypt::is_encrypted(&content) {
                continue;
            }
            let stored = field_crypt::protect_with(true, &content)?;
            if stored == content {
                continue;
            }
            tx.execute(update, params![stored, id])
                .map_err(|e| format!("加密记忆字段失败: {e}"))?;
            report.encrypted += 1;
        } else if field_crypt::is_encrypted(&content) {
            let plain = field_crypt::reveal(&content)?;
            tx.execute(update, params![plain, id])
                .map_err(|e| format!("解密记忆字段失败: {e}"))?;
            report.decrypted += 1;
        }
    }
    Ok(())
}

/// 按开关同步记忆条目与条目版本的正文字段(单事务,失败整体回滚)。
pub fn sweep(conn: &Connection, enabled: bool) -> Result<SweepReport, String> {
    let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;
    let mut report = SweepReport::default();
    sweep_table(
        &tx,
        "SELECT id, content FROM memory_entries",
        "UPDATE memory_entries SET content=?1 WHERE id=?2",
        enabled,
        &mut report,
    )?;
    sweep_table(
        &tx,
        "SELECT id, content FROM memory_entry_versions",
        "UPDATE memory_entry_versions SET content=?1 WHERE id=?2",
        enabled,
        &mut report,
    )?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(report)
}

/// 条目正文加密统计:(已加密条数, 总条数)。
pub fn entry_counts(conn: &Connection) -> Result<(usize, usize), String> {
    let mut stmt = conn
        .prepare("SELECT content FROM memory_entries")
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| r.get::<_, String>(0))
        .map_err(|e| e.to_string())?;
    let mut total = 0usize;
    let mut encrypted = 0usize;
    for row in rows {
        total += 1;
        if field_crypt::is_encrypted(&row.map_err(|e| e.to_string())?) {
            encrypted += 1;
        }
    }
    Ok((encrypted, total))
}

/// 设置页状态(不含任何密钥内容)。
pub fn status(conn: &Connection, enabled: bool) -> Result<field_crypt::EncryptionStatus, String> {
    let (encrypted, total) = entry_counts(conn)?;
    Ok(field_crypt::EncryptionStatus {
        enabled,
        encrypted,
        total,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::entries::{self, EntryInput, EntryPatch};

    fn mem_conn() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE sessions(id TEXT PRIMARY KEY, project_id TEXT);
             INSERT INTO sessions(id,project_id) VALUES('s1','');
             CREATE TABLE memory_entries (
               id INTEGER PRIMARY KEY AUTOINCREMENT, scope TEXT NOT NULL,
               owner_id TEXT NOT NULL DEFAULT '', kind TEXT NOT NULL DEFAULT 'fact',
               title TEXT NOT NULL DEFAULT '', content TEXT NOT NULL,
               source TEXT NOT NULL DEFAULT 'manual', status TEXT NOT NULL DEFAULT 'active',
               pinned INTEGER NOT NULL DEFAULT 0, confidence REAL NOT NULL DEFAULT 1.0,
               dedupe_key TEXT NOT NULL DEFAULT '', source_session TEXT, source_msg_id INTEGER,
               created TEXT NOT NULL, updated TEXT NOT NULL);
             CREATE TABLE memory_entry_versions (
               id INTEGER PRIMARY KEY AUTOINCREMENT, entry_id INTEGER NOT NULL,
               title TEXT NOT NULL DEFAULT '', content TEXT NOT NULL,
               note TEXT NOT NULL DEFAULT '', created TEXT NOT NULL);
             CREATE TABLE memory_audit (
               id INTEGER PRIMARY KEY AUTOINCREMENT, action TEXT NOT NULL,
               scope TEXT NOT NULL DEFAULT '', owner_id TEXT NOT NULL DEFAULT '',
               entry_id INTEGER, detail TEXT NOT NULL DEFAULT '', created TEXT NOT NULL);",
        )
        .unwrap();
        conn
    }

    fn input(content: &str) -> EntryInput {
        EntryInput {
            scope: "session".into(),
            owner_id: "s1".into(),
            kind: "fact".into(),
            title: "加密正文".into(),
            content: content.into(),
            source: "manual".into(),
            status: None,
            pinned: false,
            confidence: 1.0,
            source_session: None,
            source_msg_id: None,
        }
    }

    fn raw_contents(conn: &Connection) -> Vec<String> {
        let mut stmt = conn
            .prepare("SELECT content FROM memory_entries ORDER BY id")
            .unwrap();
        let rows = stmt.query_map([], |r| r.get::<_, String>(0)).unwrap();
        rows.collect::<rusqlite::Result<Vec<_>>>().unwrap()
    }

    #[test]
    fn disabled_sweep_leaves_bytes_untouched() {
        let conn = mem_conn();
        let e = entries::create(&conn, input("明文正文")).unwrap();
        assert_eq!(e.content, "明文正文");
        let before = raw_contents(&conn);
        let report = sweep(&conn, false).unwrap();
        assert!(report.encrypted == 0 && report.decrypted == 0);
        assert_eq!(raw_contents(&conn), before);
    }

    #[test]
    fn enabled_sweep_encrypts_entries_and_versions_then_reverts() {
        let conn = mem_conn();
        let e = entries::create(&conn, input("第一版")).unwrap();
        entries::update(
            &conn,
            EntryPatch {
                id: e.id,
                title: None,
                content: Some("第二版".into()),
                kind: None,
                pinned: None,
                status: None,
            },
            "edit",
        )
        .unwrap();

        let report = sweep(&conn, true).unwrap();
        assert_eq!(report.encrypted, 2, "1 条正文 + 1 条版本快照");
        for raw in raw_contents(&conn) {
            assert!(field_crypt::is_encrypted(&raw), "落盘必须是密文");
        }
        let version_raw: String = conn
            .query_row("SELECT content FROM memory_entry_versions", [], |r| {
                r.get(0)
            })
            .unwrap();
        assert!(field_crypt::is_encrypted(&version_raw));

        // 再同步一次是幂等的:已是密文的跳过
        assert_eq!(sweep(&conn, true).unwrap().encrypted, 0);
        // 读取路径仍返回明文
        assert_eq!(
            entries::get(&conn, e.id).unwrap().unwrap().content,
            "第二版"
        );
        assert_eq!(
            entries::list_versions(&conn, e.id).unwrap()[0].content,
            "第一版"
        );

        let back = sweep(&conn, false).unwrap();
        assert_eq!(back.decrypted, 2, "关闭后还原为明文");
        assert!(!raw_contents(&conn)[0].starts_with("enc:"));
    }

    #[test]
    fn status_reports_encrypted_counts() {
        let conn = mem_conn();
        entries::create(&conn, input("一")).unwrap();
        entries::create(&conn, input("二")).unwrap();
        assert_eq!(entry_counts(&conn).unwrap(), (0, 2));
        sweep(&conn, true).unwrap();
        let st = status(&conn, true).unwrap();
        assert!(st.enabled);
        assert_eq!((st.encrypted, st.total), (2, 2));
    }

    /// 加密开启后的常规读写链路:落盘是密文,读回是明文,检索/版本/回滚都可用。
    #[test]
    fn enabled_write_path_stays_readable() {
        let conn = mem_conn();
        field_crypt::with_enabled(true, || {
            let e = entries::create(&conn, input("项目统一使用 pnpm")).unwrap();
            assert_eq!(e.content, "项目统一使用 pnpm");
            assert!(field_crypt::is_encrypted(&raw_contents(&conn)[0]));

            // SQL LIKE 对密文无效,检索改走内存过滤后仍能命中
            let hit =
                entries::list(&conn, Some("session"), Some("s1"), None, Some("pnpm")).unwrap();
            assert_eq!(hit.len(), 1);
            let miss =
                entries::list(&conn, Some("session"), Some("s1"), None, Some("golang")).unwrap();
            assert!(miss.is_empty());

            let up = entries::update(
                &conn,
                EntryPatch {
                    id: e.id,
                    title: None,
                    content: Some("项目统一使用 pnpm 10".into()),
                    kind: None,
                    pinned: None,
                    status: None,
                },
                "edit",
            )
            .unwrap();
            assert_eq!(up.content, "项目统一使用 pnpm 10");
            let versions = entries::list_versions(&conn, e.id).unwrap();
            assert_eq!(versions[0].content, "项目统一使用 pnpm");
            let rolled = entries::rollback_version(&conn, versions[0].id).unwrap();
            assert_eq!(rolled.content, "项目统一使用 pnpm");
            assert!(field_crypt::is_encrypted(&raw_contents(&conn)[0]));
        });
    }
}
