//! N5 / N2:记录会话最近操作目录与「本轮被写过的文件」。
//!
//! - 最近目录:分层项目约定只注入「工作区根 → 当前操作目录」的 AGENTS.md;
//! - 写过的文件:N2 检查点只快照本轮真正被写工具改动过的文件,避免全工作区拷贝。
//!
//! 全部为内存态(进程内),不落库;快照完成后由调用方 drain 清空。

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::sync::Mutex;

static TOUCH: LazyLock<Mutex<HashMap<String, PathBuf>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));
static WRITTEN: LazyLock<Mutex<HashMap<String, BTreeSet<PathBuf>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

/// 单个会话最多跟踪的写入文件数(超出后丢弃,防止长任务无限增长)。
const MAX_WRITTEN: usize = 200;

/// 记录一次工具调用:更新最近目录,写类工具额外记录目标文件。
pub(crate) fn record(session_id: Option<&str>, tool_name: &str, args: &serde_json::Value) {
    let Some(sid) = session_id.filter(|s| !s.trim().is_empty()) else {
        return;
    };
    let Some(path) = pick_path(args) else {
        return;
    };
    let dir = if path.is_dir() {
        path.clone()
    } else {
        path.parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| path.clone())
    };
    if let Ok(mut map) = TOUCH.lock() {
        map.insert(sid.to_string(), dir);
    }
    if crate::mcp::tool_spec::WRITE_TOOL_NAMES.contains(tool_name)
        && let Ok(mut map) = WRITTEN.lock()
    {
        let set = map.entry(sid.to_string()).or_default();
        if set.len() < MAX_WRITTEN {
            set.insert(path);
        }
    }
}

fn pick_path(args: &serde_json::Value) -> Option<PathBuf> {
    let single = ["path", "file", "cwd"]
        .iter()
        .find_map(|k| args.get(k).and_then(|v| v.as_str()))
        .filter(|s| !s.trim().is_empty());
    let first = args
        .get("files")
        .and_then(|v| v.as_array())
        .and_then(|a| a.first())
        .and_then(|v| v.get("path"))
        .and_then(|v| v.as_str());
    single
        .or(first)
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from)
}

/// 会话最近操作目录;未记录时为 None。
pub(crate) fn active(session_id: Option<&str>) -> Option<PathBuf> {
    let sid = session_id?;
    TOUCH.lock().ok()?.get(sid).cloned()
}

/// 取出并清空「自上次快照以来被写过的文件」。
pub(crate) fn take_written(session_id: &str) -> Vec<PathBuf> {
    let Ok(mut map) = WRITTEN.lock() else {
        return Vec::new();
    };
    map.remove(session_id)
        .map(|set| set.into_iter().collect())
        .unwrap_or_default()
}
