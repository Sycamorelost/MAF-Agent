//! 影响面解析:模块说明符提取与路径解析(纯词法,不做语义分析)。

use std::path::{Path, PathBuf};

use super::walk::normalize;

pub(super) const TS_EXT: [&str; 4] = [".ts", ".tsx", ".js", ".jsx"];

/// 同名测试文件后缀(`a.ts` → `a.test.ts`)。
pub(super) fn test_suffixes() -> [&'static str; 4] {
    [".test.ts", ".test.tsx", ".test.js", ".test.jsx"]
}

/// 提取 TS/JS 的模块说明符(`from 'x'`、`import 'x'`、`require('x')`、`import('x')`)。
pub(super) fn ts_specifiers(src: &str) -> Vec<String> {
    let mut out = Vec::new();
    let bytes = src.as_bytes();
    let mut i = 0;
    while i + 6 < bytes.len() {
        let rest = &src[i..];
        let at = if rest.starts_with("from") {
            Some(i + 4)
        } else if rest.starts_with("require(") {
            Some(i + 8)
        } else if rest.starts_with("import(") || rest.starts_with("import ") {
            Some(i + 7)
        } else {
            None
        };
        let Some(mut j) = at else {
            i += 1;
            continue;
        };
        while j < bytes.len() && bytes[j].is_ascii_whitespace() {
            j += 1;
        }
        let quote = bytes.get(j).copied();
        if quote == Some(b'\'') || quote == Some(b'"') {
            let q = quote.unwrap();
            let start = j + 1;
            if let Some(end) = bytes[start..].iter().position(|b| *b == q) {
                if let Ok(spec) = std::str::from_utf8(&bytes[start..start + end])
                    && !spec.is_empty()
                {
                    out.push(spec.to_string());
                }
                i = start + end + 1;
                continue;
            }
        }
        i += 1;
    }
    out
}

/// Rust 依赖映射:把 `use crate::a::b` / `mod x;` 转成候选相对路径(不含扩展名)。
pub(super) fn rs_candidates(src: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in src.lines() {
        let line = line.trim();
        let body = if let Some(rest) = line.strip_prefix("pub ") {
            rest
        } else {
            line
        };
        if let Some(rest) = body.strip_prefix("mod ") {
            if let Some(name) = rest.split(';').next().map(str::trim)
                && !name.is_empty()
                && name.chars().all(|c| c.is_alphanumeric() || c == '_')
            {
                out.push(name.replace("::", "/"));
            }
            continue;
        }
        let Some(rest) = body.strip_prefix("use ") else {
            continue;
        };
        let path = rest.split(';').next().unwrap_or("").trim();
        let path = path.split('{').next().unwrap_or(path).trim();
        let segs: Vec<&str> = path
            .split("::")
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect();
        let Some(first) = segs.first() else { continue };
        // 只处理 crate 内引用;super/self 相对当前文件,交给候选回退(无法定位时忽略)
        if *first != "crate" && *first != "super" && *first != "self" {
            continue;
        }
        let rest: Vec<&str> = segs[1..].to_vec();
        if rest.is_empty() {
            continue;
        }
        // 去掉最后一段(可能是符号名),从长到短尝试
        for cut in (1..=rest.len()).rev() {
            out.push(rest[..cut].join("/"));
        }
    }
    out
}

pub(super) fn resolve_ts(from: &Path, spec: &str) -> Option<PathBuf> {
    if !spec.starts_with('.') {
        return None;
    }
    let base = normalize(&from.parent()?.join(spec));
    let mut candidates = vec![base.clone()];
    for ext in TS_EXT {
        candidates.push(PathBuf::from(format!("{}{ext}", base.display())));
    }
    for ext in TS_EXT {
        candidates.push(base.join(format!("index{ext}")));
    }
    candidates
        .into_iter()
        .find(|p| p.is_file())
        .map(|p| normalize(&p))
}

pub(super) fn resolve_rs(root: &Path, from: &Path, rel_path: &str) -> Option<PathBuf> {
    // 定位 crate 根:工作区下 `src/`;`mod x;` 相对当前文件目录
    let src_root = if root.join("src").is_dir() {
        root.join("src")
    } else {
        root.to_path_buf()
    };
    let dir = from.parent()?;
    let mut candidates = vec![
        src_root.join(format!("{rel_path}.rs")),
        src_root.join(rel_path).join("mod.rs"),
        dir.join(format!("{rel_path}.rs")),
        dir.join(rel_path).join("mod.rs"),
    ];
    if let Some(first) = rel_path.split('/').next() {
        candidates.push(dir.join(format!("{first}.rs")));
        candidates.push(dir.join(first).join("mod.rs"));
    }
    candidates
        .into_iter()
        .find(|p| p.is_file())
        .map(|p| normalize(&p))
}

pub(super) fn is_test(rel_path: &str) -> bool {
    rel_path.contains(".test.")
        || rel_path.contains(".spec.")
        || rel_path.ends_with("_tests.rs")
        || rel_path.ends_with("tests.rs")
        || rel_path.contains("/tests/")
}
