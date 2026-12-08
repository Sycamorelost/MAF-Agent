//! `math_check`：建模产物的机械校验入口（S1-5 / S1-6 / S1-7）。
//!
//! 一个工具承载多类校验，避免工具面继续膨胀（S4 的收敛目标）：
//! `symbols` 符号与量纲、`contract` 数据契约、`numeric` 数值容差、`stat` 统计检验、
//! `manifest` 复现清单、`template` 模型模板、`competition` 赛事三段 gate。
//!
//! 所有结论都是「通过 / 阻断 / 无法判定」三种，判不出来时明说原因，不伪造结论。

use std::path::Path;

use serde_json::Value;

use crate::modeling::templates;

use checks::{contract_action, numeric_action, stat_action, symbols_action};
use report::manifest_action;

mod checks;
mod report;

#[cfg(test)]
mod tests;

/// 读取工作区内的文本文件。
fn read_text(root: &Path, raw: &str) -> Result<String, String> {
    let abs = crate::fs::paths::ensure_within(root, Path::new(raw))?;
    if !abs.is_file() {
        return Err(format!("文件不存在：{raw}"));
    }
    let meta = std::fs::metadata(&abs).map_err(|e| format!("读取文件信息失败 `{raw}`: {e}"))?;
    if meta.len() > 4 * 1024 * 1024 {
        return Err(format!("文本文件超过 4 MiB 上限：{raw}"));
    }
    std::fs::read_to_string(&abs).map_err(|e| format!("读取文件失败 `{raw}`: {e}"))
}

fn string_list(args: &Value, key: &str) -> Vec<String> {
    args.get(key)
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default()
}

/// 执行校验入口。
pub(super) fn exec(args: &Value, session_id: Option<&str>) -> (String, bool) {
    let action = args
        .get("action")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    if action.is_empty() {
        return (
            "[math_check] 缺少 action；可选值：symbols / contract / numeric / stat / manifest / template / competition"
                .into(),
            false,
        );
    }
    let root = match crate::fs::paths::resolve_workspace_root(session_id) {
        Ok(v) => v,
        Err(e) => return (format!("[math_check] status=rejected\n[error] {e}"), false),
    };
    match action.as_str() {
        "symbols" => symbols_action(args, &root),
        "contract" => contract_action(args, &root),
        "numeric" => numeric_action(args, &root),
        "stat" => stat_action(args, &root),
        "manifest" => manifest_action(args, &root),
        "template" => {
            let id = args.get("template").and_then(Value::as_str).unwrap_or("");
            if id.trim().is_empty() {
                return (
                    format!("[math_check] action=template\n{}", templates::list()),
                    true,
                );
            }
            match templates::render(id) {
                Ok(text) => (
                    format!("[math_check] action=template status=ok\n{text}"),
                    true,
                ),
                Err(e) => (
                    format!("[math_check] action=template status=failed\n[error] {e}"),
                    false,
                ),
            }
        }
        "competition" => {
            let id = args.get("contest").and_then(Value::as_str).unwrap_or("");
            if id.trim().is_empty() {
                return (
                    format!(
                        "[math_check] action=competition status=failed\n[error] 缺少 contest；可选：cse / mcm / grader"
                    ),
                    false,
                );
            }
            match templates::competition(id) {
                Ok(text) => (
                    format!("[math_check] action=competition status=ok\n{text}"),
                    true,
                ),
                Err(e) => (
                    format!("[math_check] action=competition status=failed\n[error] {e}"),
                    false,
                ),
            }
        }
        other => (
            format!(
                "[math_check] status=rejected\n[error] 不支持的 action `{other}`；可选值：symbols / contract / numeric / stat / manifest / template / competition"
            ),
            false,
        ),
    }
}
