//! 出稿预检:按实际文本框宽度估算容量、缩字并无损续页。
//!
//! 中文 1.0em、英文 0.55em、数字 0.5em。要点页与双栏/右图页可分页;
//! 表格、结构图等不可拆组合页若溢出则明确诊断,不静默丢内容。

use super::slides::{Layout, Slide, SlideChart, SlideTable};
use super::slides_theme::{
    BODY_MIN_PT, BODY_SIZE_STEPS, CONTENT_BOTTOM_IN, CONTENT_TOP_IN, LINE_SPACING, PT_PER_IN,
    TABLE_Y_EMU, TEXT_W_IN, TITLE_PT, TWO_COL_W_IN, aa_ok, check_theme, colors, contrast_ratio,
};

#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct PreflightReport {
    pub warnings: Vec<String>,
    pub diagnostics: Vec<String>,
    /// (原页序号 1-based, 续页数)
    pub page_split: Vec<(usize, usize)>,
}

pub(super) fn char_em(c: char) -> f64 {
    if c.is_ascii_digit() {
        0.5
    } else if c.is_ascii_alphabetic() {
        0.55
    } else if c.is_ascii() || c.is_whitespace() {
        0.35
    } else {
        1.0
    }
}
pub(super) fn text_em(s: &str) -> f64 {
    s.chars().map(char_em).sum()
}

fn body_height_in() -> f64 {
    CONTENT_BOTTOM_IN - CONTENT_TOP_IN
}

fn chars_per_line_for(pt: u32, width: f64) -> f64 {
    (width * PT_PER_IN / pt as f64).max(1.0)
}
fn lines_in(text: &str, pt: u32, width: f64) -> usize {
    let per_line = chars_per_line_for(pt, width);
    text.split('\n')
        .map(|line| (text_em(line) / per_line).ceil().max(1.0) as usize)
        .sum()
}
pub(super) fn lines_of(text: &str, pt: u32) -> usize {
    lines_in(text, pt, TEXT_W_IN)
}

fn capacity_lines(pt: u32, height: f64) -> usize {
    let line_h_in = (pt as f64 / PT_PER_IN) * LINE_SPACING;
    (height / line_h_in).floor().max(1.0) as usize
}

fn check_title(page: usize, title: &str, out: &mut PreflightReport) {
    let em = text_em(title);
    let limit = TEXT_W_IN * PT_PER_IN / TITLE_PT as f64;
    if em > limit {
        out.warnings.push(format!(
            "第 {page} 页标题约 {em:.0} 个字符宽,超过一行容量 {limit:.0}"
        ));
    }
}

fn check_table(page: usize, t: &SlideTable, out: &mut PreflightReport) {
    let cols = t.header.len().max(1);
    let col_chars = TEXT_W_IN / cols as f64 * PT_PER_IN / BODY_MIN_PT as f64;
    for (r, row) in t.rows.iter().enumerate() {
        for (c, cell) in row.iter().enumerate() {
            if text_em(cell) > col_chars * 3.0 {
                out.diagnostics.push(format!(
                    "第 {page} 页表格第 {} 行第 {} 列超过三行容量,请精简或拆表",
                    r + 1,
                    c + 1
                ));
            }
        }
    }
}

fn check_chart(page: usize, c: &SlideChart, theme: &str, out: &mut PreflightReport) {
    if c.categories.len() > 8 {
        out.warnings.push(format!(
            "第 {page} 页图表分类 {} 个,建议合并为不超过 8 个",
            c.categories.len()
        ));
    }
    let p = colors(theme);
    if !aa_ok(&p.text, &p.background) {
        out.diagnostics.push(format!(
            "第 {page} 页主题对比度不足 {:.2}:1",
            contrast_ratio(&p.text, &p.background)
        ));
    }
}

fn splittable(s: &Slide) -> bool {
    let plain = match s.layout {
        Layout::Bullets | Layout::TwoCol => s.image.is_none(),
        Layout::ImageRight => true,
        _ => false,
    };
    plain && s.table.is_none() && s.chart.is_none() && s.diagram.is_none()
}

fn fits(bullets: &[String], layout: Layout, pt: u32, width: f64, height: f64) -> bool {
    let capacity = capacity_lines(pt, height);
    if layout == Layout::TwoCol {
        let mid = bullets.len().div_ceil(2);
        let left: usize = bullets[..mid].iter().map(|b| lines_in(b, pt, width)).sum();
        let right: usize = bullets[mid..].iter().map(|b| lines_in(b, pt, width)).sum();
        left <= capacity && right <= capacity
    } else {
        bullets
            .iter()
            .map(|b| lines_in(b, pt, width))
            .sum::<usize>()
            <= capacity
    }
}

