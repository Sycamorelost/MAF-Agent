//! N3:变更影响面与定向验证。
//!
//! 解析 TS/JS 的 `import` / `require` 与 Rust 的 `use` / `mod`,建立
//! 「文件 → 被依赖文件」一张表,一跳反向推导受影响文件与建议测试。
//! 只做一次目录扫描(上限 2 万文件),解析失败不阻塞:整体结论降级为 low。

use std::collections::BTreeSet;
use std::path::{Component, Path, PathBuf};

/// 扫描文件上限;超过即视为可能不完整(confidence=low)。
const MAX_FILES: usize = 20_000;
const SKIP_DIRS: [&str; 8] = [
    ".git",
    "target",
    "node_modules",
    "dist",
    "build",
    ".next",
    "coverage",
    "out",
];
const TS_EXT: [&str; 4] = [".ts", ".tsx", ".js", ".jsx"];

#[derive(serde::Serialize)]
pub struct Impact {
    /// 本次变更文件(工作区相对路径,`/` 分隔)
    pub changed: Vec<String>,
    /// 一跳反向依赖
    pub dependents: Vec<Dependent>,
    /// 建议运行的测试文件
    pub tests: Vec<String>,
    /// high: 全部解析成功;medium: 有变更文件未纳入扫描;low: 扫描截断
    pub confidence: &'static str,
    /// 扫描到的源文件数
    pub scanned: usize,
}

#[derive(serde::Serialize)]
pub struct Dependent {
    pub path: String,
    /// 它依赖了哪些变更文件
    pub via: Vec<String>,
}

fn is_source(path: &Path) -> bool {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    TS_EXT.contains(&format!(".{ext}").as_str()) || ext == "rs"
}

/// 词法归一:去掉 `.` 与可消的 `..`(不做磁盘解析,避免 Windows `\\?\` 前缀破坏前缀比较)。
fn normalize(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

fn rel(root: &Path, path: &Path) -> String {
    let root = normalize(root);
    let path = normalize(path);
    path.strip_prefix(&root)
        .unwrap_or(&path)
        .to_string_lossy()
        .replace('\\', "/")
}

/// 收集源文件(跳过依赖 / 构建目录),返回绝对路径列表与是否被截断。
fn walk_sources(root: &Path) -> (Vec<PathBuf>, bool) {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    let mut truncated = false;
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            if path.is_dir() {
                if SKIP_DIRS.contains(&name.as_str()) || name.starts_with('.') {
                    continue;
                }
                stack.push(path);
            } else if is_source(&path) {
                if out.len() >= MAX_FILES {
                    truncated = true;
                    return (out, truncated);
                }
                out.push(path);
            }
        }
    }
    (out, truncated)
}

/// 提取 TS/JS 的模块说明符(`from 'x'`、`import 'x'`、`require('x')`、`import('x')`)。
fn ts_specifiers(src: &str) -> Vec<String> {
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
fn rs_candidates(src: &str) -> Vec<String> {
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

fn resolve_ts(_root: &Path, from: &Path, spec: &str) -> Option<PathBuf> {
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

fn resolve_rs(root: &Path, from: &Path, rel_path: &str) -> Option<PathBuf> {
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

fn is_test(rel_path: &str) -> bool {
    rel_path.contains(".test.")
        || rel_path.contains(".spec.")
        || rel_path.ends_with("_tests.rs")
        || rel_path.ends_with("tests.rs")
        || rel_path.contains("/tests/")
}

/// 分析变更文件的一跳影响面。`paths` 支持工作区相对或绝对路径。
pub fn analyze(input: &[String], session_id: Option<&str>) -> Result<Impact, String> {
    let root = crate::fs::paths::resolve_workspace_root(session_id)?;
    analyze_at(&root, input)
}

/// 指定工作区根的分析入口(测试与内部复用)。
pub(crate) fn analyze_at(root: &Path, input: &[String]) -> Result<Impact, String> {
    if input.is_empty() {
        return Err("缺少 paths(至少一个变更文件)".into());
    }
    let (files, truncated) = walk_sources(root);
    let mut changed_abs: BTreeSet<PathBuf> = BTreeSet::new();
    let mut changed_rel = Vec::new();
    let mut unresolved = false;
    for raw in input {
        let p = PathBuf::from(raw);
        let abs = normalize(&if p.is_absolute() { p } else { root.join(p) });
        if abs.is_file() && abs.starts_with(root) {
            changed_abs.insert(abs.clone());
            changed_rel.push(rel(root, &abs));
        } else {
            unresolved = true;
            changed_rel.push(raw.replace('\\', "/"));
        }
    }
    let mut dependents: Vec<Dependent> = Vec::new();
    let mut tests: BTreeSet<String> = changed_rel.iter().filter(|p| is_test(p)).cloned().collect();
    let mut known: BTreeSet<PathBuf> = BTreeSet::new();
    for f in &files {
        known.insert(f.clone());
        let Ok(text) = std::fs::read_to_string(f) else {
            continue;
        };
        let is_rs = f.extension().and_then(|e| e.to_str()) == Some("rs");
        let deps: Vec<PathBuf> = if is_rs {
            rs_candidates(&text)
                .iter()
                .filter_map(|c| resolve_rs(root, f, c))
                .collect()
        } else {
            ts_specifiers(&text)
                .iter()
                .filter_map(|s| resolve_ts(root, f, s))
                .collect()
        };
        let mut via: Vec<String> = Vec::new();
        for d in deps {
            if changed_abs.contains(&d) {
                via.push(rel(root, &d));
            }
        }
        if !via.is_empty() {
            via.sort();
            via.dedup();
            let path = rel(root, f);
            if is_test(&path) {
                tests.insert(path.clone());
            }
            dependents.push(Dependent { path, via });
        }
    }
    // 变更文件本身若不在扫描结果里(被忽略目录 / 不存在),置信度降级
    if changed_abs.iter().any(|p| !known.contains(p)) {
        unresolved = true;
    }
    // 同名同目录测试文件(如 a.ts → a.test.ts)一并建议运行
    for c in &changed_rel {
        let stem = c.rsplit_once('.').map(|(s, _)| s).unwrap_or(c);
        for ext in TS_EXT {
            let cand = format!("{stem}.test{ext}");
            if root.join(&cand).is_file() {
                tests.insert(cand);
            }
        }
        let cand = format!("{stem}_tests.rs");
        if root.join(&cand).is_file() {
            tests.insert(cand);
        }
    }
    dependents.sort_by(|a, b| a.path.cmp(&b.path));
    let confidence = if truncated {
        "low"
    } else if unresolved {
        "medium"
    } else {
        "high"
    };
    Ok(Impact {
        changed: changed_rel,
        dependents,
        tests: tests.into_iter().collect(),
        confidence,
        scanned: files.len(),
    })
}

#[cfg(test)]
#[path = "impact_tests.rs"]
mod tests;
