use super::migrate_v1::MIGRATION_V1;
use super::*;

#[test]
fn migrate_creates_all_tables() {
    let conn = Connection::open_in_memory().unwrap();
    migrate(&conn).unwrap();

    for t in [
        "sessions",
        "messages",
        "memory_versions",
        "messages_fts",
        "notes",
        "notes_fts",
        "branches",
        "usage_record",
        "plans",
        "knowledge_nodes",
        "study_logs",
        "study_units",
        "quizzes",
        "quiz_attempts",
        "reviews",
        "todos",
    ] {
        let n: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name=?1",
                [t],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(n, 1, "table {t} should exist");
    }

    let v: i32 = conn
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .unwrap();
    assert_eq!(v, SCHEMA_VERSION);

    // V23:研究功能移除,新库不再创建 research_sessions
    let n: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='research_sessions'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(n, 0, "research_sessions should not exist after V23");

    // 幂等:二次执行不报错
    migrate(&conn).unwrap();
}

/// V33:冗余列归一 —— plans.preferences 可写,study_units.title(与 node_name 恒等)已删除。
#[test]
fn v33_normalizes_redundant_columns() {
    let conn = Connection::open_in_memory().unwrap();
    migrate(&conn).unwrap();

    let prefs: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM pragma_table_info('plans') WHERE name='preferences'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(prefs, 1, "plans.preferences 应存在");

    let title: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM pragma_table_info('study_units') WHERE name='title'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(title, 0, "study_units.title 冗余列应已删除");
}

/// PERF-2:版本已最新但核心表被删时,快路径必须回落全量迁移并自愈。
#[test]
fn fast_path_self_heals_missing_table() {
    let conn = Connection::open_in_memory().unwrap();
    migrate(&conn).unwrap();

    conn.execute_batch("DROP TABLE todos;").unwrap();
    // 此时 user_version 仍是最新,但表缺失 → is_schema_ready 应判 false
    assert!(!is_schema_ready(&conn).unwrap());

    migrate(&conn).unwrap();
    let n: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='todos'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(n, 1, "缺失的 core 表应被自愈重建");
}

/// PERF-2:版本落后时不得走快路径,必须完整迁移并推进版本号。
#[test]
fn fast_path_rejects_stale_version() {
    let conn = Connection::open_in_memory().unwrap();
    migrate(&conn).unwrap();

    conn.pragma_update(None, "user_version", 0).unwrap();
    assert!(!is_schema_ready(&conn).unwrap());

    migrate(&conn).unwrap();
    let v: i32 = conn
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .unwrap();
    assert_eq!(v, SCHEMA_VERSION);
}

/// PERF-3:会话列表 / 附件列表的支撑索引应随迁移创建。
#[test]
fn migrate_creates_perf_indexes() {
    let conn = Connection::open_in_memory().unwrap();
    migrate(&conn).unwrap();

    for idx in ["idx_sessions_updated", "idx_messages_attachments"] {
        let n: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='index' AND name=?1",
                [idx],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(n, 1, "index {idx} should exist");
    }
}

#[test]
fn migrate_self_heals_version_drift() {
    // 模拟漂移:user_version 已是最新,但 V19 引入的 todos 表缺失
    let conn = Connection::open_in_memory().unwrap();
    conn.execute_batch(MIGRATION_V1).unwrap();
    conn.pragma_update(None, "user_version", SCHEMA_VERSION)
        .unwrap();

    migrate(&conn).unwrap();

    let n: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='todos'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(n, 1, "drifted db should self-heal todos");
}

/// V23:旧库遗留的 research_sessions 在迁移后被删除。
#[test]
fn migrate_v23_drops_research_sessions() {
    let conn = Connection::open_in_memory().unwrap();
    conn.execute_batch("CREATE TABLE research_sessions(id TEXT PRIMARY KEY);")
        .unwrap();

    migrate(&conn).unwrap();

    let n: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='research_sessions'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(n, 0, "legacy research_sessions should be dropped by V23");
}

/// FTS5 trigram:≥3 字符子串可命中(含中文);<3 字符由命令层回退 LIKE。
#[test]
fn fts5_matches_chinese_content() {
    let conn = Connection::open_in_memory().unwrap();
    migrate(&conn).unwrap();
    conn.execute(
        "INSERT INTO sessions(id, title, created, updated) VALUES('abcd1234','测试','2026-01-01T00:00:00Z','2026-01-01T00:00:00Z')",
        [],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO messages(session_id, role, content, created) VALUES('abcd1234','user','记忆宫殿法是一种高效的记忆术','2026-01-01T00:00:01Z')",
        [],
    )
    .unwrap();
    conn.execute_batch(
        "INSERT INTO messages_fts(rowid, content) SELECT id, content FROM messages WHERE id NOT IN (SELECT rowid FROM messages_fts);",
    )
    .unwrap();

    for kw in ["记忆宫", "宫殿法", "的记忆术"] {
        let phrase = format!("\"{kw}\"");
        let n: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM messages_fts WHERE messages_fts MATCH ?1",
                [&phrase],
                |r| r.get(0),
            )
            .unwrap();
        assert!(n >= 1, "FTS5 trigram should match substring: {kw}");
    }
}

/// 旧表(unicode61)自动重建为 trigram。
#[test]
fn fts5_rebuilds_old_tokenizer() {
    let conn = Connection::open_in_memory().unwrap();
    conn.execute_batch(MIGRATION_V1).unwrap();
    conn.execute_batch("CREATE VIRTUAL TABLE messages_fts USING fts5(content);")
        .unwrap();

    migrate(&conn).unwrap();

    let sql: String = conn
        .query_row(
            "SELECT sql FROM sqlite_master WHERE type='table' AND name='messages_fts'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert!(
        sql.contains("trigram"),
        "old fts table should be rebuilt with trigram: {sql}"
    );
}
