//! Git diff 解析(D-03):把 `git diff -U3` 的 unified 输出拆成文件 / hunk / 行。
//!
//! 边界处理:二进制文件、重命名、超大文件(>512KB 输出截断并标记)。
//! 只读,不写工作区。

use std::path::Path;

use serde::{Deserialize, Serialize};

use super::run::{GitError, run_in};

/// 单次 diff 输出上限(字节);超出只保留头部并标记 truncated。
pub const MAX_DIFF_BYTES: usize = 512 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DiffLine {
    /// ` ` 上下文 / `+` 新增 / `-` 删除
    pub kind: String,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Hunk {
    pub index: usize,
    /// 原始 `@@ -a,b +c,d @@` 头
    pub header: String,
    pub old_start: u32,
    pub old_lines: u32,
    pub new_start: u32,
    pub new_lines: u32,
    pub lines: Vec<DiffLine>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileDiff {
    pub path: String,
    pub old_path: Option<String>,
    pub binary: bool,
    pub truncated: bool,
    pub additions: u32,
    pub deletions: u32,
    pub hunks: Vec<Hunk>,
    /// 降级/附加说明(如「二进制文件不展示逐行差异」)
    pub note: Option<String>,
}

impl FileDiff {
    pub fn empty(path: &str) -> Self {
        Self {
            path: path.to_string(),
            old_path: None,
            binary: false,
            truncated: false,
            additions: 0,
            deletions: 0,
            hunks: Vec::new(),
            note: None,
        }
    }
}

/// 解析 unified diff 文本。
pub fn parse_unified(raw: &str, fallback_path: &str) -> FileDiff {
    let mut out = FileDiff::empty(fallback_path);
    let mut current: Option<Hunk> = None;
    for line in raw.lines() {
        if line.starts_with("diff --git ") {
            current = None;
            continue;
        }
        if let Some(rest) = line.strip_prefix("rename from ") {
            out.old_path = Some(rest.trim().to_string());
            continue;
        }
        if let Some(rest) = line.strip_prefix("rename to ") {
            out.path = rest.trim().to_string();
            continue;
        }
        if line.starts_with("Binary files ") || line == "GIT binary patch" {
            out.binary = true;
            out.note = Some("二进制文件,不展示逐行差异".into());
            current = None;
            continue;
        }
        if line.starts_with("+++ ") {
            let p = line.trim_start_matches("+++ ").trim();
            if p != "/dev/null" {
                out.path = p.trim_start_matches("b/").to_string();
            } else {
                out.note = Some("文件已删除".into());
            }
            continue;
        }
        if let Some(rest) = line.strip_prefix("@@ ") {
            if let Some(h) = current.take() {
                out.hunks.push(h);
            }
            let (header, meta) = match rest.split_once(" @@") {
                Some((h, _)) => (format!("@@ {h} @@"), h),
                None => (format!("@@ {rest}"), rest),
            };
            let mut old_start = 0;
            let mut old_lines = 1;
            let mut new_start = 0;
            let mut new_lines = 1;
            for part in meta.split(' ') {
                if let Some(v) = part.strip_prefix('-') {
                    let (s, l) = split_range(v);
                    old_start = s;
                    old_lines = l;
                } else if let Some(v) = part.strip_prefix('+') {
                    let (s, l) = split_range(v);
                    new_start = s;
                    new_lines = l;
                }
            }
            current = Some(Hunk {
                index: out.hunks.len(),
                header,
                old_start,
                old_lines,
                new_start,
                new_lines,
                lines: Vec::new(),
            });
            continue;
        }
        if let Some(h) = current.as_mut() {
            let (kind, text) = match line.chars().next() {
                Some('+') => ("+", &line[1..]),
                Some('-') => ("-", &line[1..]),
                Some(' ') => (" ", &line[1..]),
                Some('\\') => continue, // \ No newline at end of file
                _ => (" ", line),
            };
            if kind == "+" {
                out.additions += 1;
            } else if kind == "-" {
                out.deletions += 1;
            }
            h.lines.push(DiffLine {
                kind: kind.to_string(),
                text: text.to_string(),
            });
        }
    }
    if let Some(h) = current {
        out.hunks.push(h);
    }
    if out.note.is_none() && out.hunks.is_empty() && !out.binary {
        out.note = Some("没有可展示的差异".into());
    }
    out
}

fn split_range(v: &str) -> (u32, u32) {
    match v.split_once(',') {
        Some((a, b)) => (a.parse().unwrap_or(0), b.parse().unwrap_or(1)),
        None => (v.parse().unwrap_or(0), 1),
    }
}

/// 读取单文件 diff;`staged` = 已暂存(HEAD → index),否者为 index → 工作区。
pub fn file_diff(dir: &Path, path: &str, staged: bool) -> Result<FileDiff, GitError> {
    let mut args: Vec<&str> = vec!["diff", "--no-color", "--no-ext-diff", "-M", "-U3"];
    if staged {
        args.push("--cached");
    }
    args.push("--");
    args.push(path);
    let out = run_in(dir, &args)?;
    let truncated = out.stdout.len() > MAX_DIFF_BYTES;
    let body = if truncated {
        let mut end = MAX_DIFF_BYTES;
        while !out.stdout.is_char_boundary(end) {
            end -= 1;
        }
        out.stdout[..end].to_string()
    } else {
        out.stdout.clone()
    };
    let mut diff = parse_unified(&body, path);
    if truncated {
        diff.truncated = true;
        diff.note = Some("差异过大,仅展示前 512KB".into());
    }
    Ok(diff)
}

#[cfg(test)]
mod tests {
    use super::parse_unified;

    const SAMPLE: &str = "diff --git a/src/a.rs b/src/a.rs\n\
index 111..222 100644\n\
--- a/src/a.rs\n\
+++ b/src/a.rs\n\
@@ -1,3 +1,4 @@\n\
 fn main() {\n\
-    old();\n\
+    new();\n\
+    extra();\n\
 }\n";

    #[test]
    fn parses_hunks_and_counts() {
        let d = parse_unified(SAMPLE, "src/a.rs");
        assert_eq!(d.path, "src/a.rs");
        assert_eq!(d.hunks.len(), 1);
        assert_eq!(d.additions, 2);
        assert_eq!(d.deletions, 1);
        let h = &d.hunks[0];
        assert_eq!(
            (h.old_start, h.old_lines, h.new_start, h.new_lines),
            (1, 3, 1, 4)
        );
        assert_eq!(h.lines[1].kind, "-");
        assert_eq!(h.lines[1].text, "    old();");
    }

    #[test]
    fn parses_rename_and_binary() {
        let raw = "diff --git a/x.png b/y.png\n\
similarity index 100%\n\
rename from x.png\n\
rename to y.png\n\
Binary files a/x.png and b/y.png differ\n";
        let d = parse_unified(raw, "x.png");
        assert_eq!(d.old_path.as_deref(), Some("x.png"));
        assert_eq!(d.path, "y.png");
        assert!(d.binary);
        assert!(d.hunks.is_empty());
    }

    #[test]
    fn deleted_file_is_marked() {
        let raw = "diff --git a/gone.txt b/gone.txt\n--- a/gone.txt\n+++ /dev/null\n";
        let d = parse_unified(raw, "gone.txt");
        assert_eq!(d.note.as_deref(), Some("文件已删除"));
    }
}
