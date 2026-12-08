use std::path::{Path, PathBuf};

use crate::attachment::{AttachmentKind, AttachmentMeta};
use crate::attachment_assets::{get_asset_on, migrate_legacy_from, store_bytes_on};
use crate::commands::attachment::center::{delete_with_file_on, list_all_on, reference_asset_on};

struct Fixture {
    conn: rusqlite::Connection,
    root: PathBuf,
}

fn fixture(case: &str) -> Fixture {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("target/test-tmp")
        .join(format!("{case}-{}", uuid::Uuid::new_v4()))
        .join("attachments");
    std::fs::create_dir_all(&root).unwrap();
    let conn = rusqlite::Connection::open_in_memory().unwrap();
    crate::db::schema::migrate(&conn).unwrap();
    for sid in ["s1", "s2"] {
        conn.execute(
            "INSERT INTO sessions(id,title,created,updated) VALUES(?1,?1,'2026-01-01T00:00:00Z','2026-01-01T00:00:00Z')",
            [sid],
        )
        .unwrap();
        crate::db::branches::ensure_main_on(&conn, sid).unwrap();
    }
    Fixture { conn, root }
}

fn meta(name: &str, path: &Path, kind: &str) -> AttachmentMeta {
    AttachmentMeta {
        name: name.into(),
        path: path.to_string_lossy().into_owned(),
        kind: kind.into(),
        size: std::fs::metadata(path).map(|m| m.len()).unwrap_or(4),
        extracted_text: None,
        doc_id: None,
        chunk_count: None,
        summary: None,
        extract_note: None,
        asset_id: None,
        reference_id: None,
    }
}

fn append(conn: &rusqlite::Connection, session: &str, metas: &[AttachmentMeta]) -> i64 {
    crate::db::messages::append_on(
        conn,
        session,
        "user",
        "附件",
        None,
        0,
        Some(&serde_json::to_string(metas).unwrap()),
        None,
        None,
        "main",
    )
    .unwrap()
}

fn count(conn: &rusqlite::Connection, table: &str) -> i64 {
    conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
        .unwrap()
}

fn message_metas(conn: &rusqlite::Connection, id: i64) -> Vec<AttachmentMeta> {
    let raw: String = conn
        .query_row("SELECT attachments FROM messages WHERE id=?1", [id], |r| {
            r.get(0)
        })
        .unwrap();
    serde_json::from_str(&raw).unwrap()
}

fn file_count(dir: &Path) -> usize {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    entries
        .flatten()
        .map(|e| {
            let p = e.path();
            if p.is_dir() { file_count(&p) } else { 1 }
        })
        .sum()
}

