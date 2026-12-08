//! `entries` 单元测试(拆出以守住单文件行数上限)。

use rusqlite::Connection;

use super::entries::*;

fn mem_conn() -> Connection {
    let conn = Connection::open_in_memory().unwrap();
    conn.execute_batch(
        "CREATE TABLE projects(id TEXT PRIMARY KEY, name TEXT);
         CREATE TABLE sessions(id TEXT PRIMARY KEY, project_id TEXT);
         CREATE TABLE memory_entries (
           id INTEGER PRIMARY KEY AUTOINCREMENT, scope TEXT NOT NULL,
           owner_id TEXT NOT NULL DEFAULT '', kind TEXT NOT NULL DEFAULT 'fact',
           title TEXT NOT NULL DEFAULT '', content TEXT NOT NULL,
           source TEXT NOT NULL DEFAULT 'manual', status TEXT NOT NULL DEFAULT 'active',
           pinned INTEGER NOT NULL DEFAULT 0, confidence REAL NOT NULL DEFAULT 1.0,
           dedupe_key TEXT NOT NULL DEFAULT '', source_session TEXT, source_msg_id INTEGER,
           created TEXT NOT NULL, updated TEXT NOT NULL);
         CREATE TABLE memory_relations (
           id INTEGER PRIMARY KEY AUTOINCREMENT, scope TEXT NOT NULL,
           owner_id TEXT NOT NULL DEFAULT '', from_title TEXT NOT NULL,
           to_title TEXT NOT NULL, relation_type TEXT NOT NULL DEFAULT 'related_to',
           source TEXT NOT NULL DEFAULT 'manual', created TEXT NOT NULL);
         CREATE UNIQUE INDEX idx_mr ON memory_relations(scope, owner_id, from_title, to_title, relation_type);
         CREATE TABLE memory_entry_versions (
           id INTEGER PRIMARY KEY AUTOINCREMENT, entry_id INTEGER NOT NULL,
           title TEXT NOT NULL DEFAULT '', content TEXT NOT NULL,
           note TEXT NOT NULL DEFAULT '', created TEXT NOT NULL);
         CREATE TABLE memory_audit (
           id INTEGER PRIMARY KEY AUTOINCREMENT, action TEXT NOT NULL,
           scope TEXT NOT NULL DEFAULT '', owner_id TEXT NOT NULL DEFAULT '',
           entry_id INTEGER, detail TEXT NOT NULL DEFAULT '', created TEXT NOT NULL);
         INSERT INTO projects(id,name) VALUES('p1','项目一');
         INSERT INTO sessions(id,project_id) VALUES('s1','p1');",
    )
    .unwrap();
    conn
}

fn input(scope: &str, owner: &str, content: &str) -> EntryInput {
    EntryInput {
        scope: scope.into(),
        owner_id: owner.into(),
        kind: "fact".into(),
        title: "技术栈".into(),
        content: content.into(),
        source: "manual".into(),
        status: None,
        pinned: false,
        confidence: 1.0,
        source_session: None,
        source_msg_id: None,
    }
}

#[test]
fn dedupe_key_is_stable_and_normalized() {
    assert_eq!(
        dedupe_key("fact", "技术栈", "统一用  pnpm"),
        dedupe_key("fact", "技术栈", "统一用 pnpm")
    );
    assert_ne!(
        dedupe_key("fact", "技术栈", "pnpm"),
        dedupe_key("preference", "技术栈", "pnpm")
    );
}

#[test]
fn scope_validation_and_owner_checks() {
    let conn = mem_conn();
    assert!(ensure_owner(&conn, "global", "").is_ok());
    assert!(ensure_owner(&conn, "global", "x").is_err());
    assert!(ensure_owner(&conn, "project", "p1").is_ok());
    assert!(ensure_owner(&conn, "project", "missing").is_err());
    assert!(ensure_owner(&conn, "session", "s1").is_ok());
    assert!(ensure_owner(&conn, "session", "missing").is_err());
    assert!(ensure_owner(&conn, "team", "").is_err());
}

#[test]
fn session_entries_default_active_project_candidate() {
    let conn = mem_conn();
    let s = create(&conn, input("session", "s1", "会话内直接生效")).unwrap();
    assert_eq!(s.status, "active");
    let p = create(&conn, input("project", "p1", "跨会话需确认")).unwrap();
    assert_eq!(p.status, "candidate");
}

