//! D-04 单元测试:部分接受、非法标识、撤销日志幂等、写回无残留临时文件。

#[test]
fn partial_reject_restores_only_that_block() {
    let old = "fn a() {}\nfn b() {}\nfn c() {}\nfn d() {}\nfn e() {}\nfn f() {}\nfn g() {}\nfn h() {}\nfn i() {}\nfn j() {}\n";
    let current = old
        .replace("fn b()", "fn b2()")
        .replace("fn j()", "fn j2()");

    let (kept, accepted, rejected) =
        super::rebuild_current(old, &current, &["c1".to_string()]).unwrap();
    assert_eq!(kept, old.replace("fn b()", "fn b2()"));
    assert_eq!((accepted, rejected), (1, 1));

    let (all, accepted, rejected) = super::rebuild_current(old, &current, &[]).unwrap();
    assert_eq!(all, current);
    assert_eq!((accepted, rejected), (2, 0));

    let (none, accepted, rejected) =
        super::rebuild_current(old, &current, &["c0".into(), "c1".into()]).unwrap();
    assert_eq!(none, old);
    assert_eq!((accepted, rejected), (0, 2));
}

#[test]
fn unknown_block_ids_are_rejected() {
    assert!(super::rebuild_current("a\n", "b\n", &["c9".into()]).is_err());
    assert!(super::rebuild_current("a\n", "b\n", &["x0".into()]).is_err());
}

#[test]
fn undo_log_and_backup_are_idempotent() {
    let base = std::env::temp_dir().join(format!("myagent-hunk-log-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);

    let entry = super::store::begin_at(&base, "cp1", "s1", "a.txt", b"before\n").unwrap();
    assert_eq!(
        super::store::read_backup_at(&base, &entry.id).unwrap(),
        b"before\n"
    );
    assert!(!super::store::get_at(&base, &entry.id).unwrap().undone);

    super::store::mark_undone_at(&base, &entry.id).unwrap();
    super::store::mark_undone_at(&base, &entry.id).unwrap();
    assert!(super::store::get_at(&base, &entry.id).unwrap().undone);
    // 备份不随撤销删除,重复撤销仍可读
    assert_eq!(
        super::store::read_backup_at(&base, &entry.id).unwrap(),
        b"before\n"
    );

    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn write_file_leaves_no_temp_file() {
    let dir = std::env::temp_dir().join(format!("myagent-hunk-write-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let dst = dir.join("a.txt");
    std::fs::write(&dst, "old").unwrap();

    super::write_file(&dst, b"new\n").unwrap();
    assert_eq!(std::fs::read_to_string(&dst).unwrap(), "new\n");
    let count = std::fs::read_dir(&dir).unwrap().count();
    assert_eq!(count, 1, "临时文件应被清理");

    let _ = std::fs::remove_dir_all(&dir);
}
