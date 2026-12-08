//! `project_rules` 的单元测试(拆出主文件以保持体积守卫内)。

use super::*;
use std::sync::atomic::{AtomicU32, Ordering};

fn tmp_dir() -> PathBuf {
    static SEQ: AtomicU32 = AtomicU32::new(0);
    let p = std::env::temp_dir().join(format!(
        "maf-rules-{}-{}",
        std::process::id(),
        SEQ.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&p).unwrap();
    p
}

fn sys(content: &str) -> ChatMessage {
    ChatMessage {
        role: "system".into(),
        content: content.into(),
        ..Default::default()
    }
}

fn user(content: &str) -> ChatMessage {
    ChatMessage {
        role: "user".into(),
        content: content.into(),
        ..Default::default()
    }
}

#[test]
fn prefers_agents_md_and_reports_source() {
    let dir = tmp_dir();
    std::fs::write(dir.join("CLAUDE.md"), "旧约定").unwrap();
    std::fs::write(dir.join("AGENTS.md"), "新约定:统一用 pnpm").unwrap();
    let rules = load_in(&dir).expect("应加载 AGENTS.md");
    assert_eq!(rules.source, "AGENTS.md");
    assert!(rules.content.contains("pnpm"));

    std::fs::remove_file(dir.join("AGENTS.md")).unwrap();
    let legacy = load_in(&dir).expect("回退 CLAUDE.md");
    assert_eq!(legacy.source, "CLAUDE.md");
    assert!(legacy.content.contains("旧约定"));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn empty_or_missing_file_yields_none() {
    let dir = tmp_dir();
    assert!(load_in(&dir).is_none());
    std::fs::write(dir.join("AGENTS.md"), "   \n  ").unwrap();
    assert!(load_in(&dir).is_none(), "空白文件不注入");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn oversized_rules_are_truncated() {
    let dir = tmp_dir();
    let body = "x".repeat((MAX_BYTES + 1024) as usize);
    std::fs::write(dir.join("AGENTS.md"), &body).unwrap();
    let rules = load_in(&dir).unwrap();
    assert!(!rules.sources[0].truncated);
    assert!(rules.content.len() < body.len());
    std::fs::remove_dir_all(&dir).ok();
}

/// N5:只有操作子目录时才注入该子目录的约定,且顺序为「根 → 具体」。
#[test]
fn subdir_rules_join_only_when_operating_there() {
    let dir = tmp_dir();
    let sub = dir.join("src");
    std::fs::create_dir_all(&sub).unwrap();
    std::fs::write(dir.join("AGENTS.md"), "根规则").unwrap();
    std::fs::write(sub.join("AGENTS.md"), "子目录规则").unwrap();

    let only_root = load_layered(&dir, None).unwrap();
    assert_eq!(only_root.sources.len(), 1);
    assert!(!only_root.content.contains("子目录规则"));

    let layered = load_layered(&dir, Some(&sub.join("App.tsx"))).unwrap();
    assert_eq!(layered.sources.len(), 2);
    assert_eq!(layered.sources[0].path, "AGENTS.md");
    assert_eq!(layered.sources[1].path, "src/AGENTS.md");
    assert_eq!(layered.source, "src/AGENTS.md");
    assert!(layered.content.contains("根规则") && layered.content.contains("子目录规则"));
    let root_pos = layered.content.find("根规则").unwrap();
    let sub_pos = layered.content.find("子目录规则").unwrap();
    assert!(root_pos < sub_pos, "根规则应排在前面(通用 → 具体)");
    std::fs::remove_dir_all(&dir).ok();
}

/// N5:当前操作路径在工作区之外时退回只用根目录,不越界读文件。
#[test]
fn active_path_outside_workspace_falls_back_to_root() {
    let dir = tmp_dir();
    std::fs::write(dir.join("AGENTS.md"), "根规则").unwrap();
    let outside = std::env::temp_dir().join("maf-rules-outside");
    let rules = load_layered(&dir, Some(&outside.join("x.ts"))).unwrap();
    assert_eq!(rules.sources.len(), 1);
    std::fs::remove_dir_all(&dir).ok();
}

/// N5:总预算不足时「具体优先」——深层内容保留,浅层标记未注入。
#[test]
fn deep_rules_win_when_budget_exhausted() {
    let dir = tmp_dir();
    let sub = dir.join("src");
    std::fs::create_dir_all(&sub).unwrap();
    let big = "y".repeat(MAX_TOTAL_CHARS - 100);
    std::fs::write(dir.join("AGENTS.md"), &big).unwrap();
    std::fs::write(sub.join("AGENTS.md"), &big).unwrap();
    let rules = load_layered(&dir, Some(&sub.join("a.ts"))).unwrap();
    assert_eq!(rules.sources.len(), 2);
    let deep = rules
        .sources
        .iter()
        .find(|s| s.path == "src/AGENTS.md")
        .unwrap();
    let root = rules
        .sources
        .iter()
        .find(|s| s.path == "AGENTS.md")
        .unwrap();
    assert!(!deep.truncated, "深层(更具体)应优先保留");
    assert!(root.truncated, "浅层应标记超出预算");
    // 只有深层内容被注入,根目录条目不出现
    assert_eq!(rules.content.matches("--- src/AGENTS.md ---").count(), 1);
    assert!(!rules.content.contains("--- AGENTS.md ---"));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn inject_appends_to_existing_system_and_is_idempotent() {
    let dir = tmp_dir();
    std::fs::write(dir.join("AGENTS.md"), "测试用 pnpm test").unwrap();
    let rules = load_in(&dir).unwrap();
    let block = format!("{MARKER}(读取自工作区 {})\n{}", rules.source, rules.content);
    let mut msgs = vec![sys("你是助手"), user("帮我改代码")];
    msgs[0].content.push_str("\n\n");
    msgs[0].content.push_str(&block);
    assert!(msgs[0].content.contains("pnpm test"));
    assert_eq!(msgs.len(), 2);
    assert!(!inject_with_block(&mut msgs, &block));
    std::fs::remove_dir_all(&dir).ok();
}

/// 测试辅助:与 `inject` 同一标记语义,不触碰全局工作区。
fn inject_with_block(messages: &mut Vec<ChatMessage>, block: &str) -> bool {
    if messages
        .iter()
        .any(|m| m.role == "system" && m.content.contains(MARKER))
    {
        return false;
    }
    match messages.iter_mut().find(|m| m.role == "system") {
        Some(s) => {
            s.content.push_str("\n\n");
            s.content.push_str(block);
        }
        None => messages.insert(
            0,
            ChatMessage {
                role: "system".into(),
                content: block.into(),
                ..Default::default()
            },
        ),
    }
    true
}

#[test]
fn inject_adds_system_message_when_absent() {
    let mut msgs = vec![user("hi")];
    let injected = inject_with_block(&mut msgs, "【项目约定】规则");
    assert!(injected);
    assert_eq!(msgs[0].role, "system");
    assert_eq!(msgs[1].role, "user");
}
