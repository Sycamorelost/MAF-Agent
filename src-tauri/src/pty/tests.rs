//! PTY 单元测试 —— 回放、注册表与关停顺序的边界行为。
//!
//! 拆成独立文件是为了让 `pty/mod.rs` 保持在 400 行守卫以内。

use super::*;

fn ev(seq: u64, data: &str) -> TerminalOutputEvent {
    TerminalOutputEvent {
        terminal_id: "t".into(),
        seq,
        data: data.into(),
    }
}

fn sess() -> TerminalSession {
    TerminalSession::new(
        "t".into(),
        Some("s".into()),
        "D:/x".into(),
        "powershell.exe".into(),
    )
}

#[test]
fn replay_returns_only_newer_chunks() {
    let s = sess();
    for i in 1..=5 {
        s.push_output(ev(i, "x"));
    }
    let got = s.replay(2, 100);
    assert_eq!(got.iter().map(|e| e.seq).collect::<Vec<_>>(), vec![3, 4, 5]);
}

#[test]
fn replay_respects_limit() {
    let s = sess();
    for i in 1..=10 {
        s.push_output(ev(i, "x"));
    }
    assert_eq!(s.replay(0, 3).len(), 3);
}

#[test]
fn output_log_is_byte_bounded_and_keeps_newest() {
    let s = sess();
    let chunk = "a".repeat(8 * 1024);
    for i in 1..=64 {
        s.push_output(ev(i, &chunk));
    }
    let all = s.replay(0, 10_000);
    assert!(!all.is_empty());
    // 最新一块必须保留
    assert_eq!(all.last().unwrap().seq, 64);
    // 总量不超上限
    let total: usize = all.iter().map(|e| e.data.len()).sum();
    assert!(total <= OUTPUT_LOG_CAP_BYTES);
    // 最旧的已被丢弃
    assert!(all.first().unwrap().seq > 1);
}

#[test]
fn replay_on_empty_log_is_empty() {
    assert!(sess().replay(0, 10).is_empty());
}

#[test]
fn single_chunk_larger_than_cap_keeps_tail_instead_of_dropping() {
    let s = sess();
    // 4 倍上限的单块:必须保留尾部,而不是把整块丢掉
    let big = "b".repeat(OUTPUT_LOG_CAP_BYTES * 4);
    s.push_output(ev(1, &big));
    let all = s.replay(0, 10);
    assert_eq!(all.len(), 1, "超大单块不应被整块丢弃");
    assert!(all[0].data.len() <= OUTPUT_LOG_CAP_BYTES);
    assert!(all[0].data.len() >= OUTPUT_LOG_CAP_BYTES - 8);
}

#[test]
fn oversized_chunk_truncation_keeps_utf8_boundary() {
    let s = sess();
    // 每个汉字 3 字节,截断点必须落在字符边界上
    let big = "汉".repeat(OUTPUT_LOG_CAP_BYTES);
    s.push_output(ev(1, &big));
    let all = s.replay(0, 10);
    assert_eq!(all.len(), 1);
    // 能正常按 &str 取出即说明没有切坏
    assert!(all[0].data.chars().all(|c| c == '汉'));
}

#[test]
fn replay_zero_limit_still_returns_one() {
    // limit=0 不应返回空,否则前端首帧会以为"没有历史"
    let s = sess();
    s.push_output(ev(1, "a"));
    assert_eq!(s.replay(0, 0).len(), 1);
}

#[test]
fn replay_after_latest_seq_is_empty() {
    let s = sess();
    for i in 1..=3 {
        s.push_output(ev(i, "a"));
    }
    assert!(s.replay(3, 100).is_empty());
    assert!(s.replay(9_999, 100).is_empty());
}

#[test]
fn push_output_survives_many_chunks() {
    // 高频输出:10 万块不能 panic,且 seq 顺序不乱
    let s = sess();
    for i in 1..=100_000u64 {
        s.push_output(ev(i, "x"));
    }
    let tail = s.replay(99_995, 10);
    assert_eq!(tail.last().unwrap().seq, 100_000);
    assert!(tail.windows(2).all(|w| w[0].seq < w[1].seq));
}

#[test]
fn registry_remove_missing_id_is_noop() {
    // 重复点停止 / 停止不存在的终端:不能 panic
    let reg = TerminalRegistry::default();
    reg.remove("nope");
    assert!(reg.get("nope").is_none());
}

