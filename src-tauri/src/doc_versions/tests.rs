//! D-01 版本历史单元测试(内存 SQLite + 临时目录,不依赖全局数据目录)。

use std::fs;
use std::path::PathBuf;

use rusqlite::Connection;

use super::store;
use super::*;

struct Fixture {
    conn: Connection,
    root: PathBuf,
}

impl Fixture {
    fn new(name: &str) -> Self {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(store::DDL).unwrap();
        let root = std::env::temp_dir().join(format!(
            "maf-docver-{name}-{}",
            uuid::Uuid::new_v4().simple()
        ));
        fs::create_dir_all(&root).unwrap();
        Self { conn, root }
    }

    fn source(&self, name: &str, text: &str) -> PathBuf {
        let p = self.root.join(name);
        if let Some(parent) = p.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(&p, text).unwrap();
        p
    }

    fn snapshot(&self, doc_id: &str, path: &Path, text: &str) -> VersionMeta {
        store::snapshot_with(
            &self.conn,
            &self.root,
            "note",
            doc_id,
            &path.to_string_lossy(),
            "标题",
            text,
            "手动",
        )
        .unwrap()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

#[test]
fn snapshot_list_and_read_roundtrip() {
    let f = Fixture::new("roundtrip");
    let path = f.source("notes/a.md", "第一版");
    let v1 = f.snapshot("a", &path, "第一版");
    let v2 = f.snapshot("a", &path, "第二版");

    let list = store::list_with(&f.conn, "note", "a").unwrap();
    assert_eq!(list.len(), 2);
    assert_eq!(list[0].id, v2.id, "列表按新 → 旧");
    assert_eq!(list[1].id, v1.id);

    let (_, text) = store::read_with(&f.conn, &f.root, v1.id).unwrap();
    assert_eq!(text, "第一版");
    assert!(v1.checksum.len() == 64, "SHA-256 十六进制长度");
}

#[test]
fn diff_reports_line_changes_and_reuses_hunks() {
    let f = Fixture::new("diff");
    let path = f.source("notes/b.md", "a\nb\nc\n");
    let v1 = f.snapshot("b", &path, "a\nb\nc\n");
    let v2 = f.snapshot("b", &path, "a\nB\nc\n");

    let diff = diff_with(&f.conn, &f.root, v2.id, Some(v1.id)).unwrap();
    assert_eq!(diff.additions, 1);
    assert_eq!(diff.deletions, 1);
    assert!(!diff.truncated);
    assert_eq!(diff.hunks.len(), 1);
    let kinds: String = diff.hunks[0].lines.iter().map(|l| l.kind.clone()).collect();
    assert!(kinds.contains('-') && kinds.contains('+'));
}

#[test]
fn diff_without_base_compares_current_file() {
    let f = Fixture::new("current");
    let path = f.source("notes/c.md", "old\n");
    let v1 = f.snapshot("c", &path, "old\n");
    fs::write(&path, "new\n").unwrap();

    let diff = diff_with(&f.conn, &f.root, v1.id, None).unwrap();
    assert!(diff.base.is_none());
    assert_eq!(diff.additions, 1);
    assert_eq!(diff.deletions, 1);
}

#[test]
fn restore_saves_current_then_overwrites() {
    let f = Fixture::new("restore");
    let path = f.source("notes/d.md", "版本一");
    let v1 = f.snapshot("d", &path, "版本一");
    fs::write(&path, "版本二").unwrap();

    let report = restore_with(&f.conn, &f.root, v1.id, 30).unwrap();
    assert!(report.restored);
    assert!(report.snapshot_id.is_some(), "恢复前必须保存当前版本");
    assert_eq!(fs::read_to_string(&path).unwrap(), "版本一");
    let list = store::list_with(&f.conn, "note", "d").unwrap();
    assert_eq!(list.len(), 2, "恢复前自动快照新增一份");
    assert_eq!(list[0].note, "恢复前自动快照");
}

#[test]
fn restore_aborts_without_overwrite_when_checksum_mismatch() {
    let f = Fixture::new("bad-checksum");
    let path = f.source("notes/e.md", "原始");
    let v1 = f.snapshot("e", &path, "快照内容");
    fs::write(&path, "当前内容").unwrap();

    // 篡改磁盘快照,校验和必须拦住恢复
    let meta = store::get_with(&f.conn, v1.id).unwrap().unwrap();
    let snap = store::doc_dir(&f.root, "note", "e").join(&meta.file);
    fs::write(&snap, "被篡改").unwrap();

    let err = restore_with(&f.conn, &f.root, v1.id, 30).unwrap_err();
    assert!(err.contains("校验和"), "错误应说明校验失败: {err}");
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        "当前内容",
        "恢复失败不得覆盖原文件"
    );
}

#[test]
fn prune_keeps_newest_and_removes_files() {
    let f = Fixture::new("prune");
    let path = f.source("notes/f.md", "v0");
    let mut ids = Vec::new();
    for i in 0..5 {
        let v = f.snapshot("f", &path, &format!("v{i}"));
        ids.push(v.id);
    }
    let removed = store::prune_with(&f.conn, &f.root, "note", "f", 2).unwrap();
    assert_eq!(removed, 3);
    let list = store::list_with(&f.conn, "note", "f").unwrap();
    assert_eq!(list.len(), 2);
    assert_eq!(list[0].id, ids[4]);
    assert_eq!(list[1].id, ids[3]);
    let files: Vec<_> = fs::read_dir(store::doc_dir(&f.root, "note", "f"))
        .unwrap()
        .flatten()
        .collect();
    assert_eq!(files.len(), 2, "磁盘快照与索引同步清理");
}

#[test]
fn auto_snapshot_respects_switch_and_dedup() {
    let f = Fixture::new("auto");
    let off = VersionConfig::default();
    assert!(
        auto_snapshot_with(&f.conn, &f.root, &off, "note", "g", "p", "标题", "内容")
            .unwrap()
            .is_none(),
        "默认关闭"
    );

    let cfg = VersionConfig {
        auto_snapshot: true,
        keep: 30,
        min_interval_minutes: 5,
    };
    let first =
        auto_snapshot_with(&f.conn, &f.root, &cfg, "note", "g", "p", "标题", "内容").unwrap();
    assert!(first.is_some());
    let same =
        auto_snapshot_with(&f.conn, &f.root, &cfg, "note", "g", "p", "标题", "内容").unwrap();
    assert!(same.is_none(), "内容未变不重复快照");
}

#[test]
fn auto_snapshot_size_trigger_ignores_interval() {
    let f = Fixture::new("size-trigger");
    let cfg = VersionConfig {
        auto_snapshot: true,
        keep: 30,
        min_interval_minutes: 60,
    };
    let small = "a".repeat(16);
    assert!(
        auto_snapshot_with(&f.conn, &f.root, &cfg, "note", "h", "p", "标题", &small)
            .unwrap()
            .is_some()
    );
    // 间隔内的小改动被节流
    let small2 = "a".repeat(32);
    assert!(
        auto_snapshot_with(&f.conn, &f.root, &cfg, "note", "h", "p", "标题", &small2)
            .unwrap()
            .is_none()
    );
    // 体积变化超过阈值时仍生成
    let big = "a".repeat((SIZE_TRIGGER_BYTES as usize) + 512);
    assert!(
        auto_snapshot_with(&f.conn, &f.root, &cfg, "note", "h", "p", "标题", &big)
            .unwrap()
            .is_some()
    );
}

#[test]
fn oversized_snapshot_is_rejected() {
    let f = Fixture::new("oversize");
    let path = f.source("notes/i.md", "x");
    let big = "x".repeat(MAX_SNAPSHOT_BYTES + 1);
    let err = store::snapshot_with(
        &f.conn,
        &f.root,
        "note",
        "i",
        &path.to_string_lossy(),
        "标题",
        &big,
        "手动",
    )
    .unwrap_err();
    assert!(err.contains("未生成版本快照"), "{err}");
}

#[test]
fn unsupported_kind_is_rejected() {
    assert!(validate_kind("note").is_ok());
    assert!(validate_kind("deliverable").is_ok());
    assert!(validate_kind("session").is_err());
}
