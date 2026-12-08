//! `.pptx` 的内容类型覆盖与包级关系校验(OPC 必需项)。
//!
//! `[Content_Types].xml` 必须用 `Default`(按扩展名)或 `Override`(按部件名)覆盖
//! 包内每个部件,`_rels/.rels` 必须存在;两者缺失都会让 PowerPoint 判定为损坏。

use std::collections::{HashMap, HashSet};

use roxmltree::Document;

/// `names` 是 zip 条目名,`docs` 是已读取的文本部件;违规写入 `errors`。
pub(super) fn check(docs: &HashMap<String, String>, names: &[String], errors: &mut Vec<String>) {
    if !names.iter().any(|n| n == "_rels/.rels") {
        errors.push("缺少包级关系部件 _rels/.rels".into());
    }
    // 缺 [Content_Types].xml 已由调用方报告;XML 不良构也在那里报告
    let Some(xml) = docs.get("[Content_Types].xml") else {
        return;
    };
    let Ok(doc) = Document::parse(xml) else {
        return;
    };
    let mut defaults: HashSet<String> = HashSet::new();
    let mut overrides: HashSet<String> = HashSet::new();
    for node in doc
        .descendants()
        .filter(|n| matches!(n.tag_name().name(), "Default" | "Override"))
    {
        if node.tag_name().name() == "Default" {
            if let Some(ext) = node.attribute("Extension") {
                defaults.insert(ext.trim().to_ascii_lowercase());
            }
        } else if let Some(name) = node.attribute("PartName") {
            overrides.insert(name.trim().trim_start_matches('/').to_string());
        }
    }
    let mut uncovered: Vec<&String> = names
        .iter()
        .filter(|n| n.as_str() != "[Content_Types].xml" && !n.ends_with('/'))
        .filter(|n| !overrides.contains(n.as_str()))
        .filter(|n| !defaults.contains(&extension(n)))
        .collect();
    uncovered.sort();
    for name in uncovered {
        errors.push(format!(
            "{name} 没有被 [Content_Types].xml 的 Default/Override 覆盖"
        ));
    }
}

/// 扩展名(小写);无扩展名的部件只能靠 `Override` 覆盖。
fn extension(name: &str) -> String {
    name.rsplit_once('.')
        .map(|(_, ext)| ext.to_ascii_lowercase())
        .unwrap_or_default()
}
