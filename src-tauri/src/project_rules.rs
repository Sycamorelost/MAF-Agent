//! D6/N5:项目约定文件的分层加载与 system 注入。
//!
//! 用户在项目工作区放 `AGENTS.md`(兼容 `CLAUDE.md`)即可让智能体遵循项目规范。
//! N5 起从「只读工作区根」升级为「根 → 当前操作目录逐级收集」:
//! - 子目录约定只在操作该目录时注入(当前目录取会话最近一次文件类工具调用的路径);
//! - 注入总预算 32K 字符,超出时按「具体优先」保留深层内容并标注被裁剪项;
//! - 按「路径 + mtime + 大小」缓存,文件改动后下一次请求自动生效;
//! - 注入点只在组装请求时,不改 DB 历史。

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::sync::Mutex;
use std::time::UNIX_EPOCH;

use crate::provider::ChatMessage;

/// 可识别的项目约定文件名,按优先级排列。
const FILENAMES: [&str; 2] = ["AGENTS.md", "CLAUDE.md"];
/// 单文件读取上限(字节)。
const MAX_BYTES: u64 = 32 * 1024;
/// 注入总预算(字符);具体(深层)优先,浅层超出部分不注入。
const MAX_TOTAL_CHARS: usize = 32 * 1024;
/// 目录层级防御:最多向上/向下收集 6 层,避免超深目录导致每轮大量 stat。
const MAX_DEPTH: usize = 6;
/// 注入内容标记:已注入则不再重复。
const MARKER: &str = "【项目约定】";