fn fit_pt(s: &Slide, width: f64, height: f64) -> Option<u32> {
    BODY_SIZE_STEPS
        .into_iter()
        .filter(|pt| *pt <= s.body_pt)
        .find(|pt| fits(&s.bullets, s.layout, *pt, width, height))
}

/// 单条超过整页时按 UTF-8 字符边界切片;拼接所有切片必等于原文。
fn split_long_bullet(text: &str, pt: u32, width: f64, height: f64) -> Vec<String> {
    let per_line = chars_per_line_for(pt, width);
    let max_lines = capacity_lines(pt, height);
    let mut parts = Vec::new();
    let mut current = String::new();
    let mut line_width = 0.0;
    let mut lines = 1;
    for ch in text.chars() {
        if ch == '\n' {
            if lines >= max_lines && !current.is_empty() {
                parts.push(std::mem::take(&mut current));
                lines = 1;
            }
            current.push(ch);
            lines += 1;
            line_width = 0.0;
            continue;
        }
        if line_width + char_em(ch) > per_line {
            if lines >= max_lines && !current.is_empty() {
                parts.push(std::mem::take(&mut current));
                lines = 1;
            } else {
                lines += 1;
            }
            line_width = 0.0;
        }
        current.push(ch);
        line_width += char_em(ch);
    }
    if !current.is_empty() {
        parts.push(current);
    }
    parts
}

fn split_bullets(s: &Slide, pt: u32, width: f64, height: f64) -> Vec<Vec<String>> {
    let mut pages = Vec::new();
    let mut current: Vec<String> = Vec::new();
    for bullet in &s.bullets {
        let fragments = if fits(std::slice::from_ref(bullet), s.layout, pt, width, height) {
            vec![bullet.clone()]
        } else {
            split_long_bullet(bullet, pt, width, height)
        };
        for fragment in fragments {
            let mut candidate = current.clone();
            candidate.push(fragment.clone());
            if !current.is_empty() && !fits(&candidate, s.layout, pt, width, height) {
                pages.push(std::mem::take(&mut current));
            }
            current.push(fragment);
        }
    }
    if !current.is_empty() {
        pages.push(current);
    }
    if pages.is_empty() {
        pages.push(Vec::new());
    }
    pages
}

/// 对不能拆页的表格/图文/结构图组合给出阻断诊断。
fn check_combined(page: usize, s: &Slide, out: &mut PreflightReport) {
    if s.bullets.is_empty()
        || matches!(
            s.layout,
            Layout::Kpi | Layout::Chart | Layout::Cards | Layout::Quote
        )
        || splittable(s)
    {
        return;
    }
    if matches!(s.layout, Layout::Section | Layout::Closing) {
        out.diagnostics.push(format!(
            "第 {page} 页章节/结束版式不显示 bullets,请改用 notes"
        ));
        return;
    }
    let pt = BODY_MIN_PT;
    let text_height: f64 =
        s.bullets.iter().map(|b| lines_of(b, pt)).sum::<usize>() as f64 * pt as f64 / PT_PER_IN
            * LINE_SPACING;
    let mut used = text_height;
    if let Some(t) = &s.table {
        let rows = t.rows.len() + usize::from(!t.header.is_empty());
        let table_bottom = TABLE_Y_EMU as f64 / 914_400.0 + rows as f64 * 400_000.0 / 914_400.0;
        used += (table_bottom - CONTENT_TOP_IN).max(0.0) + 0.11;
    }
    if (s.image.is_some() || s.diagram.is_some()) && s.layout != Layout::ImageRight {
        used += 0.65; // 图片至少需要可见高度及与正文的间距
    }
    if used > body_height_in() {
        out.diagnostics.push(format!(
            "第 {page} 页不可拆的表格/图文/结构图组合超出正文容量,请拆页或精简要点"
        ));
    }
}

