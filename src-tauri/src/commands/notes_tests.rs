//! `commands::notes` 单元测试(从 notes.rs 拆出)。

use super::*;

#[test]
fn parse_and_render_roundtrip() {
    let fm = NoteFrontmatter {
        id: "abcd1234".into(),
        title: "记忆术".into(),
        tags: vec!["学习".into(), "方法".into()],
        created: "2026-10-14T10:00:00+08:00".into(),
        updated: "2026-10-14T10:00:00+08:00".into(),
    };
    let body_in = "# 标题\n\n正文内容";
    let text = render_note(&fm, body_in);
    let (fm2, body) = parse_note(&text);
    assert_eq!(fm2.id, "abcd1234");
    assert_eq!(fm2.title, "记忆术");
    assert_eq!(fm2.tags, vec!["学习".to_string(), "方法".to_string()]);
    // save→get 严格往返:尾随换行不能被带回来(FUNC-4 回归)
    assert_eq!(body, body_in);
}

#[test]
fn parse_without_frontmatter_keeps_body() {
    let (fm, body) = parse_note("# 裸正文");
    assert!(fm.id.is_empty());
    assert_eq!(body, "# 裸正文");
}

#[test]
fn excerpt_collapses_newlines() {
    let e = excerpt_of("第一行\n第二行");
    assert_eq!(e, "第一行 第二行");
}

#[test]
fn excerpt_strips_markdown_marks() {
    // 预置笔记的典型开头:标题 + 引用说明 → 摘要不含 # / > 符号
    let body = "# 数据清洗常见规则\n\n> 通用最佳实践整理。让 AI 清洗表格时参考。\n\n## 一、去重\n\n正文内容";
    let e = excerpt_of(body);
    assert!(!e.contains('#'), "摘要不应含标题符号: {e}");
    assert!(!e.contains('>'), "摘要不应含引用符号: {e}");
    assert!(
        e.starts_with("数据清洗常见规则 通用最佳实践整理"),
        "实际: {e}"
    );
}

#[test]
fn excerpt_skips_table_separator_and_list_marks() {
    let body = "| 英文 | 中文 |\n| --- | --- |\n| apple | 苹果 |\n\n- 第一条\n* 第二条";
    let e = excerpt_of(body);
    assert!(!e.contains('|'), "摘要不应含表格竖线: {e}");
    assert!(!e.contains("---"), "摘要不应含分隔行: {e}");
    assert!(e.contains("英文 中文"), "实际: {e}");
    assert!(e.contains("apple 苹果"), "实际: {e}");
    assert!(e.contains("第一条 第二条"), "实际: {e}");
}

#[test]
fn tags_to_db_serializes() {
    let raw = tags_to_db(&["a".into(), " b ".into(), "".into()]);
    assert_eq!(raw, "a,b");
}