/// 单个规则来源(供注入与前端徽标展示)。
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub(crate) struct RuleSource {
    /// 相对工作区根的路径,如 `AGENTS.md`、`src/AGENTS.md`。
    pub path: String,
    /// 内容字符数(裁剪前)。
    pub chars: usize,
    /// 是否因总预算不足未注入。
    pub truncated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ProjectRules {
    /// 最具体(最深)的来源路径,兼容事件日志「本轮注入了哪个文件」。
    pub source: String,
    /// 合并后的注入正文。
    pub content: String,
    /// 全部命中来源(浅 → 深),含被预算裁掉的条目。
    pub sources: Vec<RuleSource>,
}

#[derive(Debug, Clone)]
struct Cached {
    mtime: u64,
    len: u64,
    content: String,
    truncated_file: bool,
}

static CACHE: LazyLock<Mutex<HashMap<PathBuf, Cached>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

/// 按会话取工作区根与最近操作目录并加载分层规则;没有文件时返回 None(零配置)。
pub(crate) fn load(session_id: Option<&str>) -> Option<ProjectRules> {
    let root = crate::fs::paths::resolve_workspace_root(session_id).ok()?;
    let active = crate::mcp::touch::active(session_id);
    load_layered(&root, active.as_deref())
}

/// 从指定根目录加载(不启用分层;测试与无会话上下文时使用)。
#[allow(dead_code)]
pub(crate) fn load_in(root: &Path) -> Option<ProjectRules> {
    load_layered(root, None)
}

/// 查询规则来源清单(仅供会话头徽标,不组装注入内容)。
pub(crate) fn inspect(session_id: Option<&str>) -> Option<(String, Vec<RuleSource>)> {
    let root = crate::fs::paths::resolve_workspace_root(session_id).ok()?;
    let active = crate::mcp::touch::active(session_id);
    let rules = load_layered(&root, active.as_deref())?;
    Some((root.display().to_string(), rules.sources))
}

/// 逐级收集并合并。`active` 必须在 `root` 内,否则只取根目录。
fn load_layered(root: &Path, active: Option<&Path>) -> Option<ProjectRules> {
    let dirs = ancestor_dirs(root, active);
    // 具体优先:从最深目录往回累加预算,再反转成「浅 → 深」输出
    let mut picked: Vec<(PathBuf, String, RuleSource)> = Vec::new();
    let mut sources: Vec<RuleSource> = Vec::new();
    let mut used = 0usize;
    for dir in dirs.iter().rev() {
        let Some((path, content, truncated_file)) = read_rules(dir) else {
            continue;
        };
        let chars = content.chars().count();
        let rel = relative(root, &path);
        let mut truncated = false;
        if used + chars > MAX_TOTAL_CHARS {
            truncated = true;
        } else {
            used += chars;
            picked.push((
                path,
                content,
                RuleSource {
                    path: rel.clone(),
                    chars,
                    truncated: truncated_file,
                },
            ));
        }
        sources.push(RuleSource {
            path: rel,
            chars,
            truncated,
        });
    }
    if picked.is_empty() {
        return None;
    }
    picked.reverse();
    sources.reverse();
    let mut blocks: Vec<String> = Vec::new();
    for (_, content, src) in &picked {
        let tail = if src.truncated {
            "\n[该文件超过 32KB,以上为截断内容]"
        } else {
            ""
        };
        blocks.push(format!("--- {} ---\n{content}{tail}", src.path));
    }
    let source = picked
        .last()
        .map(|(_, _, s)| s.path.clone())
        .unwrap_or_default();
    Some(ProjectRules {
        source,
        content: blocks.join("\n\n"),
        sources,
    })
}

/// 工作区根 → 当前操作目录的目录链(浅 → 深,最多 MAX_DEPTH 层)。
fn ancestor_dirs(root: &Path, active: Option<&Path>) -> Vec<PathBuf> {
    let mut out = vec![root.to_path_buf()];
    let Some(active) = active else { return out };
    // 相对路径按工作区根解析;绝对路径必须在根内(含根)
    let abs = if active.is_absolute() {
        active.to_path_buf()
    } else {
        root.join(active)
    };
    let Ok(rel) = abs.strip_prefix(root) else {
        return out;
    };
    let mut cur = root.to_path_buf();
    for part in rel.components().take(MAX_DEPTH) {
        cur.push(part);
        if cur.is_dir() {
            out.push(cur.clone());
        }
    }
    out
}

/// 目录下的约定文件:AGENTS.md 优先,回退 CLAUDE.md;内容为空视为不存在。
fn read_rules(dir: &Path) -> Option<(PathBuf, String, bool)> {
    let (path, _) = FILENAMES
        .iter()
        .map(|n| (dir.join(n), *n))
        .find(|(p, _)| p.is_file())?;
    let meta = std::fs::metadata(&path).ok()?;
    let mtime = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let len = meta.len();
    if let Ok(cache) = CACHE.lock()
        && let Some(c) = cache.get(&path)
        && c.mtime == mtime
        && c.len == len
    {
        return Some((path, c.content.clone(), c.truncated_file));
    }
    let bytes = std::fs::read(&path).ok()?;
    let truncated = bytes.len() as u64 > MAX_BYTES;
    let slice = if truncated {
        &bytes[..MAX_BYTES as usize]
    } else {
        &bytes[..]
    };
    let content = String::from_utf8_lossy(slice).trim().to_string();
    if content.is_empty() {
        return None;
    }
    if let Ok(mut cache) = CACHE.lock() {
        cache.insert(
            path.clone(),
            Cached {
                mtime,
                len,
                content: content.clone(),
                truncated_file: truncated,
            },
        );
    }
    Some((path, content, truncated))
}

/// 相对工作区根的展示路径(统一用 `/`,便于徽标与测试跨平台比对)。
fn relative(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

/// 把分层项目约定注入消息列表的 system 基线。返回被注入的规则(未注入时为 None)。
pub(crate) fn inject(
    messages: &mut Vec<ChatMessage>,
    session_id: Option<&str>,
) -> Option<ProjectRules> {
    let rules = load(session_id)?;
    if messages
        .iter()
        .any(|m| m.role == "system" && m.content.contains(MARKER))
    {
        return None;
    }
    let list = rules
        .sources
        .iter()
        .map(|s| {
            if s.truncated {
                format!("{}（{} 字符，超出预算未注入）", s.path, s.chars)
            } else {
                format!("{}（{} 字符）", s.path, s.chars)
            }
        })
        .collect::<Vec<_>>()
        .join("、");
    let block = format!(
        "{MARKER}按目录从通用到具体排列,与用户当前指令一并遵循\n来源:{list}\n\n{}",
        rules.content
    );
    match messages.iter_mut().find(|m| m.role == "system") {
        Some(sys) => {
            if !sys.content.is_empty() {
                sys.content.push_str("\n\n");
            }
            sys.content.push_str(&block);
        }
        None => messages.insert(
            0,
            ChatMessage {
                role: "system".into(),
                content: block,
                ..Default::default()
            },
        ),
    }
    Some(rules)
}

#[cfg(test)]
#[path = "project_rules_tests.rs"]
mod tests;
