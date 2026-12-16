//! V56:会话级计划模式(D-05)。
//!
//! `plan_mode` 打开时,写/执行类工具在闸门处被拒绝,只读工具照常可用;
//! 关闭后回到原有审批策略。列默认 0,旧会话行为不变。

/// 加列;幂等,可安全重复执行。
pub(crate) fn migrate_v56(tx: &rusqlite::Connection) -> rusqlite::Result<()> {
    let has: i64 = tx.query_row(
        "SELECT COUNT(*) FROM pragma_table_info('sessions') WHERE name='plan_mode'",
        [],
        |r| r.get(0),
    )?;
    if has == 0 {
        tx.execute_batch("ALTER TABLE sessions ADD COLUMN plan_mode INTEGER NOT NULL DEFAULT 0;")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    /// 迁移幂等:重复执行不会报错,列存在且默认关闭。
    #[test]
    fn adds_plan_mode_column_once() {
        let conn = rusqlite::Connection::open_in_memory().unwrap();
        conn.execute_batch("CREATE TABLE sessions(id TEXT PRIMARY KEY);")
            .unwrap();
        super::migrate_v56(&conn).unwrap();
        super::migrate_v56(&conn).unwrap();
        let n: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM pragma_table_info('sessions') WHERE name='plan_mode'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(n, 1);
    }
}
