//! 命令注册快照：拆分只允许改结构，不允许改命令名与数量。

use super::*;

fn registered() -> Vec<&'static str> {
    let domains: &[&[&str]] = &[
        session::COMMANDS,
        memory::COMMANDS,
        core::COMMANDS,
        attachment::COMMANDS,
        provider::COMMANDS,
        workflow::COMMANDS,
        system::COMMANDS,
        island::COMMANDS,
        mcp::COMMANDS,
        dev::COMMANDS,
    ];
    domains
        .iter()
        .flat_map(|paths| paths.iter())
        .map(|path| path.rsplit("::").next().unwrap_or(path))
        .collect()
}

#[test]
fn 命令名与快照一致() {
    let mut names = registered();
    names.sort_unstable();
    let mut expected: Vec<&str> = include_str!("commands.snapshot.txt")
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    expected.sort_unstable();

    // B2(2026-12-15):失败时打印增删 diff,避免漏登时只看到整表比对失败。
    if names != expected {
        let added: Vec<_> = names.iter().filter(|n| !expected.contains(n)).collect();
        let removed: Vec<_> = expected.iter().filter(|n| !names.contains(n)).collect();
        eprintln!("\n[命令快照 diff]");
        eprintln!("  新增(已注册但快照缺失): {added:?}");
        eprintln!("  删除(快照有但未注册): {removed:?}");
        eprintln!("  → 请同步更新 src-tauri/src/commands/registry/commands.snapshot.txt\n");
    }
    assert_eq!(
        names, expected,
        "命令注册集合发生变化:确认无误后更新 commands.snapshot.txt(上方 diff 已列出增删项)"
    );
}

#[test]
fn 命令名不重复() {
    let mut names = registered();
    names.sort_unstable();
    let total = names.len();
    names.dedup();
    assert_eq!(names.len(), total, "存在重复注册的命令名");
}