#[test]
fn v45_preserves_attachment_asset_and_reference_contract() {
    let f = fixture("schema");
    // 该契约从 V45 起生效;后续迁移(如 V47 决策表)只增不改,不应回退版本。
    let version: i64 = f
        .conn
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap();
    assert!(version >= 45, "迁移后版本不应低于 V45,实际 {version}");
    for table in ["attachment_assets", "attachment_references"] {
        let n: i64 = f
            .conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name=?1",
                [table],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(n, 1, "v44 应创建 {table}");
    }
    let sql: String = f
        .conn
        .query_row(
            "SELECT sql FROM sqlite_master WHERE type='table' AND name='attachment_references'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert!(sql.contains("UNIQUE(message_id, asset_id)"), "{sql}");
}

#[test]
fn migration_merges_content_aliases_preserves_offline_and_is_idempotent() {
    let f = fixture("migration");
    let a = f.root.join("s1/a.png");
    let alias = f.root.join("s2/alias.png");
    let different = f.root.join("s2/a.png");
    std::fs::create_dir_all(a.parent().unwrap()).unwrap();
    std::fs::create_dir_all(alias.parent().unwrap()).unwrap();
    std::fs::write(&a, b"same-image").unwrap();
    std::fs::write(&alias, b"same-image").unwrap();
    std::fs::write(&different, b"different-image").unwrap();
    let missing = f.root.join("s2/missing.png");
    let m1 = append(&f.conn, "s1", &[meta("a.png", &a, "image")]);
    let m2 = append(
        &f.conn,
        "s2",
        &[
            meta("alias.png", &alias, "image"),
            meta("a.png", &different, "image"),
            meta("offline.png", &missing, "image"),
        ],
    );

    migrate_legacy_from(&f.conn, &f.root).unwrap();
    assert_eq!(count(&f.conn, "attachment_assets"), 3);
    assert_eq!(count(&f.conn, "attachment_references"), 4);
    let first = message_metas(&f.conn, m1);
    let second = message_metas(&f.conn, m2);
    assert_eq!(first[0].asset_id, second[0].asset_id);
    assert_ne!(first[0].asset_id, second[1].asset_id);
    assert!(
        second[2]
            .asset_id
            .as_deref()
            .unwrap()
            .starts_with("missing:")
    );
    assert!(first[0].reference_id.is_some());
    assert_eq!(second[0].name, "alias.png", "引用必须保留展示名别名");
    assert_eq!(list_all_on(&f.conn).unwrap().len(), 3);

    let repeated = migrate_legacy_from(&f.conn, &f.root).unwrap();
    assert_eq!(count(&f.conn, "attachment_assets"), 3);
    assert_eq!(count(&f.conn, "attachment_references"), 4);
    assert_eq!(repeated.assets, 3);
    assert_eq!(repeated.references, 4);
    assert_eq!(repeated.offline, 1);
    assert_eq!(
        message_metas(&f.conn, m1)[0].reference_id,
        first[0].reference_id
    );
}

#[test]
fn repeated_messages_create_references_not_assets_or_file_copies() {
    let f = fixture("repeat");
    let asset = store_bytes_on(&f.conn, &f.root, "a.png", AttachmentKind::Image, b"png").unwrap();
    let mut m = meta("a.png", Path::new(&asset.stored_path), "image");
    m.asset_id = Some(asset.id.clone());
    let first = append(&f.conn, "s1", std::slice::from_ref(&m));
    let second = append(&f.conn, "s1", &[m]);

    let entries = list_all_on(&f.conn).unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].reference_count, 2);
    assert_eq!(entries[0].references.len(), 2);
    assert_eq!(count(&f.conn, "attachment_assets"), 1);
    assert_eq!(file_count(&f.root), 1);
    assert_ne!(
        message_metas(&f.conn, first)[0].reference_id,
        message_metas(&f.conn, second)[0].reference_id
    );
}

#[test]
fn same_message_duplicate_asset_is_normalized() {
    let f = fixture("same-message");
    let asset = store_bytes_on(&f.conn, &f.root, "a.png", AttachmentKind::Image, b"png").unwrap();
    let mut m = meta("a.png", Path::new(&asset.stored_path), "image");
    m.asset_id = Some(asset.id);
    let id = append(&f.conn, "s1", &[m.clone(), m]);
    assert_eq!(message_metas(&f.conn, id).len(), 1);
    assert_eq!(count(&f.conn, "attachment_references"), 1);
}

#[test]
fn cross_session_reference_reuses_bytes_and_parsed_chunks() {
    let f = fixture("cross-session");
    let asset = store_bytes_on(&f.conn, &f.root, "a.txt", AttachmentKind::Text, b"shared").unwrap();
    let parsed = crate::doc::service::ingest(&f.conn, "s1", "a.txt", "text", "共享正文内容");
    let mut m = meta("a.txt", Path::new(&asset.stored_path), "text");
    m.asset_id = Some(asset.id.clone());
    m.doc_id = parsed.doc_id.clone();
    m.chunk_count = parsed.chunks;
    m.extracted_text = Some("共享正文内容".into());
    let source = append(&f.conn, "s1", &[m]);

    let imported = reference_asset_on(&f.conn, "s2", source, &asset.id).unwrap();
    assert_eq!(imported.path, asset.stored_path);
    assert_eq!(imported.asset_id.as_deref(), Some(asset.id.as_str()));
    assert!(imported.reference_id.is_none(), "草稿不能提前绑定消息引用");
    assert_eq!(file_count(&f.root), 1, "引用不得复制附件字节");
    assert_eq!(crate::doc::list_docs(&f.conn, "s2").unwrap().len(), 1);
}

