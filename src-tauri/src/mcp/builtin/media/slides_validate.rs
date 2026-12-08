//! 生成后的 .pptx 包校验:解包、结构、可见内容与画布边界自检。
//!
//! 校验项:`[Content_Types].xml` 存在、所有 XML 良构、presentation.xml 的
//! slide 引用数与文件数一致、各 relationship 目标存在,以及 slide 尺寸和可见元素边界。

use std::collections::HashMap;
use std::io::{Cursor, Read};

use roxmltree::{Document, Node};
use zip::ZipArchive;

#[path = "slides_validate_content.rs"]
mod content;

const NS_P: &str = "http://schemas.openxmlformats.org/presentationml/2006/main";
const NS_A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const NS_R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const NS_C: &str = "http://schemas.openxmlformats.org/drawingml/2006/chart";
const NS_M: &str = "http://schemas.openxmlformats.org/officeDocument/2006/math";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct PptxValidation {
    pub slide_count: usize,
}

/// 校验 .pptx 字节;成功返回实际页数,失败返回可定位错误列表。
pub(super) fn validate_pptx(bytes: &[u8]) -> Result<PptxValidation, Vec<String>> {
    let mut errors = Vec::new();
    let mut archive = match ZipArchive::new(Cursor::new(bytes)) {
        Ok(a) => a,
        Err(e) => return Err(vec![format!("无法解包 .pptx(可能是损坏的 zip):{e}")]),
    };
    let names = collect_names(&mut archive, &mut errors);
    for required in ["[Content_Types].xml", "ppt/presentation.xml"] {
        if !names.iter().any(|n| n == required) {
            errors.push(format!("缺少必需部件:{required}"));
        }
    }

    let mut docs: HashMap<String, String> = HashMap::new();
    for name in &names {
        if !(name.ends_with(".xml") || name.ends_with(".rels")) {
            continue;
        }
        let Some(text) = read_entry(&mut archive, name, &mut errors) else {
            continue;
        };
        if let Err(e) = Document::parse(&text) {
            let pos = e.pos();
            errors.push(format!(
                "{name} 第 {} 行第 {} 列 XML 不良构:{e}",
                pos.row, pos.col
            ));
        }
        docs.insert(name.clone(), text);
    }

    let slide_files: Vec<&String> = names.iter().filter(|n| is_slide_part(n)).collect();
    let size = check_presentation(&docs, &slide_files, &mut errors);
    content::check(&docs, &names, &mut errors);
    check_relationships(&docs, &names, &mut errors);
    check_slides(&docs, &slide_files, size, &mut errors);
    for (name, xml) in docs
        .iter()
        .filter(|(n, _)| n.starts_with("ppt/charts/chart") && n.ends_with(".xml"))
    {
        errors.extend(
            super::slides::chart_xml::validate(xml)
                .into_iter()
                .map(|e| format!("{name}:{e}")),
        );
    }

    if errors.is_empty() {
        Ok(PptxValidation {
            slide_count: slide_files.len(),
        })
    } else {
        Err(errors)
    }
}

fn collect_names<R: Read + std::io::Seek>(
    archive: &mut ZipArchive<R>,
    errors: &mut Vec<String>,
) -> Vec<String> {
    let mut out = Vec::new();
    for item in archive.file_names() {
        match item {
            Ok(n) => out.push(n.to_string()),
            Err(e) => errors.push(format!("zip 目录损坏:{e}")),
        }
    }
    out
}

fn read_entry<R: Read + std::io::Seek>(
    archive: &mut ZipArchive<R>,
    name: &str,
    errors: &mut Vec<String>,
) -> Option<String> {
    let mut f = match archive.by_name(name) {
        Ok(f) => f,
        Err(e) => {
            errors.push(format!("无法读取 {name}:{e}"));
            return None;
        }
    };
    let mut buf = String::new();
    if let Err(e) = f.read_to_string(&mut buf) {
        errors.push(format!("{name} 不是有效 UTF-8 文本:{e}"));
        return None;
    }
    Some(buf)
}

fn is_slide_part(name: &str) -> bool {
    name.starts_with("ppt/slides/slide") && name.ends_with(".xml") && !name.contains("/_rels/")
}