#[test]
fn registry_insert_same_id_replaces_previous() {
    let reg = TerminalRegistry::default();
    reg.insert(std::sync::Arc::new(sess()));
    reg.insert(std::sync::Arc::new(sess()));
    assert_eq!(reg.list().len(), 1);
}

#[test]
fn registry_list_carries_session_id_for_adoption() {
    let reg = TerminalRegistry::default();
    reg.insert(std::sync::Arc::new(sess()));
    let list = reg.list();
    assert_eq!(list[0].session_id.as_deref(), Some("s"));
}

#[test]
fn registry_seq_is_monotonic_per_session() {
    let reg = TerminalRegistry::default();
    reg.insert(std::sync::Arc::new(sess()));
    let a = reg.next_seq("t");
    let b = reg.next_seq("t");
    assert!(b > a, "seq 必须单调递增,前端靠它去重");
}

#[test]
fn join_reader_returns_immediately_without_handle() {
    // 没有 reader 线程时必须立刻返回 true,不能阻塞
    let mut h = TerminalHandle {
        master: None,
        writer: None,
        reader_handle: None,
        child_pid: None,
    };
    assert!(h.join_reader(std::time::Duration::from_millis(50)));
}

#[test]
fn session_records_exit_code_for_later_adoption() {
    // 用户敲 exit 后监视线程回填退出码;切回项目时 terminal_list 才能正确报"已结束"
    let s = sess();
    assert!((*s.exit_code.lock().unwrap()).is_none());
    s.mark_exited(Some(7));
    assert_eq!(*s.exit_code.lock().unwrap(), Some(7));
}

#[test]
fn shell_candidates_put_pwsh_first_and_keep_paths_unique() {
    let cands = shell_candidates();
    assert_eq!(cands[0].path, "pwsh.exe", "PowerShell 7+ 必须优先");
    assert_eq!(cands[1].path, "powershell.exe");
    assert_eq!(cands[2].path, "cmd.exe");
    let mut paths: Vec<String> = cands.iter().map(|c| c.path.to_lowercase()).collect();
    let total = paths.len();
    paths.sort();
    paths.dedup();
    assert_eq!(paths.len(), total, "候选路径不能重复");
    assert!(cands.iter().any(|c| c.kind == ShellKind::GitBash));
    assert!(cands.iter().any(|c| c.kind == ShellKind::Wsl));
}

#[cfg(windows)]
#[test]
fn detect_windows_shells_returns_only_available_and_includes_cmd() {
    let got = detect_windows_shells();
    assert!(!got.is_empty());
    assert!(got.iter().all(|(_, p)| shell_available(p)));
    assert!(
        got.iter().any(|(_, p)| p.eq_ignore_ascii_case("cmd.exe")),
        "Windows 上 cmd.exe 必然可用"
    );
    // 动态补入的 Git Bash 也不能与固定候选重复
    let mut paths: Vec<String> = got.iter().map(|(_, p)| p.to_lowercase()).collect();
    let total = paths.len();
    paths.sort();
    paths.dedup();
    assert_eq!(paths.len(), total, "检测结果不能有重复路径");
}

#[test]
fn resolve_shell_path_keeps_existing_absolute_path() {
    // 已带目录且存在的路径原样返回,不能再拼一次 PATH 查找
    let exe = std::env::current_exe()
        .unwrap()
        .to_string_lossy()
        .to_string();
    assert_eq!(resolve_shell_path(&exe), exe);
}

#[test]
fn wsl_entry_requires_an_installed_distro() {
    // 只有 wsl.exe 而没有发行版时不能展示入口(点开必然失败)
    let listed = detect_windows_shells()
        .iter()
        .any(|(k, _)| *k == ShellKind::Wsl);
    assert_eq!(listed, shell_available("wsl.exe") && wsl_has_distro());
}

#[test]
fn shutdown_clears_writer_and_master() {
    // 顺序保证:shutdown 后 master 必为 None,reader 才能退出
    let mut h = TerminalHandle {
        master: None,
        writer: None,
        reader_handle: None,
        child_pid: None,
    };
    h.shutdown();
    assert!(h.master.is_none());
    assert!(h.writer.is_none());
}
