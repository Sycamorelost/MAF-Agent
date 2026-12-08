//! `slides_export` 参数解析:把工具入参转成 [`Deck`],超限显式报错而不丢内容。

use serde_json::Value;

#[path = "slides_parse_limits.rs"]
mod limits;
use limits::{check_len, parse_chart, parse_table};

use super::chart::{ChartSpec, ChartStyle};
use super::diagram::DiagramSpec;
use super::formula::{self, convert_text};
use super::slides::{Card, Deck, Kpi, Layout, MAX_KPIS, Quote, Slide};
use super::slides_templates::lookup as lookup_template;
use super::slides_theme::{BODY_2COL_PT, BODY_IMAGE_PT, BODY_PT, BODY_TABLE_PT};

const MAX_SLIDES: usize = 30;
const MAX_TITLE_CHARS: usize = 120;
const MAX_SLIDE_TITLE_CHARS: usize = 80;
const MAX_BULLETS: usize = 10;
const MAX_BULLET_CHARS: usize = 4000;
const MAX_CARD_TITLE_CHARS: usize = 28;
const MAX_CARD_TEXT_CHARS: usize = 120;
const MAX_KPI_VALUE_CHARS: usize = 16;
const MAX_KPI_LABEL_CHARS: usize = 28;
const MAX_QUOTE_CHARS: usize = 160;
const MAX_QUOTE_SOURCE_CHARS: usize = 60;
/// 单页最多 4 张;超出部分由预检自动续页,因此允许一次给到 2 页的量。
const MAX_CARDS: usize = 8;