pub(super) fn run(slides: &[Slide], theme: &str) -> (Vec<Slide>, PreflightReport) {
    let mut report = PreflightReport::default();
    report.diagnostics.extend(check_theme(theme));
    let mut out = Vec::with_capacity(slides.len());
    for (i, s) in slides.iter().enumerate() {
        let page = i + 1;
        check_title(page, &s.title, &mut report);
        if let Some(t) = &s.table {
            check_table(page, t, &mut report);
        }
        if let Some(c) = &s.chart {
            check_chart(page, c, theme, &mut report);
        }
        check_combined(page, s, &mut report);
        if !splittable(s) || s.bullets.is_empty() {
            out.push(s.clone());
            continue;
        }
        let width = if s.layout == Layout::TwoCol {
            TWO_COL_W_IN
        } else {
            TEXT_W_IN
        };
        let height = body_height_in();
        match fit_pt(s, width, height) {
            Some(pt) => {
                if pt < s.body_pt {
                    report
                        .warnings
                        .push(format!("第 {page} 页要点偏多,正文字号自适应为 {pt}pt"));
                }
                let mut copy = s.clone();
                copy.body_pt = pt;
                out.push(copy);
            }
            None => {
                let chunks = split_bullets(s, BODY_MIN_PT, width, height);
                let extra = chunks.len().saturating_sub(1);
                if extra > 0 {
                    report.page_split.push((page, extra));
                    report.warnings.push(format!(
                        "第 {page} 页要点超出容量,已无损拆为 {} 页(正文字号 {BODY_MIN_PT}pt)",
                        chunks.len()
                    ));
                }
                for (k, chunk) in chunks.into_iter().enumerate() {
                    let mut copy = s.clone();
                    if k > 0 {
                        copy.title = format!("{}（续）", s.title);
                    }
                    copy.bullets = chunk;
                    copy.body_pt = BODY_MIN_PT;
                    out.push(copy);
                }
            }
        }
    }
    if out.len() + 1 > 61 {
        report.diagnostics.push(format!(
            "分页后共 {} 页(含封面),超过 61 页上限;请精简原稿",
            out.len() + 1
        ));
    }
    (out, report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mcp::builtin::media::chart::ChartStyle;
    use crate::mcp::builtin::media::slides_theme::{BODY_2COL_PT, BODY_PT};

    fn slide(title: &str, bullets: Vec<String>) -> Slide {
        Slide {
            title: title.into(),
            bullets,
            image: None,
            notes: None,
            layout: Layout::Bullets,
            table: None,
            kpis: Vec::new(),
            chart: None,
            chart_style: ChartStyle::Native,
            raster_chart: None,
            diagram: None,
            cards: Vec::new(),
            quote: None,
            formula_note: None,
            body_pt: BODY_PT,
        }
    }

    #[test]
    fn estimates_width_by_char_class() {
        assert_eq!(text_em("中文"), 2.0);
        assert!((text_em("abc") - 1.65).abs() < 1e-9);
        assert!((text_em("123") - 1.5).abs() < 1e-9);
        assert!(lines_of("短句", BODY_PT) >= 1);
    }

    #[test]
    fn splits_overflowing_bullets_without_losing_text() {
        let many: Vec<String> = (0..10)
            .map(|i| format!("要点{i}{}", "很长的说明文字".repeat(14)))
            .collect();
        let original = many.concat();
        let (out, report) = run(&[slide("超长页", many)], "corporate");
        assert!(out.len() > 1);
        assert_eq!(
            out.iter()
                .flat_map(|s| &s.bullets)
                .cloned()
                .collect::<String>(),
            original
        );
        assert!(!report.page_split.is_empty());
        assert!(report.diagnostics.is_empty());
    }

    #[test]
    fn one_long_bullet_continues_at_utf8_boundaries() {
        let text = format!("前缀🙂{}后缀", "长要点".repeat(700));
        let (out, report) = run(&[slide("长句", vec![text.clone()])], "corporate");
        assert!(out.len() > 1);
        assert_eq!(
            out.iter()
                .flat_map(|s| &s.bullets)
                .cloned()
                .collect::<String>(),
            text
        );
        assert!(report.diagnostics.is_empty());
    }

    #[test]
    fn two_col_and_image_right_use_real_capacity() {
        for layout in [Layout::TwoCol, Layout::ImageRight] {
            let mut s = slide("分栏", vec!["分栏内容".repeat(100); 3]);
            s.layout = layout;
            s.body_pt = if layout == Layout::TwoCol {
                BODY_2COL_PT
            } else {
                17
            };
            s.image = (layout == Layout::ImageRight).then(|| "qa.png".into());
            let original = s.bullets.concat();
            let (out, report) = run(&[s], "corporate");
            assert!(out.len() > 1);
            assert_eq!(
                out.iter()
                    .flat_map(|s| &s.bullets)
                    .cloned()
                    .collect::<String>(),
                original
            );
            assert!(report.diagnostics.is_empty());
        }
    }

    #[test]
    fn keeps_short_page_unchanged() {
        let (out, report) = run(&[slide("简短", vec!["一条要点".into()])], "corporate");
        assert_eq!(out.len(), 1);
        assert!(report.diagnostics.is_empty());
        assert!(report.warnings.is_empty());
    }
}
