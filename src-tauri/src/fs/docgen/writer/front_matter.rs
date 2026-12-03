//! 封面、页眉、页脚:与正文块渲染无关的装配逻辑。

use docx_rs::*;

use super::super::DocRequest;
use super::super::style::DocStyle;
use super::body::add_text_runs;
use super::metrics;

pub(super) fn add_cover(mut docx: Docx, req: &DocRequest, style: &DocStyle) -> Docx {
    // 用段前距推高标题,避免空段落堆叠
    docx = docx.add_paragraph(
        Paragraph::new()
            .line_spacing(LineSpacing::new().before(2200))
            .indent(Some(0), Some(SpecialIndentType::FirstLine(0)), None, None),
    );
    if !req.title.trim().is_empty() {
        docx = docx.add_paragraph(add_text_runs(
            Paragraph::new()
                .style("DocTitle")
                .align(AlignmentType::Center),
            &req.title,
            style,
        ));
    }
    if !req.subtitle.trim().is_empty() {
        docx = docx.add_paragraph(add_text_runs(
            Paragraph::new()
                .style("DocSubtitle")
                .align(AlignmentType::Center),
            &req.subtitle,
            style,
        ));
    }
    for (label, value) in req.meta.rows() {
        let text = format!("{label}：{value}");
        docx = docx.add_paragraph(add_text_runs(
            Paragraph::new()
                .style("MetaText")
                .align(AlignmentType::Center)
                .line_spacing(LineSpacing::new().before(160)),
            &text,
            style,
        ));
    }
    docx
}

pub(super) fn header_para(style: &DocStyle, title: &str) -> Paragraph {
    Paragraph::new()
        .style("Normal")
        .align(AlignmentType::Right)
        .indent(Some(0), Some(SpecialIndentType::FirstLine(0)), None, None)
        .add_run(
            Run::new()
                .add_text(title.trim())
                .size(18)
                .color("808080")
                .fonts(metrics::body_fonts(style)),
        )
}

/// 偶数页页眉:标题左对齐,与奇数页右对齐区分(配合 evenAndOddHeaders)。
pub(super) fn even_header_para(style: &DocStyle, title: &str) -> Paragraph {
    Paragraph::new()
        .style("Normal")
        .align(AlignmentType::Left)
        .indent(Some(0), Some(SpecialIndentType::FirstLine(0)), None, None)
        .add_run(
            Run::new()
                .add_text(title.trim())
                .size(18)
                .color("808080")
                .fonts(metrics::body_fonts(style)),
        )
}

pub(super) fn footer_para() -> Paragraph {
    Paragraph::new()
        .style("Normal")
        .align(AlignmentType::Center)
        .indent(Some(0), Some(SpecialIndentType::FirstLine(0)), None, None)
        .add_run(Run::new().add_text("第 ").size(18).color("808080"))
        .add_page_num(PageNum::new())
        .add_run(Run::new().add_text(" 页").size(18).color("808080"))
}

/// 正式公文版头、标题与主送机关;仅由 official_strict 装配调用。
pub(super) fn add_official_opening(mut docx: Docx, req: &DocRequest, style: &DocStyle) -> Docx {
    let meta = &req.meta;
    for (text, align) in [
        (meta.copy_number.trim().to_string(), AlignmentType::Left),
        (secrecy_line(meta), AlignmentType::Left),
        (meta.urgency.trim().to_string(), AlignmentType::Right),
    ] {
        if !text.is_empty() {
            docx = docx.add_paragraph(official_text(&text, style, align));
        }
    }
    if !meta.org.trim().is_empty() {
        docx = docx.add_paragraph(
            Paragraph::new()
                .style("Normal")
                .align(AlignmentType::Center)
                .indent(Some(0), Some(SpecialIndentType::FirstLine(0)), None, None)
                .line_spacing(LineSpacing::new().before(480).after(360))
                .add_run(
                    Run::new()
                        .add_text(meta.org.trim())
                        .fonts(metrics::heading_fonts(style))
                        .size(style.title_size)
                        .color("FF0000"),
                ),
        );
    }
    if !meta.document_number.trim().is_empty() {
        docx = docx.add_paragraph(official_text(
            meta.document_number.trim(),
            style,
            AlignmentType::Center,
        ));
    }
    if !meta.signer.trim().is_empty() {
        docx = docx.add_paragraph(official_text(
            &format!("签发人：{}", meta.signer.trim()),
            style,
            AlignmentType::Right,
        ));
    }
    let red_line = ParagraphBorder::new(ParagraphBorderPosition::Bottom)
        .val(BorderType::Single)
        .size(18)
        .space(1)
        .color("FF0000");
    docx = docx.add_paragraph(
        Paragraph::new()
            .line_spacing(LineSpacing::new().before(60).after(360))
            .set_borders(ParagraphBorders::with_empty().set(red_line)),
    );
    if !req.title.trim().is_empty() {
        docx = docx.add_paragraph(add_text_runs(
            Paragraph::new()
                .style("DocTitle")
                .align(AlignmentType::Center)
                .line_spacing(LineSpacing::new().after(360)),
            &req.title,
            style,
        ));
    }
    if !meta.recipient.trim().is_empty() {
        let recipient = meta.recipient.trim().trim_end_matches([':', '：']);
        docx = docx.add_paragraph(official_text(
            &format!("{recipient}："),
            style,
            AlignmentType::Left,
        ));
    }
    docx
}

