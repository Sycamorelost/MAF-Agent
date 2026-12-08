//! OPC 内容类型与包级关系校验。
//!
//! - `CT-002` 包内每个 part 都必须被 `[Content_Types].xml` 的 `Default`(按扩展名)
//!   或 `Override`(按部件名)覆盖;漏掉时 Word 提示「内容有问题」而多数生成器不报错。
//! - `REL-002` 包级关系 `_rels/.rels` 必须存在,否则打开时找不到主文档。

use std::collections::{HashMap, HashSet};

use super::opc::{Violation, tags, text};

/// 校验内容类型覆盖与包级关系,违规写入 `out`。
pub(super) fn check(parts: &HashMap<String, Vec<u8>>, out: &mut Vec<Violation>) {
    if !parts.contains_key("_rels/.rels") {
        out.push(Violation {
            part: "package".into(),
            rule: "REL-002",
            message: "缺少包级关系部件 _rels/.rels(OPC 必需)".into(),
        });
    }
    // 缺 [Content_Types].xml 时 CT-001 已报告,这里不重复
    let Some(ct) = parts.get("[Content_Types].xml") else {
        return;
    };
    let mut defaults: HashSet<String> = HashSet::new();
    let mut overrides: HashSet<String> = HashSet::new();
    for (tag, attrs) in tags(text(ct)) {
        match tag.as_str() {
            "Default" => {
                if let Some(ext) = attrs.get("Extension") {
                    defaults.insert(ext.trim().to_ascii_lowercase());
                }
            }
            "Override" => {
                if let Some(name) = attrs.get("PartName") {
                    overrides.insert(name.trim().trim_start_matches('/').to_string());
                }
            }
            _ => {}
        }
    }
    let mut uncovered: Vec<&String> = parts
        .keys()
        .filter(|name| name.as_str() != "[Content_Types].xml")
        .filter(|name| !overrides.contains(name.as_str()))
        .filter(|name| !defaults.contains(&extension(name)))
        .collect();
    uncovered.sort();
    for name in uncovered {
        out.push(Violation {
            part: name.clone(),
            rule: "CT-002",
            message: "部件没有被 [Content_Types].xml 的 Default/Override 覆盖".into(),
        });
    }
}

/// 扩展名(小写);无扩展名的部件只能靠 `Override` 覆盖。
fn extension(name: &str) -> String {
    name.rsplit_once('.')
        .map(|(_, ext)| ext.to_ascii_lowercase())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use std::io::{Cursor, Read, Write};

    use super::*;

    fn package() -> Vec<u8> {
        let req = crate::fs::docgen::DocRequest {
            title: "校验".into(),
            body: "# 第一章\n\n正文。".into(),
            template: Some("thesis".into()),
            ..Default::default()
        };
        crate::fs::docgen::render(&req).unwrap()
    }

    fn unpack(bytes: &[u8]) -> HashMap<String, Vec<u8>> {
        let mut archive = zip::ZipArchive::new(Cursor::new(bytes.to_vec())).unwrap();
        let mut parts = HashMap::new();
        for i in 0..archive.len() {
            let mut f = archive.by_index(i).unwrap();
            if f.is_dir() {
                continue;
            }
            let name = f
                .name()
                .unwrap_or_default()
                .trim_start_matches('/')
                .to_string();
            let mut buf = Vec::new();
            f.read_to_end(&mut buf).unwrap();
            parts.insert(name, buf);
        }
        parts
    }

    fn repack(parts: HashMap<String, Vec<u8>>) -> Vec<u8> {
        let mut out = Cursor::new(Vec::new());
        let mut zw = zip::ZipWriter::new(&mut out);
        let opts = zip::write::SimpleFileOptions::default();
        for (name, data) in parts {
            zw.start_file(name, opts).unwrap();
            zw.write_all(&data).unwrap();
        }
        zw.finish().unwrap();
        out.into_inner()
    }

    fn violations(bytes: &[u8]) -> Vec<Violation> {
        super::super::validate_package(bytes)
    }

    #[test]
    fn generated_package_is_fully_covered() {
        let bytes = package();
        let found = violations(&bytes);
        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn flags_part_without_default_or_override() {
        let mut parts = unpack(&package());
        // `.bin` 既没有 Default 扩展名,也没有 Override 条目
        parts.insert("word/media/unlisted.bin".into(), vec![1, 2, 3]);
        let found = violations(&repack(parts));
        assert!(
            found
                .iter()
                .any(|v| v.rule == "CT-002" && v.part.ends_with("unlisted.bin")),
            "{found:?}"
        );
    }

    #[test]
    fn flags_missing_root_relationships() {
        let mut parts = unpack(&package());
        parts.remove("_rels/.rels");
        let found = violations(&repack(parts));
        assert!(found.iter().any(|v| v.rule == "REL-002"), "{found:?}");
    }
}
