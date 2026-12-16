//! N3/P7:变更影响面与定向验证。
//!
//! 解析 TS/JS 的 `import` / `require` 与 Rust 的 `use` / `mod`,建立「被依赖文件 → 依赖方」
//! 反向图,从变更文件出发做有界 BFS:直接依赖标 `depth=1`,间接依赖标 `depth=2+`。
//! 只做一次目录扫描(上限 2 万文件);解析失败不阻塞,未纳入扫描的变更文件单独列出并降级置信度。

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

mod parse;
#[cfg(test)]
#[path = "tests.rs"]
mod tests;
mod walk;

use parse::{is_test, resolve_rs, resolve_ts, rs_candidates, test_suffixes, ts_specifiers};
use walk::{normalize, rel, walk_sources};

/// 默认跳数:直接 + 一跳间接。
pub const DEFAULT_DEPTH: u8 = 2;
/// 跳数上限:再深就接近「整个仓库都受影响」,对定向验证没有帮助。
pub const MAX_DEPTH: u8 = 3;

#[derive(serde::Serialize)]
pub struct Impact {
    /// 本次变更文件(工作区相对路径,`/` 分隔)
    pub changed: Vec<String>,
    /// 反向依赖(按路径排序,`depth` 区分直接/间接)
    pub dependents: Vec<Dependent>,
    /// 建议运行的测试文件(变更文件自身测试优先,其次按跳数)
    pub tests: Vec<String>,
    /// high: 全部解析成功;medium: 有变更文件未纳入扫描;low: 扫描截断
    pub confidence: &'static str,
    /// 扫描到的源文件数
    pub scanned: usize,
    /// 未纳入扫描的变更文件(不存在 / 在忽略目录 / 超出扫描上限)
    pub unresolved: Vec<String>,
    /// 实际使用的最大跳数
    pub max_depth: u8,
}

#[derive(serde::Serialize)]
pub struct Dependent {
    pub path: String,
    /// 它依赖了哪些「上一跳」文件
    pub via: Vec<String>,
    /// 1 = 直接依赖变更文件;2+ = 间接
    pub depth: u8,
}

/// 分析变更文件的影响面。`paths` 支持工作区相对或绝对路径。
pub fn analyze(
    input: &[String],
    session_id: Option<&str>,
    depth: Option<u8>,
) -> Result<Impact, String> {
    let root = crate::fs::paths::resolve_workspace_root(session_id)?;
    analyze_at(&root, input, depth)
}

/// 指定工作区根的分析入口(测试与内部复用)。
pub(crate) fn analyze_at(
    root: &Path,
    input: &[String],
    depth: Option<u8>,
) -> Result<Impact, String> {
    if input.is_empty() {
        return Err("缺少 paths(至少一个变更文件)".into());
    }
    let max_depth = depth.unwrap_or(DEFAULT_DEPTH).clamp(1, MAX_DEPTH);
    let (files, truncated) = walk_sources(root);

    let mut changed_abs: BTreeSet<PathBuf> = BTreeSet::new();
    let mut changed_rel: Vec<String> = Vec::new();
    let mut unresolved: Vec<String> = Vec::new();
    for raw in input {
        let p = PathBuf::from(raw);
        let abs = normalize(&if p.is_absolute() { p } else { root.join(p) });
        if abs.is_file() && abs.starts_with(root) {
            changed_abs.insert(abs.clone());
            changed_rel.push(rel(root, &abs));
        } else {
            unresolved.push(raw.replace('\\', "/"));
            changed_rel.push(raw.replace('\\', "/"));
        }
    }

    // 反向图:被依赖文件 → 依赖它的文件
    let mut reverse: BTreeMap<PathBuf, Vec<PathBuf>> = BTreeMap::new();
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
                .filter_map(|s| resolve_ts(f, s))
                .collect()
        };
        for d in deps {
            reverse.entry(d).or_default().push(f.clone());
        }
    }

    // 有界 BFS:跳数最小优先,已访问不再重复
    let mut order: BTreeMap<PathBuf, (u8, BTreeSet<String>)> = BTreeMap::new();
    let mut visited: BTreeSet<PathBuf> = changed_abs.clone();
    let mut frontier: BTreeSet<PathBuf> = changed_abs.clone();
    for hop in 1..=max_depth {
        let mut next: BTreeSet<PathBuf> = BTreeSet::new();
        for f in &frontier {
            let Some(dependents) = reverse.get(f) else {
                continue;
            };
            for d in dependents {
                if visited.contains(d) {
                    continue;
                }
                let entry = order.entry(d.clone()).or_insert((hop, BTreeSet::new()));
                entry.0 = entry.0.min(hop);
                entry.1.insert(rel(root, f));
                next.insert(d.clone());
            }
        }
        if next.is_empty() {
            break;
        }
        visited.extend(next.iter().cloned());
        frontier = next;
    }
    let dependents: Vec<Dependent> = order
        .into_iter()
        .map(|(path, (depth, via))| Dependent {
            path: rel(root, &path),
            via: via.into_iter().collect(),
            depth,
        })
        .collect();

    let mut tests: Vec<String> = Vec::new();
    for c in &changed_rel {
        if is_test(c) && !tests.contains(c) {
            tests.push(c.clone());
        }
    }
    for d in &dependents {
        if is_test(&d.path) && !tests.contains(&d.path) {
            tests.push(d.path.clone());
        }
    }
    // 同名同目录测试文件(如 a.ts → a.test.ts)一并建议运行
    for c in &changed_rel {
        let stem = c.rsplit_once('.').map(|(s, _)| s).unwrap_or(c);
        for ext in test_suffixes() {
            let cand = format!("{stem}{ext}");
            if root.join(&cand).is_file() && !tests.contains(&cand) {
                tests.push(cand);
            }
        }
        let cand = format!("{stem}_tests.rs");
        if root.join(&cand).is_file() && !tests.contains(&cand) {
            tests.push(cand);
        }
    }

    // 变更文件存在但没进扫描结果(被忽略目录 / 超出上限)也算未解析
    for p in &changed_abs {
        if !known.contains(p) {
            let r = rel(root, p);
            if !unresolved.contains(&r) {
                unresolved.push(r);
            }
        }
    }
    let confidence = if truncated {
        "low"
    } else if !unresolved.is_empty() {
        "medium"
    } else {
        "high"
    };
    Ok(Impact {
        changed: changed_rel,
        dependents,
        tests,
        confidence,
        scanned: files.len(),
        unresolved,
        max_depth,
    })
}
