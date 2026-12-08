//! N4:评审与诊断 —— 聚合本轮变更文件、风险与验证证据。
//!
//! 数据来源全部为已有产物,不新增运行表:
//! - 变更文件:最近一个会话检查点(N2)记录的被写文件;
//! - 风险:静态扫描(遗留标记 / 超大文件 / 超限检查点);
//! - 证据:本会话最近的工具日志(test_run / shell_exec 命令与输出片段);
//! - 未验证:有改动但最近没有跑测试时显式提示,不静默通过。

use std::path::Path;

use serde::Serialize;

use crate::db::tool_log;

#[derive(Serialize, Clone)]
pub struct ChangedFile {
    pub path: String,
    pub size: i64,
    pub binary: bool,
}

#[derive(Serialize, Clone)]
pub struct Risk {
    /// high / medium / low
    pub level: String,
    pub file: String,
    pub line: Option<usize>,
    pub reason: String,
    pub suggestion: String,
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
    pub risks: Vec<Risk>,
    pub evidence: Vec<Evidence>,
    pub unverified: Vec<String>,
}

/// 遗留标记扫描:每文件最多报 1 条,整体最多 6 条,避免噪音淹没真问题。
fn marker_risk(rel: &str, text: &str) -> Option<Risk> {
    for (idx, line) in text.lines().enumerate() {
        for marker in ["TODO", "FIXME", "XXX"] {
            if line.contains(marker) {
                return Some(Risk {
                    level: "low".into(),
                    file: rel.to_string(),
                    line: Some(idx + 1),
                    reason: format!("改动区域附近仍有 {marker} 标记"),
                    suggestion: "确认是否在本轮一并处理,或明确留待后续".into(),
                });
            }
        }
    }
    None
}

fn is_binary(bytes: &[u8]) -> bool {
    bytes.iter().take(4096).any(|b| *b == 0)
}

fn collect(session_id: &str) -> Result<ReviewData, String> {
    let root = crate::fs::paths::resolve_workspace_root(Some(session_id))
        .map_err(|e| format!("工作区不可用: {e}"))?;
    let cps = crate::checkpoints::list(session_id, None).unwrap_or_default();
    let latest = cps.first();
    let mut changed = Vec::new();
    let mut risks = Vec::new();
    if let Some(cp) = latest {
        if !cp.complete {
            risks.push(Risk {
                level: "high".into(),
                file: "(检查点)".into(),
                line: None,
                reason: "本轮改动超过 50MB,检查点只保存了清单,无法完整回滚".into(),
                suggestion: "拆分改动规模或手动备份后再继续".into(),
            });
        }
        for f in &cp.files {
            let abs = root.join(&f.rel);
            let bytes = std::fs::read(&abs).ok();
            let binary = bytes.as_deref().is_some_and(is_binary);
            changed.push(ChangedFile {
                path: f.rel.clone(),
                size: f.size,
                binary,
            });
            if binary {
                continue;
            }
            if let Some(text) = bytes.as_deref().map(|b| String::from_utf8_lossy(b))
                && risks.len() < 6
                && let Some(risk) = marker_risk(&f.rel, &text)
            {
                risks.push(risk);
            }
            if f.size > 200 * 1024 {
                risks.push(Risk {
                    level: "medium".into(),
                    file: f.rel.clone(),
                    line: None,
                    reason: "单文件改动超过 200KB,难以人工复核".into(),
                    suggestion: "确认是否为生成物;若是,建议加入忽略或产物目录".into(),
                });
            }
        }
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
    let mut unverified = Vec::new();
    if latest.is_some() && !ran_tests {
        unverified.push("本轮改动后没有运行测试".into());
    }
    Ok(ReviewData {
        session_id: session_id.to_string(),
        checkpoint_id: latest.map(|c| c.id.clone()),
        created: latest.map(|c| c.created.clone()),
        changed,
        risks,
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
    fn marker_scan_reports_line_number() {
        let risk = marker_risk("a.rs", "fn a() {}\n// TODO: 收尾\n").unwrap();
        assert_eq!(risk.line, Some(2));
        assert_eq!(risk.level, "low");
        assert!(marker_risk("b.rs", "fn b() {}\n").is_none());
    }

    #[test]
    fn binary_detection_skips_text() {
        assert!(!is_binary(b"hello"));
        assert!(is_binary(&[0u8, 1, 2]));
    }
}
