use super::*;
use crate::attachment::AttachmentMeta;

fn setup() -> rusqlite::Connection {
    let conn = rusqlite::Connection::open_in_memory().unwrap();
    crate::db::schema::migrate(&conn).unwrap();
    for sid in ["s1", "s2"] {
        conn.execute(
            "INSERT INTO sessions(id,title,created,updated) VALUES(?1,'t','2026-01-01T00:00:00Z','2026-01-01T00:00:00Z')",
            rusqlite::params![sid],
        )
        .unwrap();
    }
    conn
}

fn add_msg(conn: &rusqlite::Connection, session: &str, metas: &[AttachmentMeta]) -> i64 {
    crate::db::messages::append_on(
        conn,
        session,
        "user",
        "x",
        None,
        0,
        Some(&serde_json::to_string(metas).unwrap()),
        None,
        None,
        "main",
    )
    .unwrap()
}

fn meta(name: &str, path: &str, doc_id: Option<&str>) -> AttachmentMeta {
    AttachmentMeta {
        name: name.into(),
        path: path.into(),
        kind: "pdf".into(),
        size: 10,
        extracted_text: Some("摘录".into()),
        doc_id: doc_id.map(|s| s.into()),
        chunk_count: None,
        summary: None,
        extract_note: None,
        asset_id: None,
        reference_id: None,
    }
}

#[test]
fn m1_same_path_is_one_asset_with_traceable_references() {
    let conn = setup();
    let attachment = meta("shared.pdf", r"D:\att\s1\shared.pdf", None);
    add_msg(&conn, "s1", std::slice::from_ref(&attachment));
    add_msg(&conn, "s1", std::slice::from_ref(&attachment));
    crate::attachment_assets::migrate_legacy_from(&conn, std::path::Path::new(r"D:\att")).unwrap();

    let entries = list_all_on(&conn).unwrap();
    assert_eq!(entries.len(), 1, "同一内容在中心只显示一个资产");
    assert_eq!(entries[0].reference_count, 2);
    assert_eq!(entries[0].references.len(), 2);
}

#[test]
fn list_session_docs_reports_parse_info() {
    let conn = setup();
    let text = "## 一\n多智能体协作提升完成率。";
    let r = crate::doc::service::ingest(&conn, "s1", "a.pdf", "pdf", text);
    let doc_id = r.doc_id.clone().unwrap();
    let mut m = meta("a.pdf", r"D:\att\s1\a.pdf", Some(&doc_id));
    m.summary = r.summary.clone();
    add_msg(&conn, "s1", &[m]);

    let docs = list_session_docs_on(&conn, "s1").unwrap();
    assert_eq!(docs.len(), 1);
    assert_eq!(docs[0].doc_name, "a.pdf");
    assert_eq!(docs[0].chunks, r.chunks.unwrap() as i64);
    assert_eq!(docs[0].summary, r.summary);
    assert!(!docs[0].created.is_empty());
}

#[test]
fn list_session_docs_empty() {
    let conn = setup();
    assert!(list_session_docs_on(&conn, "s1").unwrap().is_empty());
}

#[test]
fn find_meta_locates_path_and_reports_missing() {
    let conn = setup();
    let msg = add_msg(&conn, "s1", &[meta("a.pdf", r"D:\att\s1\a.pdf", None)]);
    let (sid, m) = find_meta_on(&conn, msg, r"D:\att\s1\a.pdf").unwrap();
    assert_eq!(sid, "s1");
    assert_eq!(m.name, "a.pdf");
    assert!(find_meta_on(&conn, msg, r"D:\att\s1\ghost.pdf").is_err());
    assert!(find_meta_on(&conn, 99999, r"D:\att\s1\a.pdf").is_err());
}

#[test]
fn reuse_parsed_copies_chunks_to_target() {
    let conn = setup();
    let r = crate::doc::service::ingest(&conn, "s1", "a.pdf", "pdf", "## 一\n乙丙丁乙丙丁");
    let doc_id = r.doc_id.unwrap();
    let mut m = meta("a.pdf", r"D:\att\s1\a.pdf", Some(&doc_id));
    m.extract_note = Some("旧的失败提示".into());

    let (out, reused) = reuse_parsed_on(&conn, "s1", "s2", m).unwrap();
    assert!(reused);
    assert_eq!(out.chunk_count, r.chunks);
    assert!(out.extract_note.is_none(), "解析成功应清掉失败提示");

    let target_docs = crate::doc::list_docs(&conn, "s2").unwrap();
    assert_eq!(target_docs.len(), 1);
    assert_eq!(target_docs[0].doc_id, doc_id);
    assert!(
        !crate::doc::search(&conn, "s2", "乙丙丁", None, 5)
            .unwrap()
            .hits
            .is_empty()
    );
}

#[test]
fn reuse_parsed_falls_back_when_unparsed() {
    let conn = setup();
    let (out, reused) =
        reuse_parsed_on(&conn, "s1", "s2", meta("a.pdf", r"D:\att\s1\a.pdf", None)).unwrap();
    assert!(!reused);
    assert!(out.chunk_count.is_none());
    assert!(crate::doc::list_docs(&conn, "s2").unwrap().is_empty());
}