#[test]
fn reference_does_not_reextract_unparsed_source() {
    let f = fixture("no-reextract");
    let asset = store_bytes_on(&f.conn, &f.root, "a.txt", AttachmentKind::Text, b"shared").unwrap();
    let mut m = meta("a.txt", Path::new(&asset.stored_path), "text");
    m.asset_id = Some(asset.id.clone());
    m.extract_note = Some("源附件未解析".into());
    let source = append(&f.conn, "s1", &[m]);
    let imported = reference_asset_on(&f.conn, "s2", source, &asset.id).unwrap();
    assert_eq!(imported.extract_note.as_deref(), Some("源附件未解析"));
    assert!(imported.extracted_text.is_none());
}

#[test]
fn external_modification_is_rejected_without_polluting_old_references() {
    let f = fixture("modified");
    let asset = store_bytes_on(&f.conn, &f.root, "a.png", AttachmentKind::Image, b"old").unwrap();
    let mut m = meta("a.png", Path::new(&asset.stored_path), "image");
    m.asset_id = Some(asset.id.clone());
    let source = append(&f.conn, "s1", &[m]);
    std::fs::write(&asset.stored_path, b"changed").unwrap();

    let err = reference_asset_on(&f.conn, "s2", source, &asset.id).unwrap_err();
    assert!(err.contains("外部修改"), "{err}");
    assert_eq!(count(&f.conn, "attachment_references"), 1);
    assert_eq!(
        get_asset_on(&f.conn, &asset.id).unwrap().sha256.as_deref(),
        Some(asset.id.as_str())
    );
}

#[test]
fn message_append_rejects_externally_modified_asset() {
    let f = fixture("modified-on-append");
    let asset = store_bytes_on(&f.conn, &f.root, "a.png", AttachmentKind::Image, b"old").unwrap();
    let mut m = meta("a.png", Path::new(&asset.stored_path), "image");
    m.asset_id = Some(asset.id);
    std::fs::write(&asset.stored_path, b"changed").unwrap();

    let err = crate::db::messages::append_on(
        &f.conn,
        "s1",
        "user",
        "附件",
        None,
        0,
        Some(&serde_json::to_string(&[m]).unwrap()),
        None,
        None,
        "main",
    )
    .unwrap_err();
    assert!(err.contains("外部修改"), "{err}");
    assert_eq!(count(&f.conn, "messages"), 0);
    assert_eq!(count(&f.conn, "attachment_references"), 0);
}

#[test]
fn deleting_one_reference_keeps_asset_and_last_reference_deletes_file() {
    let f = fixture("delete");
    let asset = store_bytes_on(&f.conn, &f.root, "a.png", AttachmentKind::Image, b"png").unwrap();
    let mut m = meta("a.png", Path::new(&asset.stored_path), "image");
    m.asset_id = Some(asset.id.clone());
    let first = append(&f.conn, "s1", std::slice::from_ref(&m));
    let second = append(&f.conn, "s2", &[m]);

    assert_eq!(
        delete_with_file_on(&f.conn, first, &asset.stored_path).unwrap(),
        1
    );
    assert!(Path::new(&asset.stored_path).exists());
    assert_eq!(list_all_on(&f.conn).unwrap()[0].reference_count, 1);
    assert_eq!(
        delete_with_file_on(&f.conn, second, &asset.stored_path).unwrap(),
        0
    );
    assert!(!Path::new(&asset.stored_path).exists());
    assert_eq!(count(&f.conn, "attachment_assets"), 0);
}

#[test]
fn quota_counts_one_asset_once_across_messages() {
    let f = fixture("quota");
    let asset = store_bytes_on(&f.conn, &f.root, "a.png", AttachmentKind::Image, b"12345").unwrap();
    let mut m = meta("a.png", Path::new(&asset.stored_path), "image");
    m.asset_id = Some(asset.id);
    append(&f.conn, "s1", std::slice::from_ref(&m));
    append(&f.conn, "s1", &[m]);
    let usage = crate::commands::attachment_quota::session_usage_on(&f.conn, "s1").unwrap();
    assert_eq!(usage.files, 1);
    assert_eq!(usage.bytes, 5);
}
