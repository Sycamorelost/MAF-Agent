use super::{GUARD_MARKER, build_guard, parse_model_override, strip_guard};

#[test]
fn parse_model_override_needs_both_parts() {
    assert_eq!(
        parse_model_override("deepseek::deepseek-chat"),
        Some(("deepseek".into(), "deepseek-chat".into()))
    );
    assert_eq!(
        parse_model_override(" deepseek :: v4 "),
        Some(("deepseek".into(), "v4".into()))
    );
    assert_eq!(parse_model_override("deepseek-chat"), None);
    assert_eq!(parse_model_override("::x"), None);
    assert_eq!(parse_model_override("x::"), None);
}

#[test]
fn shared_context_is_bounded_only_when_injected() {
    let long = "甲".repeat(7_000);
    let guard = build_guard("项目", "D:/work", Some(&long));
    assert!(guard.contains("项目共享上下文过长,已截断"));
    let injected = guard
        .split("- 共享上下文: ")
        .nth(1)
        .unwrap()
        .split("\n\n你是一个专业的代码助手")
        .next()
        .unwrap();
    assert!(injected.chars().count() <= 6_000);
    assert_eq!(long.chars().count(), 7_000, "原文不被改写");

    let short = build_guard("项目", "D:/work", Some("  简短约束  "));
    assert!(short.contains("- 共享上下文: 简短约束\n"));
    assert!(!short.contains("已截断"));
}

#[test]
fn strip_guard_keeps_user_prompt_only() {
    let text = format!("我的自定义提示\n\n{GUARD_MARKER}\n- 项目名: x");
    assert_eq!(strip_guard(&text), "我的自定义提示");
    assert_eq!(strip_guard("无项目"), "无项目");
}
