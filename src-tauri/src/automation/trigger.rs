//! 文件触发的纯逻辑:工作区路径守卫、glob 匹配、去抖与批量合并。
//!
//! 只处理工作区内文件;默认忽略 `.git/`、`node_modules/`、`target/` 等噪音目录。

use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

/// 默认忽略的目录/文件(相对路径 glob)。
pub const DEFAULT_IGNORES: &[&str] = &[
    ".git/**",
    "node_modules/**",
    "target/**",
    "dist/**",
    "**/*.tmp",
    "**/~$*",
    ".DS_Store",
];

/// 文件变化类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChangeKind {
    Created,
    Modified,
    Removed,
}

/// 合并后的一次文件变化。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub path: String,
    pub kind: ChangeKind,
}

/// 等待静默窗口的批量收集器:同一路径只保留最终状态(删除优先)。
#[derive(Debug, Default)]
pub struct Batch {
    pending: BTreeMap<String, (ChangeKind, i64)>,
}

impl Batch {
    /// 记录一次事件(毫秒时间戳用于去抖)。
    pub fn push(&mut self, path: impl Into<String>, kind: ChangeKind, now_ms: i64) {
        let path = path.into();
        let merged = match self.pending.get(&path) {
            Some((ChangeKind::Removed, _)) => ChangeKind::Removed,
            Some(_) if kind == ChangeKind::Removed => ChangeKind::Removed,
            Some((ChangeKind::Created, _)) if kind == ChangeKind::Modified => ChangeKind::Created,
            _ => kind,
        };
        self.pending.insert(path, (merged, now_ms));
    }

    /// 取出静默窗口已结束的变化;未到静默期返回空。
    pub fn take_ready(&mut self, now_ms: i64, debounce_ms: u64) -> Vec<Change> {
        let quiet = debounce_ms.max(50) as i64;
        let ready: Vec<String> = self
            .pending
            .iter()
            .filter(|(_, (_, at))| now_ms - *at >= quiet)
            .map(|(p, _)| p.clone())
            .collect();
        let mut out = Vec::with_capacity(ready.len());
        for path in ready {
            if let Some((kind, _)) = self.pending.remove(&path) {
                out.push(Change { path, kind });
            }
        }
        out.sort_by(|a, b| a.path.cmp(&b.path));
        out
    }
}

/// 归一化(优先真实路径,兼顾 Windows 大小写与 `\\?\` 前缀;失败再退回词法):
/// 拒绝 `..` 跳出,返回工作区内的相对路径(统一 `/`)。
pub fn relative_under(root: &Path, path: &Path) -> Option<String> {
    let (root, path) = match (root.canonicalize(), path.canonicalize()) {
        (Ok(r), Ok(p)) => (r, p),
        _ => (normalize(root)?, normalize(path)?),
    };
    let rel = path.strip_prefix(&root).ok()?;
    if rel.as_os_str().is_empty() {
        return None;
    }
    Some(rel.to_string_lossy().replace('\\', "/"))
}

fn normalize(p: &Path) -> Option<PathBuf> {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::Prefix(_) | Component::RootDir => out.push(c.as_os_str()),
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    return None;
                }
            }
            Component::Normal(seg) => out.push(seg),
        }
    }
    Some(out)
}

/// glob 匹配:`**` 跨目录,`*` 与 `?` 仅在单段内。
pub fn glob_match(pattern: &str, path: &str) -> bool {
    let pat_text = pattern.replace('\\', "/");
    let seg_text = path.replace('\\', "/");
    let pat: Vec<&str> = pat_text.split('/').collect();
    let seg: Vec<&str> = seg_text.split('/').collect();
    match_segments(&pat, &seg)
}

fn match_segments(pat: &[&str], seg: &[&str]) -> bool {
    if pat.is_empty() {
        return seg.is_empty();
    }
    if pat[0] == "**" {
        // `**` 可吞掉 0..n 段
        for skip in 0..=seg.len() {
            if match_segments(&pat[1..], &seg[skip..]) {
                return true;
            }
        }
        return false;
    }
    if seg.is_empty() {
        return false;
    }
    match_segment(pat[0], seg[0]) && match_segments(&pat[1..], &seg[1..])
}

