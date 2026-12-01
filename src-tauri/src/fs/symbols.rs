//! 轻量代码符号提取、目录地图与符号检索（不依赖语言服务器）。

use regex::Regex;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};
use std::time::SystemTime;

use super::{paths, text};

const MAP_BUDGET: usize = 16_000;
const SEARCH_LIMIT: usize = 50;
const MAP_NOTE: &str = "\n… 输出已达到约 4k token/16000 字符预算，请缩小 path 或降低 depth。";

static RUST_DECL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"^\s*(?:pub(?:\s*\([^)]*\))?\s+)?(?:(?:async|unsafe|const|extern(?:\s+"[^"]+")?)\s+)*(mod|fn|struct|enum|trait)\s+([A-Za-z_][A-Za-z0-9_]*)"#).unwrap()
});
static RUST_IMPL: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"^\s*(?:unsafe\s+)?impl(?:\s*<[^>]*>)?\s+([^{;]+)"#).unwrap());
static TS_DECL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"^\s*(?:export\s+(?:default\s+)?)?(?:declare\s+)?(?:abstract\s+)?(?:async\s+)?(function|class|interface)(?:\s*\*)?\s+([A-Za-z_$][A-Za-z0-9_$]*)"#).unwrap()
});
static TS_ARROW: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"^\s*(?:export\s+)?(?:declare\s+)?(const)\s+([A-Za-z_$][A-Za-z0-9_$]*)[^=]*=\s*(?:async\s*)?(?:\([^)]*\)|[A-Za-z_$][A-Za-z0-9_$]*)\s*=>"#).unwrap()
});
static PY_DECL: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"^\s*(?:async\s+)?(def|class)\s+([A-Za-z_][A-Za-z0-9_]*)"#).unwrap()
});

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Symbol {
    pub file: String,
    pub line: usize,
    pub kind: String,
    pub name: String,
}

struct Cached {
    mtime: Option<SystemTime>,
    symbols: Vec<Symbol>,
}

static CACHE: LazyLock<Mutex<HashMap<PathBuf, Cached>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

pub fn code_map(path: &str, depth: usize, session_id: Option<&str>) -> Result<String, String> {
    code_map_in(&text::root_for_session(session_id)?, path, depth)
}

pub fn code_search(
    path: &str,
    query: &str,
    kind: Option<&str>,
    session_id: Option<&str>,
) -> Result<String, String> {
    code_search_in(&text::root_for_session(session_id)?, path, query, kind)
}

pub(crate) fn code_map_in(root: &Path, path: &str, depth: usize) -> Result<String, String> {
    let target = resolve_target(root, path)?;
    if !target.is_dir() {
        return Err(format!("`{path}` 不是目录"));
    }
    let mut files = Vec::new();
    walk(&target, depth, &mut files);
    let mut symbols: Vec<_> = files.iter().flat_map(|p| load_symbols(root, p)).collect();
    symbols.sort_by(|a, b| {
        (&a.file, a.line, &a.kind, &a.name).cmp(&(&b.file, b.line, &b.kind, &b.name))
    });
    if symbols.is_empty() {
        return Ok("未发现支持的代码符号".into());
    }

    let mut last_dir = String::from("\0");
    let mut out = String::new();
    let mut used = 0usize;
    for symbol in symbols {
        let dir = Path::new(&symbol.file)
            .parent()
            .map(|p| p.to_string_lossy().replace('\\', "/"))
            .unwrap_or_default();
        if dir != last_dir {
            let display = if dir.is_empty() { "." } else { &dir };
            if !push_map_line(&mut out, &mut used, &format!("{display}/")) {
                out.push_str(MAP_NOTE);
                return Ok(out);
            }
            last_dir = dir;
        }
        let file = Path::new(&symbol.file)
            .file_name()
            .map(|s| s.to_string_lossy())
            .unwrap_or_else(|| symbol.file.as_str().into());
        let line = format!("  {}:{} {} {}", file, symbol.line, symbol.kind, symbol.name);
        if !push_map_line(&mut out, &mut used, &line) {
            out.push_str(MAP_NOTE);
            return Ok(out);
        }
    }
    Ok(out)
}