/// 返回有效画布尺寸;结构或尺寸错误均进入统一错误列表。
fn check_presentation(
    docs: &HashMap<String, String>,
    slide_files: &[&String],
    errors: &mut Vec<String>,
) -> Option<(i64, i64)> {
    let xml = docs.get("ppt/presentation.xml")?;
    let doc = match Document::parse(xml) {
        Ok(d) => d,
        Err(_) => return None,
    };
    let ids: Vec<String> = doc
        .descendants()
        .filter(|n| n.has_tag_name((NS_P, "sldId")))
        .filter_map(|n| n.attribute((NS_R, "id")).map(str::to_string))
        .collect();
    if ids.len() != slide_files.len() {
        errors.push(format!(
            "ppt/presentation.xml 引用 {} 张幻灯片,但 ppt/slides 下有 {} 个文件",
            ids.len(),
            slide_files.len()
        ));
    }
    let rel_ids = relationship_ids(docs.get("ppt/_rels/presentation.xml.rels"));
    for (i, rid) in ids.iter().enumerate() {
        if !rel_ids.contains(rid) {
            errors.push(format!(
                "ppt/presentation.xml 第 {} 个 sldId 的 r:id={rid} 在 relationships 中不存在",
                i + 1
            ));
        }
    }
    let Some(size) = doc.descendants().find(|n| n.has_tag_name((NS_P, "sldSz"))) else {
        errors.push("ppt/presentation.xml 缺少 p:sldSz 幻灯片尺寸".into());
        return None;
    };
    let parse = |key: &str| {
        size.attribute(key)
            .and_then(|v| v.parse::<i64>().ok())
            .filter(|v| *v > 0)
    };
    match (parse("cx"), parse("cy")) {
        (Some(cx), Some(cy)) => Some((cx, cy)),
        _ => {
            errors.push("ppt/presentation.xml 的幻灯片 cx/cy 必须是正整数".into());
            None
        }
    }
}

fn relationship_ids(rels: Option<&String>) -> Vec<String> {
    let Some(xml) = rels else {
        return Vec::new();
    };
    let Ok(doc) = Document::parse(xml) else {
        return Vec::new();
    };
    doc.descendants()
        .filter(|n| n.tag_name().name() == "Relationship")
        .filter_map(|n| n.attribute("Id").map(str::to_string))
        .collect()
}

/// 所有 .rels 中非外链的 Target 必须能在包内找到。
fn check_relationships(docs: &HashMap<String, String>, names: &[String], errors: &mut Vec<String>) {
    for (name, xml) in docs.iter() {
        if !name.ends_with(".rels") {
            continue;
        }
        let Ok(doc) = Document::parse(xml) else {
            continue;
        };
        let base = rels_base_dir(name);
        for rel in doc
            .descendants()
            .filter(|n| n.tag_name().name() == "Relationship")
        {
            if rel.attribute("TargetMode") == Some("External") {
                continue;
            }
            let Some(target) = rel.attribute("Target") else {
                errors.push(format!("{name} 存在缺少 Target 的 Relationship"));
                continue;
            };
            if target.starts_with('#') || target.is_empty() {
                continue;
            }
            let resolved = resolve_target(&base, target);
            if !names.iter().any(|n| n == &resolved) {
                errors.push(format!(
                    "{name} 的关系目标不存在:{target}(解析为 {resolved})"
                ));
            }
        }
    }
}

fn check_slides(
    docs: &HashMap<String, String>,
    slide_files: &[&String],
    size: Option<(i64, i64)>,
    errors: &mut Vec<String>,
) {
    for name in slide_files {
        let Some(xml) = docs.get(*name) else {
            continue;
        };
        let Ok(doc) = Document::parse(xml) else {
            continue;
        };
        let Some(tree) = doc.descendants().find(|n| n.has_tag_name((NS_P, "spTree"))) else {
            errors.push(format!("{name} 缺少 p:spTree"));
            continue;
        };
        let mut visible = false;
        for node in tree.descendants().filter(|n| {
            n.is_element()
                && n.tag_name().namespace() == Some(NS_P)
                && matches!(n.tag_name().name(), "sp" | "pic" | "graphicFrame" | "cxnSp")
        }) {
            let kind = node.tag_name().name();
            let hidden = node
                .descendants()
                .find(|n| n.has_tag_name((NS_P, "cNvPr")))
                .and_then(|n| n.attribute("hidden"))
                .is_some_and(|v| v == "1" || v.eq_ignore_ascii_case("true"));
            let bounds = explicit_bounds(node);
            match (size, bounds) {
                (_, None) => errors.push(format!("{name} 的 {kind} 缺少显式 xfrm 边界")),
                (Some((w, h)), Some(b)) => check_bounds(name, kind, b, w, h, errors),
                (None, Some(_)) => {}
            }
            if !hidden && bounds.is_some_and(|b| b.2 > 0 && b.3 > 0) && visible_node(node) {
                visible = true;
            }
        }
        if !visible {
            errors.push(format!("{name} 没有可见文本、图片、图表或非空形状"));
        }
    }
}

