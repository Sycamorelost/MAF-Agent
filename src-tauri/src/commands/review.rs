//! N4/P7:评审与诊断 —— 聚合本轮变更文件、分层风险与验证证据。
//!
//! 数据来源全部为已有产物,不新增运行表:
//! - 变更文件:最近一个会话检查点(N2)记录的被写文件;
//! - 风险:分层规则(见 `fs::review_rules`),静态扫描 / 改动结构 / 验证证据三层;
//! - 证据:本会话最近的工具日志(test_run / shell_exec 命令与输出片段);
//! - 未验证:有改动但最近没有跑测试时显式提示,不静默通过。

use std::path::Path;

use serde::Serialize;

use crate::db::tool_log;
use crate::fs::review_rules::{
    FileFacts, LAYERS, RiskHit, evidence_hits, layer_label, scan_file, structural_hits,
};

#[derive(Serialize, Clone)]
pub struct ChangedFile {
    pub path: String,
    pub size: i64,
    pub binary: bool,
}

/// 对外风险项(规则命中的序列化形态)。
#[derive(Serialize, Clone)]
pub struct Risk {
    pub rule_id: &'static str,
    pub layer: &'static str,
    /// high / medium / low
    pub level: &'static str,
    pub file: String,
    pub line: Option<usize>,
    pub reason: String,
    pub suggestion: String,
    /// 未处理前不得把本轮结论标为「可交付」
    pub blocking: bool,
}

impl From<RiskHit> for Risk {
    fn from(hit: RiskHit) -> Self {
        Self {
            rule_id: hit.rule_id,
            layer: hit.layer,
            level: hit.level,
            file: hit.file,
            line: hit.line,
            reason: hit.reason,
            suggestion: hit.suggestion,
            blocking: hit.blocking,
        }
    }
}

/// 按层聚合后的风险视图(前端按层折叠渲染)。
#[derive(Serialize, Clone)]
pub struct ReviewLayer {
    pub id: &'static str,
    pub label: &'static str,
    pub count: usize,
    pub risks: Vec<Risk>,
}

#[derive(Serialize, Clone)]
pub struct Evidence {
    pub command: String,
    pub exit_code: Option<i32>,
    pub excerpt: String,
    pub created: String,
}

#[derive(Serialize)]
pub struct ReviewData {
    pub session_id: String,
    pub checkpoint_id: Option<String>,
    pub created: Option<String>,
    pub changed: Vec<ChangedFile>,
    /// 扁平风险列表(按严重度排序,保持旧调用兼容)
    pub risks: Vec<Risk>,
    /// 分层风险(只含非空层,层顺序固定)
    pub layers: Vec<ReviewLayer>,
    /// 阻断项数量(blocking=true)
    pub blocking: usize,
    pub evidence: Vec<Evidence>,
    pub unverified: Vec<String>,
}

fn is_binary(bytes: &[u8]) -> bool {
    bytes.iter().take(4096).any(|b| *b == 0)
}

fn level_rank(level: &str) -> u8 {
    match level {
        "high" => 0,
        "medium" => 1,
        _ => 2,
    }
}

fn layer_rank(layer: &str) -> usize {
    LAYERS
        .iter()
        .position(|l| *l == layer)
        .unwrap_or(LAYERS.len())
}

/// 排序:严重度优先,同级按层顺序,再按文件与规则 ID 保证稳定。
fn sort_hits(hits: &mut [RiskHit]) {
    hits.sort_by(|a, b| {
        level_rank(a.level)
            .cmp(&level_rank(b.level))
            .then(layer_rank(a.layer).cmp(&layer_rank(b.layer)))
            .then(a.file.cmp(&b.file))
            .then(a.rule_id.cmp(b.rule_id))
    });
}

fn group_layers(risks: &[Risk]) -> Vec<ReviewLayer> {
    LAYERS
        .iter()
        .filter_map(|id| {
            let layer_risks: Vec<Risk> = risks.iter().filter(|r| r.layer == *id).cloned().collect();
            if layer_risks.is_empty() {
                return None;
            }
            Some(ReviewLayer {
                id,
                label: layer_label(id),
                count: layer_risks.len(),
                risks: layer_risks,
            })
        })
        .collect()
}

