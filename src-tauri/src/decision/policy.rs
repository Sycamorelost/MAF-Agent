//! 需求决策模式:单次任务 > 当前会话 > 全局默认。
//!
//! 全局默认存 `settings.json`(`decision_mode`),会话偏好在数据目录的
//! `decision-policy.json` 单独保存,避免把会话级偏好写进全局设置。
//! 单次任务的偏好只存在于 `DecisionStore` 的进程内映射,随 run 结束失效。

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// 需求决策模式。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DecisionMode {
    /// 智能询问:仅在关键方向选择上提供卡片。
    Smart,
    /// 自动决策:不再创建待决策卡,模型自行选择并说明假设。
    Auto,
}

impl DecisionMode {
    pub fn as_str(self) -> &'static str {
        match self {
            DecisionMode::Smart => "smart",
            DecisionMode::Auto => "auto",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value.trim() {
            "smart" => Some(DecisionMode::Smart),
            "auto" => Some(DecisionMode::Auto),
            _ => None,
        }
    }
}

/// 优先级:任务级 > 会话级 > 全局默认。
pub fn effective_mode(
    task: Option<DecisionMode>,
    session: Option<DecisionMode>,
    global: DecisionMode,
) -> DecisionMode {
    task.or(session).unwrap_or(global)
}

/// 全局默认(settings.json)。
pub fn global_mode() -> DecisionMode {
    DecisionMode::parse(&crate::settings::load().decision_mode).unwrap_or(DecisionMode::Smart)
}

/// 会话偏好文件。
#[derive(Debug, Default, Serialize, Deserialize)]
struct SessionPrefs {
    #[serde(default)]
    sessions: BTreeMap<String, String>,
}

fn prefs_path() -> PathBuf {
    crate::paths::data_dir().join("decision-policy.json")
}

fn load_at(path: &Path) -> SessionPrefs {
    let Ok(text) = fs::read_to_string(path) else {
        return SessionPrefs::default();
    };
    // 容忍手改文件带 BOM:解析失败时退回默认,不让偏好文件阻断聊天。
    serde_json::from_str(text.trim_start_matches('\u{feff}')).unwrap_or_default()
}

pub fn session_mode_at(path: &Path, session_id: &str) -> Option<DecisionMode> {
    load_at(path)
        .sessions
        .get(session_id)
        .and_then(|v| DecisionMode::parse(v))
}

pub fn set_session_mode_at(
    path: &Path,
    session_id: &str,
    mode: Option<DecisionMode>,
) -> Result<(), String> {
    let mut prefs = load_at(path);
    match mode {
        Some(m) => {
            prefs
                .sessions
                .insert(session_id.to_string(), m.as_str().into());
        }
        None => {
            prefs.sessions.remove(session_id);
        }
    }
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| format!("创建决策偏好目录失败: {e}"))?;
    }
    let text = serde_json::to_string_pretty(&prefs).map_err(|e| e.to_string())?;
    fs::write(path, text).map_err(|e| format!("保存决策偏好失败: {e}"))
}

/// 当前会话偏好(null = 跟随全局)。
pub fn session_mode(session_id: &str) -> Option<DecisionMode> {
    session_mode_at(&prefs_path(), session_id)
}

pub fn set_session_mode(session_id: &str, mode: Option<DecisionMode>) -> Result<(), String> {
    set_session_mode_at(&prefs_path(), session_id, mode)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_path(tag: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "maf-decision-policy-{tag}-{}.json",
            uuid::Uuid::new_v4()
        ))
    }

    #[test]
    fn priority_is_task_then_session_then_global() {
        assert_eq!(
            effective_mode(Some(DecisionMode::Auto), None, DecisionMode::Smart),
            DecisionMode::Auto
        );
        assert_eq!(
            effective_mode(None, Some(DecisionMode::Auto), DecisionMode::Smart),
            DecisionMode::Auto
        );
        assert_eq!(
            effective_mode(None, None, DecisionMode::Auto),
            DecisionMode::Auto
        );
        // 任务级 smart 可以覆盖会话级 auto(用户临时要求「这次让我选」)
        assert_eq!(
            effective_mode(
                Some(DecisionMode::Smart),
                Some(DecisionMode::Auto),
                DecisionMode::Auto
            ),
            DecisionMode::Smart
        );
    }

    #[test]
    fn session_pref_roundtrip_and_restore() {
        let path = temp_path("roundtrip");
        assert_eq!(session_mode_at(&path, "s1"), None);
        set_session_mode_at(&path, "s1", Some(DecisionMode::Auto)).unwrap();
        assert_eq!(session_mode_at(&path, "s1"), Some(DecisionMode::Auto));
        // 其他会话不受影响
        assert_eq!(session_mode_at(&path, "s2"), None);
        // 恢复询问 = 删除该会话键
        set_session_mode_at(&path, "s1", None).unwrap();
        assert_eq!(session_mode_at(&path, "s1"), None);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn corrupt_pref_file_falls_back_to_default() {
        let path = temp_path("corrupt");
        std::fs::write(&path, "{not json").unwrap();
        assert_eq!(session_mode_at(&path, "s1"), None);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn mode_parse_is_strict() {
        assert_eq!(DecisionMode::parse("smart"), Some(DecisionMode::Smart));
        assert_eq!(DecisionMode::parse(" auto "), Some(DecisionMode::Auto));
        assert_eq!(DecisionMode::parse("ask"), None);
    }
}
