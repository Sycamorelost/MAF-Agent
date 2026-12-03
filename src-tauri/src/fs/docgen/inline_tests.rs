use super::*;

#[test]
fn parses_bold_and_code() {
    let segs = parse_inline("这是 **粗体** 与 `code` 示例");
    let emphases: Vec<Emphasis> = segs.iter().map(|s| s.emphasis).collect();
    assert!(emphases.contains(&Emphasis::Bold));
    assert!(emphases.contains(&Emphasis::Code));
    assert_eq!(
        segs.iter()
            .find(|s| s.emphasis == Emphasis::Code)
            .unwrap()
            .text,
        "code"
    );
}

#[test]
fn adds_space_between_chinese_and_ascii() {
    assert_eq!(normalize_zh("使用Python实现"), "使用 Python 实现");
    assert_eq!(normalize_zh("共 12 个"), "共 12 个");
    // 标点两侧不加空格
    assert_eq!(normalize_zh("结束。Next"), "结束。Next");
}

#[test]
fn collapses_repeated_punctuation() {
    assert_eq!(normalize_zh("注意！！！"), "注意！");
    assert_eq!(normalize_zh("真的??"), "真的?");
}

#[test]
fn joins_soft_wrapped_lines() {
    assert_eq!(join_soft("hello", "world"), "hello world");
    assert_eq!(join_soft("中文", "换行"), "中文换行");
}

#[test]
fn converts_latex_to_readable_text() {
    assert_eq!(math_to_text(r"X=\{M_1,\dots,M_{12}\}"), "X={M₁,…,M₁₂}");
    assert_eq!(math_to_text(r"a \times b \le c"), "a × b ≤ c");
    assert_eq!(math_to_text(r"x^2 + y^2"), "x² + y²");
    assert_eq!(math_to_text(r"\text{时间} \mid 10"), "时间 | 10");
}

#[test]
fn keeps_raw_latex_for_docx_math() {
    let segs = parse_inline(r"由 $E=mc^2$ 可得");
    let math = segs
        .iter()
        .find(|s| s.emphasis == Emphasis::Math)
        .expect("应保留公式片段");
    assert_eq!(math.text, r"E=mc^2");
}

#[test]
fn display_width_counts_cjk_as_two() {
    assert_eq!(display_width("abc"), 3);
    assert_eq!(display_width("中文"), 4);
}