#[test]
fn secret_is_rejected_for_non_manual_sources() {
    let conn = mem_conn();
    let mut i = input("session", "s1", "api_key=abc123");
    i.source = "summarize".into();
    assert!(create(&conn, i).is_err(), "自动轨道必须拒绝密钥");
    let mut ok = input("session", "s1", "api_key=abc123");
    ok.source = "manual".into();
    assert!(create(&conn, ok).is_ok(), "手动写入允许用户自担风险");
}

#[test]
fn update_snapshots_and_rolls_back() {
    let conn = mem_conn();
    let e = create(&conn, input("session", "s1", "初版")).unwrap();
    let e = update(
        &conn,
        EntryPatch {
            id: e.id,
            title: None,
            content: Some("第二版".into()),
            kind: None,
            pinned: Some(true),
            status: None,
        },
        "edit",
    )
    .unwrap();
    assert_eq!(e.content, "第二版");
    let versions = list_versions(&conn, e.id).unwrap();
    assert_eq!(versions.len(), 1);
    assert_eq!(versions[0].content, "初版");
    let back = rollback_version(&conn, versions[0].id).unwrap();
    assert_eq!(back.content, "初版");
    assert_eq!(list_versions(&conn, e.id).unwrap().len(), 2);
}

#[test]
fn upsert_is_idempotent_by_dedupe_key() {
    let conn = mem_conn();
    let (e1, created1) = upsert(&conn, input("session", "s1", "统一用 pnpm")).unwrap();
    let (e2, created2) = upsert(&conn, input("session", "s1", "统一用  pnpm")).unwrap();
    assert!(created1 && !created2);
    assert_eq!(e1.id, e2.id);
    assert_eq!(
        list(&conn, Some("session"), Some("s1"), None, None)
            .unwrap()
            .len(),
        1
    );
}

#[test]
fn promote_keeps_source_session() {
    let conn = mem_conn();
    let e = create(&conn, input("session", "s1", "项目结论")).unwrap();
    let p = promote(&conn, e.id, "project", "p1").unwrap();
    assert_eq!(p.scope, "project");
    assert_eq!(p.status, "active");
    assert_eq!(p.source_session.as_deref(), Some("s1"));
}

#[test]
fn clear_scope_removes_versions_and_audits() {
    let conn = mem_conn();
    let e = create(&conn, input("session", "s1", "a")).unwrap();
    update(
        &conn,
        EntryPatch {
            id: e.id,
            title: None,
            content: Some("b".into()),
            kind: None,
            pinned: None,
            status: None,
        },
        "edit",
    )
    .unwrap();
    assert_eq!(clear_scope(&conn, "session", "s1").unwrap(), 1);
    assert!(
        list(&conn, Some("session"), Some("s1"), None, None)
            .unwrap()
            .is_empty()
    );
    let left: i64 = conn
        .query_row("SELECT COUNT(*) FROM memory_entry_versions", [], |r| {
            r.get(0)
        })
        .unwrap();
    assert_eq!(left, 0);
    assert!(
        list_audit(&conn, 10)
            .unwrap()
            .iter()
            .any(|a| a.action == "clear")
    );
}

#[test]
fn stats_counts_three_scopes_and_candidates() {
    let conn = mem_conn();
    create(&conn, input("session", "s1", "a")).unwrap();
    create(&conn, input("project", "p1", "b")).unwrap();
    create(&conn, input("global", "", "c")).unwrap();
    let (total, cand) = stats(&conn, "s1").unwrap();
    assert_eq!(total, 3);
    assert_eq!(cand, 2);
}

#[test]
fn expire_candidates_only_touches_stale_candidates() {
    let conn = mem_conn();
    let old = create(&conn, input("project", "p1", "旧候选")).unwrap();
    let fresh = create(&conn, input("project", "p1", "新候选")).unwrap();
    // 把其中一条改成 40 天前创建;另一条保持当前时间。
    let stale = (chrono::Local::now() - chrono::Duration::days(40)).to_rfc3339();
    conn.execute(
        "UPDATE memory_entries SET created=?1 WHERE id=?2",
        rusqlite::params![stale, old.id],
    )
    .unwrap();
    assert_eq!(expire_candidates(&conn, CANDIDATE_TTL_DAYS).unwrap(), 1);
    assert_eq!(get(&conn, old.id).unwrap().unwrap().status, "rejected");
    assert_eq!(get(&conn, fresh.id).unwrap().unwrap().status, "candidate");
    assert!(
        list_audit(&conn, 20)
            .unwrap()
            .iter()
            .any(|a| a.action == "expire_candidate")
    );
}