fn match_segment(pat: &str, text: &str) -> bool {
    let p: Vec<char> = pat.chars().collect();
    let t: Vec<char> = text.chars().collect();
    let (mut i, mut j) = (0usize, 0usize);
    let (mut star, mut mark) = (usize::MAX, 0usize);
    while j < t.len() {
        if i < p.len() && (p[i] == '?' || p[i] == t[j]) {
            i += 1;
            j += 1;
        } else if i < p.len() && p[i] == '*' {
            star = i;
            mark = j;
            i += 1;
        } else if star != usize::MAX {
            i = star + 1;
            mark += 1;
            j = mark;
        } else {
            return false;
        }
    }
    while i < p.len() && p[i] == '*' {
        i += 1;
    }
    i == p.len()
}

/// 判断事件是否应处理:工作区内 + 命中 include + 不命中 ignore。
pub fn should_process(
    root: &Path,
    path: &Path,
    include: &str,
    ignore: &str,
    extra_ignores: &[&str],
) -> Option<String> {
    let rel = relative_under(root, path)?;
    let include = if include.trim().is_empty() {
        "**/*"
    } else {
        include.trim()
    };
    if !glob_match(include, &rel) {
        return None;
    }
    let mut patterns: Vec<&str> = DEFAULT_IGNORES.to_vec();
    patterns.extend(extra_ignores.iter().copied());
    let custom: Vec<&str> = ignore
        .split([',', '\n', ';'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    patterns.extend(custom.iter().copied());
    if patterns.iter().any(|p| glob_match(p, &rel)) {
        return None;
    }
    Some(rel)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn batch_merges_and_debounces() {
        let mut b = Batch::default();
        b.push("a.md", ChangeKind::Created, 1_000);
        b.push("a.md", ChangeKind::Modified, 1_200);
        b.push("b.md", ChangeKind::Modified, 1_200);
        // 静默窗口未结束:不出队
        assert!(b.take_ready(1_400, 500).is_empty());
        let out = b.take_ready(1_800, 500);
        assert_eq!(
            out,
            vec![
                Change {
                    path: "a.md".into(),
                    kind: ChangeKind::Created
                },
                Change {
                    path: "b.md".into(),
                    kind: ChangeKind::Modified
                },
            ]
        );
        assert!(b.take_ready(9_999, 50).is_empty());
    }

    #[test]
    fn remove_dominates_previous_events() {
        let mut b = Batch::default();
        b.push("x/y.txt", ChangeKind::Created, 0);
        b.push("x/y.txt", ChangeKind::Removed, 10);
        b.push("x/y.txt", ChangeKind::Created, 20);
        assert_eq!(b.take_ready(100, 50)[0].kind, ChangeKind::Removed);
    }

    #[test]
    fn glob_supports_double_star_and_question() {
        assert!(glob_match("**/*.md", "a.md"));
        assert!(glob_match("**/*.md", "a/b/c.md"));
        assert!(glob_match("src/**", "src/a/b.ts"));
        assert!(glob_match("src/*.ts", "src/a.ts"));
        assert!(!glob_match("src/*.ts", "src/a/b.ts"));
        assert!(glob_match("?.txt", "a.txt"));
        assert!(!glob_match("?.txt", "ab.txt"));
    }

    #[test]
    fn workspace_guard_rejects_outside_and_parent_escape() {
        let root = Path::new("D:/work/proj");
        assert_eq!(
            relative_under(root, Path::new("D:/work/proj/src/a.ts")).as_deref(),
            Some("src/a.ts")
        );
        assert!(relative_under(root, Path::new("D:/work/other/a.ts")).is_none());
        assert!(relative_under(root, Path::new("D:/work/proj/../secret.txt")).is_none());
        assert!(relative_under(root, Path::new("D:/work/proj")).is_none());
    }

    #[test]
    fn include_ignore_and_default_ignores() {
        let root = Path::new("D:/work/proj");
        let hit = should_process(
            root,
            Path::new("D:/work/proj/notes/a.md"),
            "**/*.md",
            "",
            &[],
        );
        assert_eq!(hit.as_deref(), Some("notes/a.md"));
        assert!(
            should_process(
                root,
                Path::new("D:/work/proj/node_modules/a.md"),
                "**/*.md",
                "",
                &[]
            )
            .is_none()
        );
        assert!(
            should_process(root, Path::new("D:/work/proj/a.log"), "**/*.md", "", &[]).is_none()
        );
        assert!(
            should_process(
                root,
                Path::new("D:/work/proj/a.md"),
                "**/*.md",
                "notes/**",
                &[]
            )
            .is_some()
        );
        assert!(
            should_process(
                root,
                Path::new("D:/work/proj/notes/a.md"),
                "**/*.md",
                "notes/**",
                &[]
            )
            .is_none()
        );
    }
}
