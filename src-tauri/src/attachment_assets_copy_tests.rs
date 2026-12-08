use std::path::{Path, PathBuf};

use crate::attachment::{AttachmentKind, AttachmentMeta};
use crate::attachment_assets::{AssetRecord, get_asset_on, store_bytes_on};
use crate::commands::attachment::center::{
    copy_asset_for_reference_on, delete_with_file_on, list_all_on, reference_asset_on,
};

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

fn append(conn: &rusqlite::Connection, session: &str, meta: &AttachmentMeta) -> i64 {
    crate::db::messages::append_on(
        conn,
        session,
        "user",
        "附件",
        None,
        0,
        Some(&serde_json::to_string(&[meta]).unwrap()),
        None,
        None,
        "main",
    )
    .unwrap()
}

fn source(f: &Fixture, bytes: &[u8]) -> (AssetRecord, i64) {
    let asset = store_bytes_on(&f.conn, &f.root, "a.txt", AttachmentKind::Text, bytes).unwrap();
    let parsed = crate::doc::service::ingest(&f.conn, "s1", "a.txt", "text", "共享正文内容");
    let meta = AttachmentMeta {
        name: "a.txt".into(),
        path: asset.stored_path.clone(),
        kind: "text".into(),
        size: asset.size,
        extracted_text: Some("共享正文内容".into()),
        doc_id: parsed.doc_id,
        chunk_count: parsed.chunks,
        summary: None,
        extract_note: None,
        asset_id: Some(asset.id.clone()),
        reference_id: None,
    };
    let message_id = append(&f.conn, "s1", &meta);
    (asset, message_id)
}

fn count(conn: &rusqlite::Connection, table: &str) -> i64 {
    conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))
        .unwrap()
}

#[test]
fn v45_allows_independent_assets_with_the_same_content_hash() {
    let conn = rusqlite::Connection::open_in_memory().unwrap();
    crate::db::schema::migrate(&conn).unwrap();
    let insert = "INSERT INTO attachment_assets(
        id,sha256,stored_path,display_name,kind,size,created,available
    ) VALUES(?1,'same-hash',?2,'a.txt','text',6,'2026-12-01T00:00:00Z',1)";
    conn.execute(insert, ["shared-hash", "D:\\att\\shared.txt"])
        .unwrap();
    conn.execute(insert, ["copy:copy-id", "D:\\att\\copy.txt"])
        .unwrap();
    assert_eq!(count(&conn, "attachment_assets"), 2);
    // 该契约从 V45 起生效;后续迁移(如 V47 决策表)只增不改,不应回退版本。
    let version: i64 = conn
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap();
    assert!(version >= 45, "迁移后版本不应低于 V45,实际 {version}");
}

#[test]
fn independent_copy_has_distinct_identity_file_chunks_and_quota() {
    let f = fixture("copy-contract");
    let (shared, source_message) = source(&f, b"shared");
    let copied =
        copy_asset_for_reference_on(&f.conn, &f.root, "s2", source_message, &shared.id).unwrap();
    let copy_id = copied.asset_id.clone().unwrap();
    let copy = get_asset_on(&f.conn, &copy_id).unwrap();

    assert!(copy_id.starts_with("copy:"));
    assert_ne!(copy.id, shared.id);
    assert_eq!(copy.sha256, shared.sha256);
    assert_ne!(copy.stored_path, shared.stored_path);
    assert!(
        Path::new(&copy.stored_path)
            .to_string_lossy()
            .contains("copies")
    );
    assert_eq!(std::fs::read(&shared.stored_path).unwrap(), b"shared");
    assert_eq!(std::fs::read(&copy.stored_path).unwrap(), b"shared");
    assert_eq!(copied.path, copy.stored_path);
    assert!(copied.reference_id.is_none());
    assert_eq!(crate::doc::list_docs(&f.conn, "s2").unwrap().len(), 1);

    append(&f.conn, "s2", &copied);
    let shared_draft = reference_asset_on(&f.conn, "s2", source_message, &shared.id).unwrap();
    append(&f.conn, "s2", &shared_draft);
    assert_eq!(count(&f.conn, "attachment_assets"), 2);
    assert_eq!(count(&f.conn, "attachment_references"), 3);
    assert_eq!(list_all_on(&f.conn).unwrap().len(), 2);
    let usage = crate::commands::attachment_quota::session_usage_on(&f.conn, "s2").unwrap();
    assert_eq!(usage.files, 2, "同内容的独立副本必须占独立文件名额");
    assert_eq!(usage.bytes, 12, "同内容的独立副本必须独立计字节");
}

#[test]
fn deleting_either_asset_never_deletes_another_copy() {
    let f = fixture("copy-delete");
    let (shared, source_message) = source(&f, b"shared");
    let first =
        copy_asset_for_reference_on(&f.conn, &f.root, "s2", source_message, &shared.id).unwrap();
    let second =
        copy_asset_for_reference_on(&f.conn, &f.root, "s2", source_message, &shared.id).unwrap();
    let first_message = append(&f.conn, "s2", &first);
    let second_message = append(&f.conn, "s2", &second);

    delete_with_file_on(&f.conn, first_message, &first.path).unwrap();
    assert!(!Path::new(&first.path).exists());
    assert!(Path::new(&shared.stored_path).exists());
    assert!(Path::new(&second.path).exists());
    assert_eq!(count(&f.conn, "attachment_assets"), 2);

    delete_with_file_on(&f.conn, source_message, &shared.stored_path).unwrap();
    assert!(!Path::new(&shared.stored_path).exists());
    assert!(Path::new(&second.path).exists());
    assert_eq!(count(&f.conn, "attachment_assets"), 1);

    delete_with_file_on(&f.conn, second_message, &second.path).unwrap();
    assert!(!Path::new(&second.path).exists());
    assert_eq!(count(&f.conn, "attachment_assets"), 0);
}

#[test]
fn external_modification_is_rejected_per_asset_not_per_content_hash() {
    let f = fixture("copy-integrity");
    let (shared, source_message) = source(&f, b"shared");
    let copied =
        copy_asset_for_reference_on(&f.conn, &f.root, "s2", source_message, &shared.id).unwrap();
    let copy_message = append(&f.conn, "s2", &copied);
    let copy_id = copied.asset_id.clone().unwrap();

    std::fs::write(&shared.stored_path, b"ORIG!!").unwrap();
    let err = reference_asset_on(&f.conn, "s1", source_message, &shared.id).unwrap_err();
    assert!(err.contains("外部修改"), "{err}");
    reference_asset_on(&f.conn, "s2", copy_message, &copy_id).unwrap();

    std::fs::write(&shared.stored_path, b"shared").unwrap();
    std::fs::write(&copied.path, b"COPY!!").unwrap();
    let err = reference_asset_on(&f.conn, "s2", copy_message, &copy_id).unwrap_err();
    assert!(err.contains("外部修改"), "{err}");
    reference_asset_on(&f.conn, "s1", source_message, &shared.id).unwrap();
}
