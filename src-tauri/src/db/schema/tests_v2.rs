use super::migrate_v1::MIGRATION_V1;
use super::*;
/// V4:旧库(仅 V1 结构)迁移后自动补齐 system_prompt / max_context_messages / attachments 三列。
#[test]
fn migrate_v4_adds_columns_to_old_db() {
    let conn = Connection::open_in_memory().unwrap();
    conn.execute_batch(MIGRATION_V1).unwrap();

    migrate(&conn).unwrap();

    let has_col = |table: &str, col: &str| {
        let mut stmt = conn
            .prepare(&format!("PRAGMA table_info({table})"))
            .unwrap();
        let cols: Vec<String> = stmt
            .query_map([], |r| r.get::<_, String>(1))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        cols.iter().any(|c| c == col)
    };
    assert!(has_col("sessions", "system_prompt"));
    assert!(has_col("sessions", "max_context_messages"));
    assert!(has_col("messages", "attachments"));
    // V5 列同步补齐
    assert!(has_col("sessions", "web_search_enabled"));
    assert!(has_col("messages", "sources"));
    // V6 列同步补齐
    assert!(has_col("sessions", "memory_injection_strategy"));
    // V7 列同步补齐
    assert!(has_col("sessions", "agent_id"));
    // V9 列同步补齐
    assert!(has_col("messages", "parent_id"));
    assert!(has_col("messages", "branch_id"));
    assert!(has_col("sessions", "active_branch"));
    // V14 列同步补齐
    assert!(has_col("messages", "reasoning"));
    assert!(has_col("usage_record", "reasoning_tokens"));

    // 幂等:二次执行不报错(列已存在时跳过 ALTER)
    migrate(&conn).unwrap();

    // 新列可读写
    conn.execute(
        "INSERT INTO sessions(id, title, created, updated, system_prompt, max_context_messages)
         VALUES('s1','t','2026-01-01T00:00:00Z','2026-01-01T00:00:00Z','你是助手',20)",
        [],
    )
    .unwrap();
    let (sp, mc): (Option<String>, i64) = conn
        .query_row(
            "SELECT system_prompt, max_context_messages FROM sessions WHERE id='s1'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(sp.as_deref(), Some("你是助手"));
    assert_eq!(mc, 20);
}

/// V9:旧库(V1 结构 + 历史消息)迁移后,历史消息落在 main 分支并形成线性链。
#[test]
fn migrate_v9_backfills_linear_chain_in_main() {
    let conn = Connection::open_in_memory().unwrap();
    conn.execute_batch(MIGRATION_V1).unwrap();
    conn.execute(
        "INSERT INTO sessions(id, title, created, updated) VALUES('s1','t','2026-01-01T00:00:00Z','2026-01-01T00:00:00Z')",
        [],
    )
    .unwrap();
    for (role, content) in [("user", "问一"), ("assistant", "答一"), ("user", "问二")] {
        conn.execute(
            "INSERT INTO messages(session_id, role, content, created) VALUES('s1', ?1, ?2, '2026-01-01T00:00:01Z')",
            rusqlite::params![role, content],
        )
        .unwrap();
    }

    migrate(&conn).unwrap();

    // 全部在 main 分支,sessions.active_branch 默认 main
    let branch: String = conn
        .query_row(
            "SELECT active_branch FROM sessions WHERE id='s1'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(branch, "main");
    let n_main: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM messages WHERE session_id='s1' AND branch_id='main'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(n_main, 3);

    // 线性链:首条 parent 为 NULL,其余指向前一条
    let mut stmt = conn
        .prepare("SELECT id, parent_id FROM messages WHERE session_id='s1' ORDER BY id ASC")
        .unwrap();
    let chain: Vec<(i64, Option<i64>)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    assert_eq!(chain.len(), 3);
    assert_eq!(chain[0].1, None);
    assert_eq!(chain[1].1, Some(chain[0].0));
    assert_eq!(chain[2].1, Some(chain[1].0));

    // 幂等:二次迁移不破坏链
    migrate(&conn).unwrap();
    let chain2: Vec<(i64, Option<i64>)> = conn
        .prepare("SELECT id, parent_id FROM messages WHERE session_id='s1' ORDER BY id ASC")
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .collect::<rusqlite::Result<_>>()
        .unwrap();
    assert_eq!(chain, chain2);
}

/// V26:旧库(仅 V1 结构)迁移后自动补齐 preset_id / preset_version 两列(运行时预设钉住)。
#[test]
fn migrate_v26_adds_preset_columns_to_old_db() {
    let conn = Connection::open_in_memory().unwrap();
    conn.execute_batch(MIGRATION_V1).unwrap();

    migrate(&conn).unwrap();

    let has_col = |table: &str, col: &str| {
        let mut stmt = conn
            .prepare(&format!("PRAGMA table_info({table})"))
            .unwrap();
        let cols: Vec<String> = stmt
            .query_map([], |r| r.get::<_, String>(1))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        cols.iter().any(|c| c == col)
    };
    assert!(has_col("sessions", "preset_id"));
    assert!(has_col("sessions", "preset_version"));

    // 幂等:二次执行不报错
    migrate(&conn).unwrap();

    // 新列可读写
    conn.execute(
        "INSERT INTO sessions(id, title, created, updated, preset_id, preset_version)
         VALUES('s1','t','2026-01-01T00:00:00Z','2026-01-01T00:00:00Z','deep',1)",
        [],
    )
    .unwrap();
    let (pid, pv): (Option<String>, Option<i64>) = conn
        .query_row(
            "SELECT preset_id, preset_version FROM sessions WHERE id='s1'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(pid.as_deref(), Some("deep"));
    assert_eq!(pv, Some(1));
}

/// V27:doc_chunks_fts 随迁移创建(trigram),存量 doc_chunks 回填入索引,且幂等。
#[test]
fn migrate_v27_creates_doc_chunks_fts() {
    let conn = Connection::open_in_memory().unwrap();
    // 旧库:V1 + V22 风格的 doc_chunks,且已有存量块
    conn.execute_batch(MIGRATION_V1).unwrap();
    conn.execute_batch(
        "CREATE TABLE doc_chunks (
           id INTEGER PRIMARY KEY AUTOINCREMENT,
           session_id TEXT NOT NULL,
           doc_id TEXT NOT NULL,
           doc_name TEXT NOT NULL,
           kind TEXT NOT NULL DEFAULT 'txt',
           page INTEGER,
           section TEXT NOT NULL DEFAULT '',
           ord INTEGER NOT NULL,
           content TEXT NOT NULL,
           created TEXT NOT NULL
         );",
    )
    .unwrap();
    conn.execute(
        "INSERT INTO doc_chunks(session_id, doc_id, doc_name, ord, content, section, created)
         VALUES('s1','d1','白皮书.pdf',0,'定价策略分为按量计费与包年包月两种','第三章 定价','2026-01-01T00:00:00Z')",
        [],
    )
    .unwrap();

    migrate(&conn).unwrap();

    // 表存在且为 trigram 分词
    let sql: String = conn
        .query_row(
            "SELECT sql FROM sqlite_master WHERE type='table' AND name='doc_chunks_fts'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert!(
        sql.contains("trigram"),
        "doc_chunks_fts should use trigram: {sql}"
    );

    // 存量块已回填(rowid = doc_chunks.id),章节标题也入索引
    let n: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM doc_chunks_fts WHERE doc_chunks_fts MATCH '\"定价策略\"'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(n, 1, "existing chunk should be backfilled into fts");
    let n: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM doc_chunks_fts WHERE doc_chunks_fts MATCH '\"第三章\"'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(n, 1, "section title should be indexed");

    // 幂等:二次迁移不重复回填
    migrate(&conn).unwrap();
    let n: i64 = conn
        .query_row("SELECT COUNT(*) FROM doc_chunks_fts", [], |r| r.get(0))
        .unwrap();
    assert_eq!(n, 1);
}
