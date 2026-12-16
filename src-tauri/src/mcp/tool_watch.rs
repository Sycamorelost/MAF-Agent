//! MCP 工具元数据审计（W2.2）。
//!
//! 只做可见性增强：为每台 server 的每个工具记录描述 + schema 指纹，发现新增 /
//! 删除 / 描述或 schema 变更，并扫描描述中的可疑模式（提示注入、隐藏字符等）。
//! 结果写入审计日志并落盘快照，**不阻断任何默认放行，也不改变三档审批策略**。

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

use crate::mcp::mcp_call::McpToolInfo;

#[path = "tool_watch_rules.rs"]
mod tool_watch_rules;

pub use tool_watch_rules::RiskHit;
pub(crate) use tool_watch_rules::suspicion;

/// 快照文件名（存放在 data 目录）。
pub const SNAPSHOT_FILE: &str = "mcp-tool-snapshots.json";
/// 写入 `logs/mcp-audit.jsonl` 的事件名。
pub const AUDIT_EVENT: &str = "tool_meta";

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ToolFingerprint {
    pub hash: String,
    pub description_hash: String,
    pub schema_hash: String,
    #[serde(default)]
    pub description: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ServerSnapshot {
    #[serde(default)]
    pub tools: BTreeMap<String, ToolFingerprint>,
    #[serde(default)]
    pub updated_at: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SnapshotBook {
    #[serde(default)]
    pub servers: BTreeMap<String, ServerSnapshot>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ChangeKind {
    Added,
    Removed,
    Changed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ToolChange {
    pub server: String,
    pub tool: String,
    pub kind: ChangeKind,
    /// 变更字段：`description` / `schema`；新增与删除为空。
    pub fields: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct ToolWatchReport {
    pub changes: Vec<ToolChange>,
    pub risks: Vec<RiskHit>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ToolView {
    pub name: String,
    pub description: String,
    pub hash: String,
    pub risks: Vec<RiskHit>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ServerView {
    pub server: String,
    pub updated_at: String,
    pub tools: Vec<ToolView>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ToolWatchEvent {
    pub ts: String,
    pub server: String,
    pub detail: String,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct ToolWatchView {
    pub servers: Vec<ServerView>,
    pub events: Vec<ToolWatchEvent>,
}

// ============ 指纹 ============

pub fn fingerprint(tool: &McpToolInfo) -> ToolFingerprint {
    let schema = canonical_json(&tool.input_schema);
    let description_hash = sha256_hex(&tool.description);
    let schema_hash = sha256_hex(&schema);
    let hash = sha256_hex(&format!("{}\n{}\n{}", tool.name, tool.description, schema));
    ToolFingerprint {
        hash,
        description_hash,
        schema_hash,
        description: tool.description.clone(),
    }
}

pub fn snapshot(tools: &[McpToolInfo]) -> ServerSnapshot {
    ServerSnapshot {
        tools: tools
            .iter()
            .map(|t| (t.name.clone(), fingerprint(t)))
            .collect(),
        updated_at: chrono::Local::now().to_rfc3339(),
    }
}

fn canonical_json(value: &serde_json::Value) -> String {
    match value {
        serde_json::Value::Object(map) => {
            let mut keys: Vec<&String> = map.keys().collect();
            keys.sort();
            let inner: Vec<String> = keys
                .into_iter()
                .map(|k| {
                    let key = serde_json::to_string(k).unwrap_or_default();
                    format!("{key}:{}", canonical_json(&map[k]))
                })
                .collect();
            format!("{{{}}}", inner.join(","))
        }
        serde_json::Value::Array(items) => {
            let inner: Vec<String> = items.iter().map(canonical_json).collect();
            format!("[{}]", inner.join(","))
        }
        other => serde_json::to_string(other).unwrap_or_default(),
    }
}

fn sha256_hex(text: &str) -> String {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(text.as_bytes());
    hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

// ============ 变更 diff ============

pub fn diff_server(server: &str, tools: &[McpToolInfo], prev: &ServerSnapshot) -> Vec<ToolChange> {
    let current = snapshot(tools);
    let mut out: Vec<ToolChange> = Vec::new();
    for (name, fp) in &current.tools {
        match prev.tools.get(name) {
            None => out.push(ToolChange {
                server: server.to_string(),
                tool: name.clone(),
                kind: ChangeKind::Added,
                fields: Vec::new(),
            }),
            Some(old) if old.hash != fp.hash => {
                let mut fields = Vec::new();
                if old.description_hash != fp.description_hash {
                    fields.push("description".to_string());
                }
                if old.schema_hash != fp.schema_hash {
                    fields.push("schema".to_string());
                }
                out.push(ToolChange {
                    server: server.to_string(),
                    tool: name.clone(),
                    kind: ChangeKind::Changed,
                    fields,
                });
            }
            Some(_) => {}
        }
    }
    for name in prev.tools.keys() {
        if !current.tools.contains_key(name) {
            out.push(ToolChange {
                server: server.to_string(),
                tool: name.clone(),
                kind: ChangeKind::Removed,
                fields: Vec::new(),
            });
        }
    }
    // 稳定顺序：同一台 server 的变更按工具名排序，便于展示与对比。
    out.sort_by(|a, b| a.tool.cmp(&b.tool));
    out
}

// ============ 可疑模式 ============

fn with_tool(tool: &str, hits: Vec<RiskHit>) -> Vec<RiskHit> {
    hits.into_iter()
        .map(|mut h| {
            h.tool = tool.to_string();
            h
        })
        .collect()
}

fn collect_risks(tools: &[McpToolInfo]) -> Vec<RiskHit> {
    tools
        .iter()
        .flat_map(|t| with_tool(&t.name, suspicion(&t.description)))
        .collect()
}

// ============ 快照读写 ============

fn snapshot_path(data_dir: &Path) -> std::path::PathBuf {
    data_dir.join(SNAPSHOT_FILE)
}

fn load_book(data_dir: &Path) -> SnapshotBook {
    std::fs::read_to_string(snapshot_path(data_dir))
        .ok()
        .and_then(|s| serde_json::from_str::<SnapshotBook>(&s).ok())
        .unwrap_or_default()
}

fn save_book(data_dir: &Path, book: &SnapshotBook) -> Result<(), String> {
    let path = snapshot_path(data_dir);
    if let Some(parent) = path.parent()
        && let Err(e) = std::fs::create_dir_all(parent)
    {
        return Err(format!("创建快照目录失败：{e}"));
    }
    let json =
        serde_json::to_string_pretty(book).map_err(|e| format!("序列化工具快照失败：{e}"))?;
    std::fs::write(&path, json).map_err(|e| format!("写入工具快照失败：{e}"))
}

// ============ 观察 ============

/// 观察一台 server 的当前工具列表，更新快照并返回本次变更与可疑模式。
///
/// 首次观察只建立基线（不报「全部新增」）；工具列表为空视为 server 暂时不可用，
/// 不覆盖快照。所有结果只写审计日志，调用方不得据此阻断工具下发。
pub fn observe(
    data_dir: &Path,
    server: &str,
    tools: &[McpToolInfo],
) -> Result<ToolWatchReport, String> {
    let mut book = load_book(data_dir);
    let prev = book.servers.get(server).cloned().unwrap_or_default();
    let baseline = prev.tools.is_empty();
    let changes = if tools.is_empty() || baseline {
        Vec::new()
    } else {
        diff_server(server, tools, &prev)
    };
    let risks = collect_risks(tools);

    if !tools.is_empty() {
        book.servers.insert(server.to_string(), snapshot(tools));
        save_book(data_dir, &book)?;
    }

    if baseline || !changes.is_empty() {
        let mut parts: Vec<String> = Vec::new();
        if baseline {
            parts.push(format!("基线 {} 个工具", tools.len()));
        }
        for change in &changes {
            let describe = match change.kind {
                ChangeKind::Added => "新增".to_string(),
                ChangeKind::Removed => "删除".to_string(),
                ChangeKind::Changed => format!("变更({})", change.fields.join("+")),
            };
            parts.push(format!("{}:{}", change.tool, describe));
        }
        if !risks.is_empty() {
            let rules: Vec<String> = risks
                .iter()
                .map(|r| format!("{}:{}", r.tool, r.rule))
                .collect();
            parts.push(format!("可疑模式 {}", rules.join("、")));
        }
        crate::mcp::audit(data_dir, AUDIT_EVENT, server, "", &parts.join("；"));
    }

    Ok(ToolWatchReport { changes, risks })
}

// ============ 设置页视图 ============

/// 读取快照与最近审计事件，供设置页只读展示。
pub fn view(data_dir: &Path) -> ToolWatchView {
    let book = load_book(data_dir);
    let servers = book
        .servers
        .iter()
        .map(|(server, snap)| ServerView {
            server: server.clone(),
            updated_at: snap.updated_at.clone(),
            tools: snap
                .tools
                .iter()
                .map(|(name, fp)| ToolView {
                    name: name.clone(),
                    description: fp.description.clone(),
                    hash: fp.hash.clone(),
                    risks: with_tool(name, suspicion(&fp.description)),
                })
                .collect(),
        })
        .collect();
    ToolWatchView {
        servers,
        events: recent_events(data_dir, 20),
    }
}

fn recent_events(data_dir: &Path, limit: usize) -> Vec<ToolWatchEvent> {
    let Ok(text) = std::fs::read_to_string(data_dir.join("logs").join("mcp-audit.jsonl")) else {
        return Vec::new();
    };
    let mut out: Vec<ToolWatchEvent> = text
        .lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .filter(|v| v.get("event").and_then(|e| e.as_str()) == Some(AUDIT_EVENT))
        .filter_map(|v| {
            Some(ToolWatchEvent {
                ts: v.get("ts")?.as_str()?.to_string(),
                server: v.get("server")?.as_str()?.to_string(),
                detail: v.get("detail")?.as_str()?.to_string(),
            })
        })
        .collect();
    if out.len() > limit {
        out.drain(..out.len() - limit);
    }
    out
}

#[cfg(test)]
#[path = "tool_watch_tests.rs"]
mod tests;
