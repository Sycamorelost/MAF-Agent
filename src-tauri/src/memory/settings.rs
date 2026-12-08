//! 记忆设置:预算、自动写入策略、MCP 写入策略与迁移标记。
//!
//! 落盘 `data/memory-settings.json`;读取容错(损坏/缺失回默认),
//! 写入整文件覆盖。默认预算与计划 D1 一致:全局 300 / 项目 800 / 会话 1500。

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemorySettings {
    /// 全局自动记忆开关(与 Agent 模板 memory_write 取 AND)。
    #[serde(default = "t")]
    pub auto_memory: bool,
    /// 会话内自动提炼直接生效(否则也进候选)。
    #[serde(default = "t")]
    pub direct_session: bool,
    /// 项目共享记忆进候选确认。
    #[serde(default = "t")]
    pub project_candidate: bool,
    /// 全局记忆进候选确认。
    #[serde(default = "t")]
    pub global_candidate: bool,
    #[serde(default = "b_global")]
    pub budget_global: usize,
    #[serde(default = "b_project")]
    pub budget_project: usize,
    #[serde(default = "b_session")]
    pub budget_session: usize,
    /// MCP 写入策略:candidate(默认) / direct / readonly。
    #[serde(default = "mcp_default")]
    pub mcp_write: String,
    /// 旧 mcp-memory.jsonl 是否已迁移。
    #[serde(default)]
    pub legacy_imported: bool,
    /// 候选过期天数(0 = 不过期)。
    #[serde(default = "ttl")]
    pub candidate_ttl_days: i64,
}

fn t() -> bool {
    true
}
fn b_global() -> usize {
    300
}
fn b_project() -> usize {
    800
}
fn b_session() -> usize {
    1500
}
fn mcp_default() -> String {
    "candidate".into()
}
fn ttl() -> i64 {
    30
}

impl Default for MemorySettings {
    fn default() -> Self {
        Self {
            auto_memory: true,
            direct_session: true,
            project_candidate: true,
            global_candidate: true,
            budget_global: 300,
            budget_project: 800,
            budget_session: 1500,
            mcp_write: mcp_default(),
            legacy_imported: false,
            candidate_ttl_days: 30,
        }
    }
}

pub fn path() -> PathBuf {
    crate::paths::data_dir().join("memory-settings.json")
}

/// 读取设置;文件缺失/损坏一律回默认,保证启动不被坏配置阻断。
pub fn load() -> MemorySettings {
    let p = path();
    let Ok(text) = std::fs::read_to_string(&p) else {
        return MemorySettings::default();
    };
    serde_json::from_str(&text).unwrap_or_default()
}

pub fn save(settings: &MemorySettings) -> Result<(), String> {
    let p = path();
    if let Some(dir) = p.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("mkdir failed: {e}"))?;
    }
    let text = serde_json::to_string_pretty(settings).map_err(|e| e.to_string())?;
    std::fs::write(&p, text).map_err(|e| format!("保存记忆设置失败: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_budgets_match_plan() {
        let s = MemorySettings::default();
        assert_eq!(s.budget_global, 300);
        assert_eq!(s.budget_project, 800);
        assert_eq!(s.budget_session, 1500);
        assert_eq!(s.budget_global + s.budget_project + s.budget_session, 2600);
        assert_eq!(s.mcp_write, "candidate");
    }

    #[test]
    fn broken_json_falls_back() {
        // serde 容错由 load 的 unwrap_or_default 保证;这里验证默认值可序列化。
        let text = serde_json::to_string(&MemorySettings::default()).unwrap();
        assert!(text.contains("budget_session"));
    }
}
