//! N5:项目规则来源查询(只读,供会话头「规则」徽标展示)。

use serde::Serialize;

use crate::project_rules;

#[derive(Serialize)]
pub struct RulesInfo {
    /// 工作区根(绝对路径);未绑定工作区时为 None。
    pub root: Option<String>,
    /// 浅 → 深排列的规则来源(含因预算未注入的条目)。
    pub sources: Vec<project_rules::RuleSource>,
    /// 注入总预算(字符),供前端展示占比。
    pub budget: usize,
}

/// 查询当前会话会注入哪些规则文件。
#[tauri::command]
pub async fn rules_inspect(session_id: Option<String>) -> Result<RulesInfo, String> {
    let info = project_rules::inspect(session_id.as_deref());
    Ok(match info {
        Some((root, sources)) => RulesInfo {
            root: Some(root),
            sources,
            budget: 32 * 1024,
        },
        None => RulesInfo {
            root: None,
            sources: Vec::new(),
            budget: 32 * 1024,
        },
    })
}
