//! `checkpoints` 单元测试:往返 / 冲突 / 上限 / LRU / 幂等 / 二进制。

use super::*;
use std::path::PathBuf;

fn setup() -> (Connection, PathBuf, PathBuf) {
    let conn = Connection::open_in_memory().unwrap();
    conn.execute_batch(DDL).unwrap();
    let base = std::env::temp_dir().join(format!("maf-cp-{}", uuid::Uuid::new_v4()));
    let root = base.join("ws");
    let dir = base.join("cp");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::create_dir_all(&dir).unwrap();
    (conn, root, dir)
}

fn write(root: &std::path::Path, name: &str, bytes: &[u8]) {
    let p = root.join(name);
    if let Some(parent) = p.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    std::fs::write(p, bytes).unwrap();
}

fn snapshot(
    conn: &Connection,
    root: &std::path::Path,
    dir: &std::path::Path,
    files: &[&str],
) -> Option<Checkpoint> {
    create_with(
        conn,
        root,
        dir,
        "s1",
        "main",
        None,
        "test",
        files.iter().map(|f| root.join(f)).collect(),
    )
    .unwrap()
}

/// 恢复后:改动过的文件回到快照内容,快照之后新建的文件被删除。
#[test]
fn restore_roundtrip_and_removes_new_files() {
    let (conn, root, dir) = setup();
    write(&root, "a.txt", b"A");
    let cp1 = snapshot(&conn, &root, &dir, &["a.txt"]).unwrap();
    write(&root, "a.txt", b"B");
    write(&root, "b.txt", b"NEW");
    let _cp2 = snapshot(&conn, &root, &dir, &["a.txt", "b.txt"]).unwrap();

    let report = restore_with(&conn, &root, &dir, &cp1.id).unwrap();
    assert_eq!(std::fs::read(root.join("a.txt")).unwrap(), b"A");
    assert!(!root.join("b.txt").exists(), "快照之后新建的文件应被移除");
    assert_eq!(report.restored, 1);
    assert_eq!(report.deleted, 1);
    std::fs::remove_dir_all(root.parent().unwrap()).ok();
}

/// 检查点之后出现「外部修改」时中止恢复并列出冲突文件。
#[test]
fn restore_aborts_on_external_modification() {
    let (conn, root, dir) = setup();
    write(&root, "a.txt", b"A");
    let cp1 = snapshot(&conn, &root, &dir, &["a.txt"]).unwrap();
    write(&root, "a.txt", b"B");
    let _cp2 = snapshot(&conn, &root, &dir, &["a.txt"]).unwrap();
    // 绕过工具直接改文件 = 外部修改
    write(&root, "a.txt", b"MANUAL");
    let err = restore_with(&conn, &root, &dir, &cp1.id).unwrap_err();
    assert!(err.contains("外部修改") && err.contains("a.txt"), "{err}");
    assert_eq!(std::fs::read(root.join("a.txt")).unwrap(), b"MANUAL");
    std::fs::remove_dir_all(root.parent().unwrap()).ok();
}

/// 超过 50MB 只存清单并拒绝恢复。
#[test]
fn oversized_checkpoint_is_manifest_only() {
    let (conn, root, dir) = setup();
    let p = root.join("big.bin");
    let f = std::fs::File::create(&p).unwrap();
    f.set_len((MAX_BYTES + 1) as u64).unwrap(); // 稀疏文件,不实际占盘
    drop(f);
    let cp = snapshot(&conn, &root, &dir, &["big.bin"]).unwrap();
    assert!(!cp.complete);
    let err = restore_with(&conn, &root, &dir, &cp.id).unwrap_err();
    assert!(err.contains("50MB"), "{err}");
    std::fs::remove_dir_all(root.parent().unwrap()).ok();
}

/// 每会话最多保留 20 个检查点。
#[test]
fn prune_keeps_latest_twenty() {
    let (conn, root, dir) = setup();
    write(&root, "a.txt", b"A");
    for _ in 0..22 {
        snapshot(&conn, &root, &dir, &["a.txt"]).unwrap();
    }
    let list = list_with(&conn, "s1", None).unwrap();
    assert_eq!(list.len(), MAX_KEEP);
    let dirs = std::fs::read_dir(&dir).unwrap().count();
    assert_eq!(dirs, MAX_KEEP, "被淘汰检查点的磁盘快照应一并删除");
    std::fs::remove_dir_all(root.parent().unwrap()).ok();
}

/// 二进制文件往返一致;重复恢复幂等。
#[test]
fn binary_restore_is_idempotent() {
    let (conn, root, dir) = setup();
    let bytes = [0u8, 255, 1, 2, 128];
    write(&root, "bin.dat", &bytes);
    let cp = snapshot(&conn, &root, &dir, &["bin.dat"]).unwrap();
    write(&root, "bin.dat", b"changed");
    restore_with(&conn, &root, &dir, &cp.id).unwrap();
    assert_eq!(std::fs::read(root.join("bin.dat")).unwrap(), bytes);
    restore_with(&conn, &root, &dir, &cp.id).unwrap();
    assert_eq!(std::fs::read(root.join("bin.dat")).unwrap(), bytes);
    std::fs::remove_dir_all(root.parent().unwrap()).ok();
}

/// 没有写入文件时不产生空检查点。
#[test]
fn empty_write_set_creates_nothing() {
    let (conn, root, dir) = setup();
    assert!(snapshot(&conn, &root, &dir, &[]).is_none());
    std::fs::remove_dir_all(root.parent().unwrap()).ok();
}
