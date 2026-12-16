//! V55:本地自动化(W3)——计划、运行历史与失败重试队列。
//!
//! `automation_jobs` 存计划本身(定时/文件触发、节点步骤、重试策略),
//! `automation_runs` 存每次执行的输入/输出/耗时/失败原因与重试时间。
//! 全部为本地 SQLite,不新增外部服务。

use rusqlite::Connection;

/// V55 迁移:幂等建表 + 索引。
pub(super) fn migrate_v55(tx: &Connection) -> rusqlite::Result<()> {
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS automation_jobs (
            id TEXT PRIMARY KEY,
            name TEXT NOT NULL,
            kind TEXT NOT NULL DEFAULT 'schedule',
            enabled INTEGER NOT NULL DEFAULT 1,
            paused INTEGER NOT NULL DEFAULT 0,
            schedule TEXT NOT NULL DEFAULT '',
            timezone TEXT NOT NULL DEFAULT 'local',
            watch_dir TEXT NOT NULL DEFAULT '',
            include_glob TEXT NOT NULL DEFAULT '**/*',
            ignore_glob TEXT NOT NULL DEFAULT '',
            debounce_ms INTEGER NOT NULL DEFAULT 1500,
            steps TEXT NOT NULL DEFAULT '{\"steps\":[]}',
            retry_max INTEGER NOT NULL DEFAULT 2,
            retry_base_ms INTEGER NOT NULL DEFAULT 30000,
            last_run_at TEXT,
            next_run_at TEXT,
            created TEXT NOT NULL,
            updated TEXT NOT NULL
         );
         CREATE TABLE IF NOT EXISTS automation_runs (
            id TEXT PRIMARY KEY,
            job_id TEXT NOT NULL,
            trigger TEXT NOT NULL,
            status TEXT NOT NULL,
            started_at TEXT NOT NULL,
            finished_at TEXT,
            duration_ms INTEGER NOT NULL DEFAULT 0,
            input TEXT NOT NULL DEFAULT '',
            output TEXT NOT NULL DEFAULT '',
            error TEXT NOT NULL DEFAULT '',
            attempts INTEGER NOT NULL DEFAULT 0,
            retry_at TEXT,
            notified INTEGER NOT NULL DEFAULT 0
         );
         CREATE INDEX IF NOT EXISTS idx_automation_runs_job
            ON automation_runs(job_id, started_at DESC);
         CREATE INDEX IF NOT EXISTS idx_automation_runs_retry
            ON automation_runs(status, retry_at);",
    )
}

#[cfg(test)]
mod tests {
    use super::migrate_v55;
    use rusqlite::Connection;

    #[test]
    fn creates_tables_and_is_idempotent() {
        let conn = Connection::open_in_memory().unwrap();
        migrate_v55(&conn).unwrap();
        migrate_v55(&conn).unwrap();
        for table in ["automation_jobs", "automation_runs"] {
            let n: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name=?1",
                    [table],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(n, 1, "{table} 缺失");
        }
    }
}