pub(crate) fn code_search_in(
    root: &Path,
    path: &str,
    query: &str,
    kind: Option<&str>,
) -> Result<String, String> {
    let query = query.trim();
    if query.is_empty() {
        return Err("query 不能为空".into());
    }
    let target = resolve_target(root, path)?;
    let mut files = Vec::new();
    if target.is_dir() {
        walk(&target, usize::MAX, &mut files);
    } else if supported(&target) {
        files.push(target);
    }
    let needle = query.to_lowercase();
    let kind = kind.map(str::trim).filter(|k| !k.is_empty());
    let mut matches = Vec::new();
    let mut total = 0usize;
    for file in files {
        for symbol in load_symbols(root, &file) {
            if kind.is_some_and(|k| !symbol.kind.eq_ignore_ascii_case(k))
                || !symbol.name.to_lowercase().contains(&needle)
            {
                continue;
            }
            total += 1;
            if matches.len() < SEARCH_LIMIT {
                matches.push(symbol);
            }
        }
    }
    if total == 0 {
        return Ok("未命中任何符号".into());
    }
    let mut lines: Vec<_> = matches
        .iter()
        .map(|s| format!("{}:{} {} {}", s.file, s.line, s.kind, s.name))
        .collect();
    if total > SEARCH_LIMIT {
        lines.push(format!(
            "共命中 {total} 个符号，仅显示前 {SEARCH_LIMIT} 条；请用更具体的 query、kind 或 path 收窄范围。"
        ));
    }
    Ok(lines.join("\n"))
}

fn resolve_target(root: &Path, path: &str) -> Result<PathBuf, String> {
    if path.trim().is_empty() {
        root.canonicalize()
            .map_err(|e| format!("工作区不可访问: {e}"))
    } else {
        paths::resolve(root, path, true)
    }
}

fn walk(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<_> = entries.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        let path = entry.path();
        if file_type.is_dir() {
            let name = entry.file_name();
            if depth > 0 && !matches!(name.to_str(), Some(".git" | "target" | "node_modules")) {
                walk(&path, depth - 1, out);
            }
        } else if file_type.is_file() && supported(&path) {
            out.push(path);
        }
    }
}

fn supported(path: &Path) -> bool {
    matches!(
        path.extension()
            .and_then(|e| e.to_str())
            .map(str::to_ascii_lowercase)
            .as_deref(),
        Some("rs" | "ts" | "tsx" | "js" | "jsx" | "mjs" | "cjs" | "py")
    )
}

fn load_symbols(root: &Path, path: &Path) -> Vec<Symbol> {
    let key = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    let mtime = std::fs::metadata(path).and_then(|m| m.modified()).ok();
    if let Ok(cache) = CACHE.lock()
        && let Some(hit) = cache.get(&key).filter(|c| c.mtime == mtime)
    {
        return place(hit.symbols.clone(), root, path);
    }
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    let source = std::fs::read_to_string(path).unwrap_or_default();
    let symbols = extract("", ext, &source);
    if let Ok(mut cache) = CACHE.lock() {
        cache.insert(
            key,
            Cached {
                mtime,
                symbols: symbols.clone(),
            },
        );
    }
    place(symbols, root, path)
}