fn collect(session_id: &str) -> Result<ReviewData, String> {
    let root = crate::fs::paths::resolve_workspace_root(Some(session_id))
        .map_err(|e| format!("工作区不可用: {e}"))?;
    let cps = crate::checkpoints::list(session_id, None).unwrap_or_default();
    let latest = cps.first();
    let mut changed = Vec::new();
    let mut hits: Vec<RiskHit> = Vec::new();
    if let Some(cp) = latest {
        for f in &cp.files {
            let abs = root.join(&f.rel);
            let bytes = std::fs::read(&abs).ok();
            let binary = bytes.as_deref().is_some_and(is_binary);
            changed.push(ChangedFile {
                path: f.rel.clone(),
                size: f.size,
                binary,
            });
            let text = bytes
                .as_deref()
                .filter(|_| !binary)
                .map(|b| String::from_utf8_lossy(b).to_string());
            let facts = FileFacts {
                rel: &f.rel,
                size: f.size,
                binary,
                text: text.as_deref(),
            };
            hits.extend(scan_file(&facts));
        }
        hits.extend(structural_hits(changed.len(), cp.complete));
    }

    // 证据:最近 20 条工具日志里的测试 / 命令执行
    let logs = tool_log::list_by_session(session_id, Some(20));
    let evidence: Vec<Evidence> = logs
        .iter()
        .filter(|l| matches!(l.tool_name.as_str(), "test_run" | "shell_exec"))
        .take(5)
        .map(|l| Evidence {
            command: l
                .args_preview
                .clone()
                .unwrap_or_else(|| l.tool_name.clone()),
            exit_code: None,
            excerpt: l.result.chars().take(300).collect(),
            created: l.created.clone(),
        })
        .collect();
    let ran_tests = logs.iter().any(|l| l.tool_name == "test_run");
    hits.extend(evidence_hits(!changed.is_empty(), ran_tests));

    let mut unverified = Vec::new();
    if latest.is_some() && !ran_tests {
        unverified.push("本轮改动后没有运行测试".into());
    }

    sort_hits(&mut hits);
    let risks: Vec<Risk> = hits.into_iter().map(Risk::from).collect();
    let blocking = risks.iter().filter(|r| r.blocking).count();
    let layers = group_layers(&risks);
    Ok(ReviewData {
        session_id: session_id.to_string(),
        checkpoint_id: latest.map(|c| c.id.clone()),
        created: latest.map(|c| c.created.clone()),
        changed,
        risks,
        layers,
        blocking,
        evidence,
        unverified,
    })
}

/// 聚合本轮评审数据。
#[tauri::command]
pub async fn review_summary(session_id: String) -> Result<ReviewData, String> {
    collect(&session_id)
}

fn attr(key: &str, value: &str) -> serde_json::Value {
    serde_json::json!({
        "key": key,
        "value": { "stringValue": value }
    })
}

/// 导出 OTLP 兼容 JSON(ResourceSpans 子集)到工作区 `outputs/traces/`,返回文件路径。
#[tauri::command]
pub async fn review_export(session_id: String) -> Result<String, String> {
    let data = collect(&session_id)?;
    let root = crate::fs::paths::resolve_workspace_root(Some(&session_id))
        .map_err(|e| format!("工作区不可用: {e}"))?;
    let dir = root.join("outputs").join("traces");
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建目录失败: {e}"))?;
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
    let path = dir.join(format!("review-{stamp}.json"));
    let high = data.risks.iter().filter(|r| r.level == "high").count();
    let layer_counts: Vec<String> = LAYERS
        .iter()
        .map(|id| {
            let n = data.risks.iter().filter(|r| r.layer == *id).count();
            format!("{id}={n}")
        })
        .collect();
    let payload = serde_json::json!({
        "resourceSpans": [{
            "resource": {
                "attributes": [attr("service.name", "myAgent"), attr("session.id", &data.session_id)]
            },
            "scopeSpans": [{
                "scope": { "name": "review" },
                "spans": [{
                    "name": "review.summary",
                    "attributes": [
                        attr("review.changed", &data.changed.len().to_string()),
                        attr("review.risks", &data.risks.len().to_string()),
                        attr("review.high_risks", &high.to_string()),
                        attr("review.blocking", &data.blocking.to_string()),
                        attr("review.layers", &layer_counts.join(",")),
                        attr("review.unverified", &data.unverified.join(";")),
                        attr("review.evidence", &data.evidence.len().to_string()),
                        attr("checkpoint.id", data.checkpoint_id.as_deref().unwrap_or(""))
                    ]
                }]
            }]
        }],
        "myagent.review": data
    });
    let text = serde_json::to_string_pretty(&payload).map_err(|e| e.to_string())?;
    std::fs::write(&path, text).map_err(|e| format!("写入失败: {e}"))?;
    Ok(relative(&root, &path))
}

fn relative(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layer_grouping_keeps_fixed_order() {
        let risks: Vec<Risk> = vec![
            Risk::from(RiskHit {
                rule_id: "no_test_run",
                layer: "evidence",
                level: "medium",
                file: "(验证证据)".into(),
                line: None,
                reason: "x".into(),
                suggestion: "y".into(),
                blocking: false,
            }),
            Risk::from(RiskHit {
                rule_id: "conflict_marker",
                layer: "static",
                level: "high",
                file: "src/a.rs".into(),
                line: Some(1),
                reason: "x".into(),
                suggestion: "y".into(),
                blocking: true,
            }),
        ];
        let layers = group_layers(&risks);
        assert_eq!(layers.len(), 2);
        assert_eq!(layers[0].id, "static");
        assert_eq!(layers[0].label, "静态扫描");
        assert_eq!(layers[0].count, 1);
        assert_eq!(layers[1].id, "evidence");
    }

    #[test]
    fn binary_detection_skips_text() {
        assert!(!is_binary(b"hello"));
        assert!(is_binary(&[0u8, 1, 2]));
    }
}
