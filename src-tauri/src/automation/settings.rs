//! 自动化总开关与运行保留策略(`<数据目录>/automation-settings.json`)。
//!
//! 默认关闭:不启动调度、不注册文件监听;打开后才开始执行用户创建的本地计划。

use std::path::Path;

use serde::{Deserialize, Serialize};

/// 设置文件名(落在数据目录)。
const CONFIG_FILE: &str = "automation-settings.json";

/// 默认每个计划保留的运行记录条数。
pub const DEFAULT_KEEP_RUNS: usize = 50;

fn default_keep_runs() -> usize {
    DEFAULT_KEEP_RUNS
}

fn default_tick_secs() -> u64 {
    20
}

fn default_deadline_notify() -> bool {
    // B7:任务截止提醒默认开启;即便自动化总开关关闭,这条也独立工作。
    true
}

/// 本地自动化设置。`enabled` 默认 false。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AutomationConfig {
    /// 总开关;关闭后不调度、不监听文件。
    #[serde(default)]
    pub enabled: bool,
    /// 运行失败或补跑完成时是否发系统通知。
    #[serde(default = "default_notify")]
    pub notify: bool,
    /// 每个计划保留的运行记录条数(1–500)。
    #[serde(default = "default_keep_runs")]
    pub keep_runs: usize,
    /// 调度轮询间隔(秒,5–300)。
    #[serde(default = "default_tick_secs")]
    pub tick_secs: u64,
    /// 任务截止提醒(B5):独立开关,默认开启,不跟随 `enabled`。
    #[serde(default = "default_deadline_notify")]
    pub deadline_notify: bool,
}

fn default_notify() -> bool {
    true
}

impl Default for AutomationConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            notify: true,
            keep_runs: DEFAULT_KEEP_RUNS,
            tick_secs: default_tick_secs(),
            deadline_notify: default_deadline_notify(),
        }
    }
}

/// 收敛非法输入,保证前端/手改配置不会让调度失控。
pub fn normalize(mut cfg: AutomationConfig) -> AutomationConfig {
    cfg.keep_runs = cfg.keep_runs.clamp(1, 500);
    cfg.tick_secs = cfg.tick_secs.clamp(5, 300);
    cfg
}

/// 读取设置;文件缺失或损坏回退默认(默认关闭)。
pub fn load(data_dir: &Path) -> AutomationConfig {
    std::fs::read_to_string(data_dir.join(CONFIG_FILE))
        .ok()
        .and_then(|t| serde_json::from_str::<AutomationConfig>(&t).ok())
        .map(normalize)
        .unwrap_or_default()
}

/// 保存设置,返回收敛后的值。
pub fn save(data_dir: &Path, cfg: &AutomationConfig) -> Result<AutomationConfig, String> {
    let cfg = normalize(cfg.clone());
    std::fs::create_dir_all(data_dir).map_err(|e| format!("创建数据目录失败: {e}"))?;
    let text =
        serde_json::to_string_pretty(&cfg).map_err(|e| format!("序列化自动化设置失败: {e}"))?;
    std::fs::write(data_dir.join(CONFIG_FILE), text)
        .map_err(|e| format!("写入自动化设置失败: {e}"))?;
    Ok(cfg)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "myagent-automation-{name}-{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn defaults_are_off_and_clamped() {
        let cfg = AutomationConfig::default();
        assert!(!cfg.enabled);
        assert_eq!(cfg.keep_runs, DEFAULT_KEEP_RUNS);
        // B7:截止提醒默认开启,不跟随总开关
        assert!(cfg.deadline_notify);
        let clamped = normalize(AutomationConfig {
            enabled: true,
            notify: false,
            keep_runs: 0,
            tick_secs: 1,
            deadline_notify: false,
        });
        assert_eq!(clamped.keep_runs, 1);
        assert_eq!(clamped.tick_secs, 5);
        assert!(!clamped.deadline_notify);
    }

    #[test]
    fn save_load_roundtrip_and_corrupt_fallback() {
        let dir = temp_dir("settings");
        let cfg = AutomationConfig {
            enabled: true,
            notify: false,
            keep_runs: 12,
            tick_secs: 30,
            deadline_notify: false,
        };
        assert_eq!(save(&dir, &cfg).unwrap(), cfg);
        assert_eq!(load(&dir), cfg);
        std::fs::write(dir.join(CONFIG_FILE), "{broken").unwrap();
        assert!(!load(&dir).enabled);
        // 损坏回退默认:截止提醒开
        assert!(load(&dir).deadline_notify);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