/// 正文后的附件说明、署名、成文日期与附注。
pub(super) fn add_official_closing(mut docx: Docx, req: &DocRequest, style: &DocStyle) -> Docx {
    let meta = &req.meta;
    for (idx, attachment) in meta
        .attachments
        .iter()
        .map(String::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .enumerate()
    {
        let prefix = if idx == 0 { "附件：" } else { "　　　" };
        docx = docx.add_paragraph(official_text(
            &format!("{prefix}{}. {attachment}", idx + 1),
            style,
            AlignmentType::Left,
        ));
    }
    for value in [meta.org.trim(), meta.date.trim()] {
        if !value.is_empty() {
            // 右空二字,避免依赖不同 Word 版本的右缩进计算。
            docx = docx.add_paragraph(official_text(
                &format!("{value}　　"),
                style,
                AlignmentType::Right,
            ));
        }
    }
    if !meta.annotation.trim().is_empty() {
        let note = meta.annotation.trim();
        let note = if note.starts_with('（') && note.ends_with('）') {
            note.to_string()
        } else {
            format!("（{note}）")
        };
        docx = docx.add_paragraph(official_text(&note, style, AlignmentType::Left));
    }
    docx
}

pub(super) fn has_official_imprint(req: &DocRequest) -> bool {
    let meta = &req.meta;
    meta.cc.iter().any(|s| !s.trim().is_empty())
        || !meta.printed_by.trim().is_empty()
        || !meta.print_date.trim().is_empty()
}

/// 版记置于独立偶数页节;上下通栏线,四号仿宋。
pub(super) fn add_official_imprint(mut docx: Docx, req: &DocRequest, style: &DocStyle) -> Docx {
    let meta = &req.meta;
    let cc: Vec<&str> = meta
        .cc
        .iter()
        .map(String::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    if !cc.is_empty() {
        let top = ParagraphBorder::new(ParagraphBorderPosition::Top)
            .val(BorderType::Single)
            .size(8)
            .space(4)
            .color("000000");
        docx = docx.add_paragraph(
            official_text(
                &format!("抄送：{}", cc.join("、")),
                style,
                AlignmentType::Left,
            )
            .size(28)
            .set_borders(ParagraphBorders::with_empty().set(top)),
        );
    }
    let printed = match (meta.printed_by.trim(), meta.print_date.trim()) {
        ("", "") => String::new(),
        (by, "") => format!("{by}印发"),
        ("", date) => format!("{date}印发"),
        (by, date) => format!("{by}　　{date}印发"),
    };
    if !printed.is_empty() {
        let bottom = ParagraphBorder::new(ParagraphBorderPosition::Bottom)
            .val(BorderType::Single)
            .size(8)
            .space(4)
            .color("000000");
        docx = docx.add_paragraph(
            official_text(&printed, style, AlignmentType::Left)
                .size(28)
                .set_borders(ParagraphBorders::with_empty().set(bottom)),
        );
    }
    docx
}

/// 公文页码:四号宋体,`—1—`,奇数页居右、偶数页居左。
pub(super) fn official_footer_para(align: AlignmentType) -> Paragraph {
    fn formatted(run: Run) -> Run {
        run.fonts(
            RunFonts::new()
                .ascii("Times New Roman")
                .hi_ansi("Times New Roman")
                .east_asia("宋体"),
        )
        .size(28)
        .color("000000")
    }

    Paragraph::new()
        .style("Normal")
        .align(align)
        .indent(Some(0), Some(SpecialIndentType::FirstLine(0)), None, None)
        .add_run(formatted(Run::new().add_text("—")))
        .add_run(formatted(
            Run::new().add_field_char(FieldCharType::Begin, false),
        ))
        .add_run(formatted(
            Run::new().add_instr_text(InstrText::Unsupported(" PAGE ".into())),
        ))
        .add_run(formatted(
            Run::new().add_field_char(FieldCharType::Separate, false),
        ))
        .add_run(formatted(Run::new().add_text("1")))
        .add_run(formatted(
            Run::new().add_field_char(FieldCharType::End, false),
        ))
        .add_run(formatted(Run::new().add_text("—")))
}

fn secrecy_line(meta: &super::super::DocMeta) -> String {
    match (meta.classification.trim(), meta.secrecy_period.trim()) {
        ("", "") => String::new(),
        (level, "") => level.to_string(),
        ("", period) => period.to_string(),
        (level, period) => format!("{level}★{period}"),
    }
}

fn official_text(text: &str, style: &DocStyle, align: AlignmentType) -> Paragraph {
    Paragraph::new()
        .style("Normal")
        .align(align)
        .indent(Some(0), Some(SpecialIndentType::FirstLine(0)), None, None)
        .line_spacing(metrics::body_line_spacing(style))
        .add_run(Run::new().add_text(text))
        .size(style.body_size)
        .fonts(metrics::body_fonts(style))
}
