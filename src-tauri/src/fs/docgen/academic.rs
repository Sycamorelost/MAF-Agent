use serde_json::Value;

use super::citations::CitationStyle;

/// 学术 profile 只改变引用与质量检查，不覆盖中文字体或版式。
pub fn enabled(req: &super::DocRequest) -> bool {
    if req.strict_academic || req.effective_template().id == "nature-article" {
        return true;
    }
    req.doc_kind.as_deref().is_some_and(|kind| {
        matches!(
            kind.trim().to_ascii_lowercase().as_str(),
            "article" | "experiment-report"
        )
    })
}

pub fn citation_style(req: &super::DocRequest) -> CitationStyle {
    match req.citation_style {
        CitationStyle::Auto if enabled(req) => CitationStyle::Nature,
        CitationStyle::Auto => CitationStyle::Gb7714,
        explicit => explicit,
    }
}

pub fn apply_args(req: &mut super::DocRequest, args: &Value) -> Result<(), String> {
    if let Some(kind) = args.get("doc_kind").and_then(Value::as_str) {
        let normalized = kind.trim().to_ascii_lowercase();
        if !matches!(
            normalized.as_str(),
            "article"
                | "experiment-report"
                | "modeling"
                | "official"
                | "business"
                | "manual"
                | "book"
                | "novel"
                | "drama"
                | "essay"
                | "general"
        ) {
            return Err(format!(
                "doc_kind 不支持 `{kind}`，可选 article / experiment-report / modeling / official / business / manual / book / novel / drama / essay / general"
            ));
        }
        req.doc_kind = Some(normalized);
    }
    req.citation_style = CitationStyle::parse(args.get("citation_style").and_then(Value::as_str))?;
    req.strict_academic = args
        .get("strict_academic")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    if let Some(value) = args.get("references") {
        req.references = serde_json::from_value(value.clone())
            .map_err(|e| format!("references 必须是 CSL-JSON 数组:{e}"))?;
    }
    if let Some(source) = args.get("bibtex").and_then(Value::as_str) {
        req.references
            .extend(super::citations::parse_bibtex(source)?);
    }
    if args.get("dois").is_some() {
        return Err("dois 尚未经过异步元数据解析".into());
    }
    Ok(())
}

/// 在进入同步 DOCX 渲染前解析 DOI,结果仍归并为同一 references 数组。
pub async fn expand_doi_args(args: &mut Value) -> Result<(), String> {
    let Some(value) = args.get("dois").cloned() else {
        return Ok(());
    };
    let dois: Vec<String> =
        serde_json::from_value(value).map_err(|e| format!("dois 必须是 DOI 字符串数组:{e}"))?;
    if args.get("references").is_some_and(|v| !v.is_array()) {
        return Err("references 必须是 CSL-JSON 数组".into());
    }
    let items = super::citations::fetch_dois(&dois).await?;
    let object = args.as_object_mut().ok_or("工具参数必须是对象")?;
    object.remove("dois");
    let references = object
        .entry("references")
        .or_insert_with(|| Value::Array(Vec::new()))
        .as_array_mut()
        .ok_or("references 必须是 CSL-JSON 数组")?;
    for item in items {
        references
            .push(serde_json::to_value(item).map_err(|e| format!("DOI 元数据序列化失败:{e}"))?);
    }
    Ok(())
}

/// Nature 结构、篇幅与图表的非阻断提示。中文摘要以字计数，英文以词计数。
pub fn warnings(req: &super::DocRequest, blocks: &[super::markdown::Block]) -> Vec<String> {
    use super::markdown::Block;
    if !enabled(req) {
        return Vec::new();
    }
    let mut out = Vec::new();
    let nature = req.effective_template().id == "nature-article" || req.strict_academic;
    let mut methods = false;
    let mut in_methods = false;
    let mut figure_count = 0usize;
    let mut reference_count = 0usize;
    for block in blocks {
        match block {
            Block::Abstract(text) if words(text) > 200 => out.push(format!(
                "摘要为 {} 词/字，超过 Nature 建议的 200 词上限，请压缩为背景、方法、主要结论与意义",
                words(text)
            )),
            Block::Heading { text, .. } => {
                let plain = text.trim_start_matches(|c: char| c.is_ascii_digit() || matches!(c, '.' | ' '));
                if plain.chars().count() > 40 {
                    out.push(format!("小标题 `{text}` 超过 40 个字符，建议精简"));
                }
                let normalized = plain.trim().to_ascii_lowercase();
                in_methods = matches!(normalized.as_str(), "methods" | "method" | "方法" | "研究方法" | "材料与方法" | "materials and methods");
                methods |= in_methods;
            }
            Block::Caption(text) if super::markdown::caption_kind(text) == Some(super::markdown::CaptionKind::Figure) => {
                figure_count += 1;
                if words(text) >= 300 {
                    out.push(format!("图注 `{}` 为 {} 词/字，应少于 300 词，并说明误差棒与统计方法", preview(text), words(text)));
                }
            }
            Block::Image { .. } | Block::Table { .. } if in_methods => out.push(
                "Methods 中不应放置图或表，请将展示项移至正文结果或 Extended Data".into(),
            ),
            Block::Reference(_) => reference_count += 1,
            _ => {}
        }
    }
    if nature && !methods {
        out.push("Nature 稿件建议补充 Methods 小节，并使用简短小标题组织实验细节".into());
    }
    if figure_count > 0 {
        out.push("图件交付尺寸请使用单栏 90 mm 或双栏 180 mm，页面最大深度 170 mm；图注先写总标题，再逐面板说明".into());
    }
    if reference_count > 50 {
        out.push(format!("参考文献共 {reference_count} 条，超过 Nature 正文建议的 50 条，请优先保留直接支撑结论的文献"));
    }
    out
}

fn words(text: &str) -> usize {
    let mut count = 0usize;
    let mut in_word = false;
    for c in text.chars() {
        if matches!(c as u32, 0x3400..=0x4DBF | 0x4E00..=0x9FFF) {
            count += 1;
            in_word = false;
        } else if c.is_alphanumeric() {
            if !in_word {
                count += 1;
            }
            in_word = true;
        } else {
            in_word = false;
        }
    }
    count
}

fn preview(text: &str) -> String {
    text.chars().take(24).collect()
}