/// (x, y, cx, cy);只读本元素直接持有的 transform,避免误取子元素。
fn explicit_bounds(node: Node<'_, '_>) -> Option<(i64, i64, i64, i64)> {
    let xfrm = node.children().find_map(|child| {
        if child.has_tag_name((NS_P, "xfrm")) {
            return Some(child);
        }
        if child.has_tag_name((NS_P, "spPr")) {
            return child.children().find(|n| n.has_tag_name((NS_A, "xfrm")));
        }
        None
    })?;
    let off = xfrm.children().find(|n| n.has_tag_name((NS_A, "off")))?;
    let ext = xfrm.children().find(|n| n.has_tag_name((NS_A, "ext")))?;
    Some((
        off.attribute("x")?.parse().ok()?,
        off.attribute("y")?.parse().ok()?,
        ext.attribute("cx")?.parse().ok()?,
        ext.attribute("cy")?.parse().ok()?,
    ))
}

fn check_bounds(
    name: &str,
    kind: &str,
    b: (i64, i64, i64, i64),
    width: i64,
    height: i64,
    errors: &mut Vec<String>,
) {
    let (x, y, cx, cy) = b;
    if x < 0 || y < 0 || cx < 0 || cy < 0 {
        errors.push(format!(
            "{name} 的 {kind} 含负数坐标或尺寸:({x},{y},{cx},{cy})"
        ));
        return;
    }
    let right = x.checked_add(cx);
    let bottom = y.checked_add(cy);
    if right.is_none_or(|v| v > width) || bottom.is_none_or(|v| v > height) {
        errors.push(format!(
            "{name} 的 {kind} 越出幻灯片边界:[{x},{y},{cx},{cy}] > [{width},{height}]"
        ));
    }
}

fn visible_node(node: Node<'_, '_>) -> bool {
    let has_text = node
        .descendants()
        .filter(|n| n.has_tag_name((NS_A, "t")) || n.has_tag_name((NS_M, "t")))
        .filter_map(|n| n.text())
        .any(|t| !t.trim().is_empty());
    if has_text {
        return true;
    }
    match node.tag_name().name() {
        "pic" => node.descendants().any(|n| {
            n.has_tag_name((NS_A, "blip"))
                && (n.attribute((NS_R, "embed")).is_some() || n.attribute((NS_R, "link")).is_some())
        }),
        "graphicFrame" => node
            .descendants()
            .any(|n| n.has_tag_name((NS_C, "chart")) || n.has_tag_name((NS_A, "tbl"))),
        "sp" | "cxnSp" => node.children().any(|n| {
            n.has_tag_name((NS_P, "spPr"))
                && n.children().any(|p| {
                    p.has_tag_name((NS_A, "solidFill"))
                        || p.has_tag_name((NS_A, "gradFill"))
                        || p.has_tag_name((NS_A, "pattFill"))
                        || p.has_tag_name((NS_A, "blipFill"))
                        || (p.has_tag_name((NS_A, "ln"))
                            && p.children().any(|c| !c.has_tag_name((NS_A, "noFill"))))
                })
        }),
        _ => false,
    }
}

fn rels_base_dir(rels_name: &str) -> String {
    match rels_name.rfind("/_rels/") {
        Some(pos) => rels_name[..pos].to_string(),
        None => String::new(),
    }
}

fn resolve_target(base: &str, target: &str) -> String {
    if let Some(stripped) = target.strip_prefix('/') {
        return stripped.to_string();
    }
    let mut parts: Vec<&str> = base.split('/').filter(|s| !s.is_empty()).collect();
    for seg in target.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            s => parts.push(s),
        }
    }
    parts.join("/")
}

#[cfg(test)]
#[path = "slides_validate_tests.rs"]
mod tests;