pub(super) fn parse_args(args: &Value, session_id: Option<&str>) -> Result<Deck, String> {
    let title = text_of(args.get("title"));
    if title.is_empty() {
        return Err("title 不能为空".into());
    }
    check_len(&title, MAX_TITLE_CHARS, "演示文稿标题")?;
    let raw = args
        .get("slides")
        .and_then(Value::as_array)
        .ok_or("slides 必须是数组")?;
    if raw.is_empty() || raw.len() > MAX_SLIDES {
        return Err(format!("slides 数量需在 1..{MAX_SLIDES} 之间"));
    }
    let mut slides = Vec::with_capacity(raw.len());
    for (i, item) in raw.iter().enumerate() {
        let page = i + 1;
        // 公式先转可读文本,原始 TeX 收集进讲稿备注
        let mut raw_tex = Vec::new();
        let mut degraded = false;
        let (title_text, d) = convert_text(&text_of(item.get("title")), &mut raw_tex);
        degraded |= d;
        let st = title_text;
        if st.is_empty() {
            return Err(format!("第 {page} 页缺少 title"));
        }
        check_len(&st, MAX_SLIDE_TITLE_CHARS, &format!("第 {page} 页标题"))?;
        let mut bullets = Vec::new();
        if let Some(arr) = item.get("bullets").and_then(Value::as_array) {
            if arr.len() > MAX_BULLETS {
                return Err(format!("第 {page} 页 bullets 超过 {MAX_BULLETS} 条上限"));
            }
            for b in arr {
                let (text, d) = convert_text(&text_of(Some(b)), &mut raw_tex);
                degraded |= d;
                check_len(&text, MAX_BULLET_CHARS, &format!("第 {page} 页单条要点"))?;
                if !text.is_empty() {
                    bullets.push(text);
                }
            }
        }
        let explicit_layout = item
            .get("layout")
            .and_then(Value::as_str)
            .and_then(Layout::parse);
        let table = parse_table(item.get("table"), page, &mut raw_tex, &mut degraded)?;
        let mut kpis = Vec::new();
        if let Some(arr) = item.get("kpis").and_then(Value::as_array) {
            if arr.len() > MAX_KPIS {
                return Err(format!("第 {page} 页 kpis 超过 {MAX_KPIS} 个上限"));
            }
            for k in arr {
                let value = k.get("value").and_then(Value::as_str).unwrap_or("").trim();
                let label = k.get("label").and_then(Value::as_str).unwrap_or("").trim();
                if value.is_empty() {
                    return Err(format!("第 {page} 页 kpi.value 不能为空"));
                }
                check_len(
                    value,
                    MAX_KPI_VALUE_CHARS,
                    &format!("第 {page} 页 kpi.value"),
                )?;
                check_len(
                    label,
                    MAX_KPI_LABEL_CHARS,
                    &format!("第 {page} 页 kpi.label"),
                )?;
                kpis.push(Kpi {
                    value: value.into(),
                    label: label.into(),
                });
            }
        }
        let chart_style = ChartStyle::parse(item.get("chart_style").and_then(Value::as_str));
        let chart = item
            .get("chart")
            .map(|v| parse_chart(v, page))
            .transpose()?;
        // raster 模式严格校验,不截断/不丢弃
        let raster_chart = if chart_style == ChartStyle::Raster {
            if !matches!(explicit_layout, Some(Layout::Chart | Layout::Kpi)) {
                return Err(format!(
                    "第 {page} 页 chart_style=raster 需要 layout=chart 或 kpi"
                ));
            }
            let raw_chart = item
                .get("chart")
                .ok_or_else(|| format!("第 {page} 页 chart_style=raster 但缺少 chart 数据"))?;
            Some(
                ChartSpec::from_json(raw_chart)
                    .map_err(|e| format!("第 {page} 页图表数据无效:{e}"))?,
            )
        } else {
            None
        };
        let diagram = item
            .get("diagram")
            .map(|v| DiagramSpec::from_json(v).map_err(|e| format!("第 {page} 页结构图无效:{e}")))
            .transpose()?;
        let mut cards = Vec::new();
        if let Some(arr) = item.get("cards").and_then(Value::as_array) {
            if arr.len() > MAX_CARDS {
                return Err(format!("第 {page} 页 cards 超过 {MAX_CARDS} 张上限"));
            }
            for c in arr {
                let title = c.get("title").and_then(Value::as_str).unwrap_or("").trim();
                let text = c.get("text").and_then(Value::as_str).unwrap_or("").trim();
                check_len(
                    title,
                    MAX_CARD_TITLE_CHARS,
                    &format!("第 {page} 页卡片标题"),
                )?;
                check_len(text, MAX_CARD_TEXT_CHARS, &format!("第 {page} 页卡片正文"))?;
                if !title.is_empty() || !text.is_empty() {
                    cards.push(Card {
                        title: title.into(),
                        text: text.into(),
                    });
                }
            }
        }
        let quote = if let Some(q) = item.get("quote") {
            let (text, source) = if let Some(s) = q.as_str() {
                (s.trim(), "")
            } else {
                (
                    q.get("text").and_then(Value::as_str).unwrap_or("").trim(),
                    q.get("source").and_then(Value::as_str).unwrap_or("").trim(),
                )
            };
            if text.is_empty() {
                return Err(format!("第 {page} 页 quote.text 不能为空"));
            }
            check_len(text, MAX_QUOTE_CHARS, &format!("第 {page} 页引用原文"))?;
            check_len(
                source,
                MAX_QUOTE_SOURCE_CHARS,
                &format!("第 {page} 页引用出处"),
            )?;
            Some(Quote {
                text: text.into(),
                source: source.into(),
            })
        } else {
            None
        };
        let layout = match explicit_layout {
            Some(Layout::Table) if table.is_none() => {
                return Err(format!("第 {page} 页 layout=table 需要非空 table"));
            }
            Some(Layout::Cards) if cards.is_empty() => {
                return Err(format!("第 {page} 页 layout=cards 需要非空 cards"));
            }
            Some(Layout::Quote) if quote.is_none() => {
                return Err(format!("第 {page} 页 layout=quote 需要 quote 文本"));
            }
            Some(l) => l,
            None if !cards.is_empty() => Layout::Cards,
            None if quote.is_some() => Layout::Quote,
            None => Layout::Bullets,
        };
        if diagram.is_some() && !matches!(layout, Layout::Diagram | Layout::ImageRight) {
            return Err(format!(
                "第 {page} 页 diagram 需要 layout=diagram 或 image-right"
            ));
        }
        let body_pt = match layout {
            Layout::TwoCol => BODY_2COL_PT,
            Layout::ImageRight => BODY_IMAGE_PT,
            Layout::Table => BODY_TABLE_PT,
            _ => BODY_PT,
        };
        let formula_note = formula::Converted {
            text: String::new(),
            raw_tex,
            degraded,
        }
        .note();
        slides.push(Slide {
            title: st,
            bullets,
            image: args_opt(item, "image"),
            notes: args_opt(item, "notes"),
            layout,
            table,
            kpis,
            chart,
            chart_style,
            raster_chart,
            diagram,
            cards,
            quote,
            formula_note,
            body_pt,
        });
    }

    let root = crate::fs::paths::resolve_workspace_root(session_id)?;
    // 场景模板:未知 id 视为未指定,不影响出包
    let template = args
        .get("template")
        .and_then(Value::as_str)
        .and_then(lookup_template);
    // 主题:白名单内的预设名;未显式指定时用模板主题,再回退商务蓝灰
    let theme = {
        let t = text_of(args.get("theme"));
        let mut chosen = match t.as_str() {
            "modern" | "tech" | "vibrant" | "nature" | "dark" | "academic" | "ocean" | "sunset" => {
                t
            }
            _ => template
                .map(|tpl| tpl.theme.to_string())
                .unwrap_or_else(|| "corporate".to_string()),
        };
        // 版本化主题包:内联 JSON 或工作区内的 .json 文件
        if let Some(tp) = args
            .get("theme_pack")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            let raw = if tp.starts_with('{') {
                tp.to_string()
            } else {
                let p = crate::fs::paths::resolve(&root, tp, true)?;
                let meta =
                    std::fs::metadata(&p).map_err(|e| format!("读取 theme_pack 失败:{e}"))?;
                if meta.len() > 256 * 1024 {
                    return Err("theme_pack 文件超过 256KB 上限".into());
                }
                std::fs::read_to_string(&p).map_err(|e| format!("读取 theme_pack 失败:{e}"))?
            };
            chosen = super::slides_theme::install_pack(&raw)?;
        }
        chosen
    };
    let explicit = text_of(args.get("path"));
    let target = if explicit.is_empty() {
        let dir = root.join("outputs").join("slides");
        std::fs::create_dir_all(&dir).map_err(|e| format!("创建目录失败: {e}"))?;
        dir.join(format!("{}.pptx", slug_of(&title)))
    } else {
        let mut p = crate::fs::paths::resolve(&root, &explicit, false)?;
        if p.extension().is_none() {
            p.set_extension("pptx");
        }
        if let Some(dir) = p.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("创建目录失败: {e}"))?;
        }
        p
    };
    if let Some(t) = template {
        t.validate(args_opt(args, "subtitle").as_deref(), &slides)?;
    }
    let warnings = template.map(|t| t.warnings(&slides)).unwrap_or_default();
    Ok(Deck {
        title,
        subtitle: args_opt(args, "subtitle"),
        theme,
        root,
        target,
        slides,
        template,
        warnings,
        // 预检分页与诊断在渲染阶段填充;此处先置空,保证结构完整
        diagnostics: Vec::new(),
        page_split: Vec::new(),
    })
}

fn text_of(v: Option<&Value>) -> String {
    v.and_then(Value::as_str).unwrap_or("").trim().to_string()
}

/// 文件名片段:保留中英文与数字,其余折叠为 `-`。
fn slug_of(title: &str) -> String {
    let mut s = String::new();
    for ch in title.chars().take(40) {
        if ch.is_alphanumeric() || ch == '-' || ch == '_' {
            s.push(ch);
        } else if !s.ends_with('-') {
            s.push('-');
        }
    }
    let s = s.trim_matches('-').to_string();
    if s.is_empty() { "slides".into() } else { s }
}

fn args_opt(v: &Value, key: &str) -> Option<String> {
    v.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}