fn place(mut symbols: Vec<Symbol>, root: &Path, path: &Path) -> Vec<Symbol> {
    let file = paths::rel_of(root, path).unwrap_or_else(|_| {
        let s = path.display().to_string();
        s.strip_prefix(r"\\?\").unwrap_or(&s).to_string()
    });
    for symbol in &mut symbols {
        symbol.file = file.clone();
    }
    symbols
}

fn extract(file: &str, ext: &str, source: &str) -> Vec<Symbol> {
    let mut out = Vec::new();
    let ext = ext.to_ascii_lowercase();
    for (index, line) in source.lines().enumerate() {
        let caps = match ext.as_str() {
            "rs" => RUST_DECL.captures(line),
            "py" => PY_DECL.captures(line),
            _ => TS_DECL.captures(line).or_else(|| TS_ARROW.captures(line)),
        };
        if let Some(caps) = caps {
            out.push(Symbol {
                file: file.into(),
                line: index + 1,
                kind: caps[1].to_string(),
                name: caps[2].to_string(),
            });
        } else if ext == "rs"
            && let Some(caps) = RUST_IMPL.captures(line)
        {
            let clause = caps[1].trim();
            let target = clause.rsplit_once(" for ").map_or(clause, |(_, v)| v);
            let name = target
                .split_whitespace()
                .next()
                .unwrap_or("")
                .split('<')
                .next()
                .unwrap_or("");
            if !name.is_empty() {
                out.push(Symbol {
                    file: file.into(),
                    line: index + 1,
                    kind: "impl".into(),
                    name: name.into(),
                });
            }
        }
    }
    out
}

fn push_map_line(out: &mut String, used: &mut usize, line: &str) -> bool {
    let chars = line.chars().count() + 1;
    let content_budget = MAP_BUDGET - MAP_NOTE.chars().count();
    if *used + chars > content_budget {
        return false;
    }
    out.push_str(line);
    out.push('\n');
    *used += chars;
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TempDir(PathBuf);
    impl TempDir {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!("maf-symbols-{}", uuid::Uuid::new_v4()));
            std::fs::create_dir_all(&path).unwrap();
            Self(path)
        }
        fn write(&self, rel: &str, text: &str) -> PathBuf {
            let path = self.0.join(rel);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(&path, text).unwrap();
            path
        }
    }
    impl Drop for TempDir {
        fn drop(&mut self) {
            std::fs::remove_dir_all(&self.0).ok();
        }
    }

    #[test]
    fn extracts_rust_symbols_with_lines() {
        let tmp = TempDir::new();
        let path = tmp.write(
            "lib.rs",
            "pub mod store;\npub async fn load() {}\nstruct Item;\nenum State {}\ntrait Repo {}\nimpl<T> Item<T> {}\n",
        );
        let symbols = load_symbols(&tmp.0, &path);
        let got = symbols
            .iter()
            .map(|s| format!("{}:{}:{}", s.line, s.kind, s.name))
            .collect::<Vec<_>>()
            .join(",");
        assert_eq!(
            got,
            "1:mod:store,2:fn:load,3:struct:Item,4:enum:State,5:trait:Repo,6:impl:Item"
        );
    }

    #[test]
    fn extracts_typescript_declarations_and_arrows() {
        let tmp = TempDir::new();
        let path = tmp.write(
            "app.ts",
            "export function build() {}\ninterface Options {}\nexport default class Client {}\nexport const helper = async (x: number) => x;\n",
        );
        let symbols = load_symbols(&tmp.0, &path);
        let got = symbols
            .iter()
            .map(|s| format!("{}:{}", s.kind, s.name))
            .collect::<Vec<_>>()
            .join(",");
        assert_eq!(
            got,
            "function:build,interface:Options,class:Client,const:helper"
        );
    }

    #[test]
    fn extracts_python_defs_and_classes_case_insensitively() {
        let tmp = TempDir::new();
        tmp.write(
            "main.py",
            "class Worker:\n    def run(self):\n        pass\nasync def LoadData():\n    pass\n",
        );
        let result = code_search_in(&tmp.0, "", "loaddata", None).unwrap();
        assert!(result.contains("main.py:4 def LoadData"), "{result}");
        let classes = code_search_in(&tmp.0, "", "worker", Some("CLASS")).unwrap();
        assert!(classes.contains("class Worker"), "{classes}");
    }

    #[test]
    fn search_caps_at_fifty_and_asks_for_narrowing() {
        let tmp = TempDir::new();
        let source: String = (0..51)
            .map(|i| format!("pub fn symbol_{i}() {{}}\n"))
            .collect();
        tmp.write("many.rs", &source);
        let result = code_search_in(&tmp.0, "", "SyMbOl", Some("fn")).unwrap();
        assert_eq!(
            result.lines().filter(|l| l.contains(" fn symbol_")).count(),
            50
        );
        assert!(
            result.contains("共命中 51") && result.contains("收窄范围"),
            "{result}"
        );
    }

    #[test]
    fn map_respects_character_budget() {
        let tmp = TempDir::new();
        let source = format!("pub fn function_{}() {{}}\n", "x".repeat(80)).repeat(400);
        tmp.write("big.rs", &source);
        let result = code_map_in(&tmp.0, "", 2).unwrap();
        assert!(result.chars().count() <= MAP_BUDGET);
        assert!(result.contains("16000 字符预算") && result.contains("降低 depth"));
    }

    #[test]
    fn map_accepts_relative_and_absolute_paths_and_skips_build_dirs() {
        let tmp = TempDir::new();
        tmp.write("src/lib.rs", "pub fn inside() {}\n");
        tmp.write("target/ignored.rs", "pub fn ignored() {}\n");
        let relative = code_map_in(&tmp.0, "src", 2).unwrap();
        assert!(
            relative.contains("src/") && relative.contains("lib.rs:1 fn inside"),
            "{relative}"
        );
        assert!(!code_map_in(&tmp.0, "", 2).unwrap().contains("ignored"));
        let outside = TempDir::new();
        outside.write("other.rs", "pub fn outside() {}\n");
        let absolute = code_map_in(&tmp.0, outside.0.to_str().unwrap(), 2).unwrap();
        assert!(absolute.contains("other.rs:1 fn outside"), "{absolute}");
    }
}
