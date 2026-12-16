//! D-01 版本历史设置(默认关闭自动快照)。
//!
//! 设置落在 `data/version-settings.json`;文件缺失/损坏一律回退默认。
//! 关闭时仅保留手动快照入口,行为与旧版本一致。

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// 设置文件名。
const CONFIG_FILE: &str = "version-settings.json";
/// 默认保留份数。
pub const DEFAULT_KEEP: usize = 30;
/// 默认最短快照间隔(分钟);间隔内仅在体积变化明显时补一次。
pub const DEFAULT_INTERVAL_MIN: u64 = 5;
/// 最短间隔内的体积变化阈值(字节),超过则忽略时间节流。
pub const SIZE_TRIGGER_BYTES: i64 = 8 * 1024;

fn default_keep() -> usize {
    DEFAULT_KEEP
}

fn default_interval() -> u64 {
    DEFAULT_INTERVAL_MIN
}

/// 版本历史设置。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VersionConfig {
    /// 保存时自动快照(默认关闭,符合「新增开关默认关闭」约束)。
    #[serde(default)]
    pub auto_snapshot: bool,
    /// 每个文档保留的版本份数。
    #[serde(default = "default_keep")]
    pub keep: usize,
    /// 两次自动快照的最短间隔(分钟)。
    #[serde(default = "default_interval")]
    pub min_interval_minutes: u64,
}

impl Default for VersionConfig {
    fn default() -> Self {
        Self {
            auto_snapshot: false,
            keep: DEFAULT_KEEP,
            min_interval_minutes: DEFAULT_INTERVAL_MIN,
        }
    }
}

impl VersionConfig {
    /// 修正非法值,避免 0 份/0 分钟导致每次都清理或每次保存都快照。
    pub fn normalized(mut self) -> Self {
        self.keep = self.keep.clamp(1, 200);
        self.min_interval_minutes = self.min_interval_minutes.clamp(1, 24 * 60);
        self
    }
}

pub fn config_path(data_dir: &Path) -> PathBuf {
    data_dir.join(CONFIG_FILE)
}

/// 读取设置;缺失/损坏回退默认(自动快照关闭)。
pub fn load_config(data_dir: &Path) -> VersionConfig {
    std::fs::read_to_string(config_path(data_dir))
        .ok()
        .and_then(|t| serde_json::from_str::<VersionConfig>(&t).ok())
        .map(VersionConfig::normalized)
        .unwrap_or_default()
}

/// 保存设置;返回落盘后的规范化值。
pub fn save_config(data_dir: &Path, cfg: &VersionConfig) -> Result<VersionConfig, String> {
    std::fs::create_dir_all(data_dir).map_err(|e| format!("创建数据目录失败: {e}"))?;
    let cfg = cfg.clone().normalized();
    let text =
        serde_json::to_string_pretty(&cfg).map_err(|e| format!("序列化版本设置失败: {e}"))?;
    std::fs::write(config_path(data_dir), text).map_err(|e| format!("写入版本设置失败: {e}"))?;
    Ok(cfg)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!(
            "maf-docver-cfg-{name}-{}",
            uuid::Uuid::new_v4().simple()
        ));
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn defaults_to_disabled() {
        let dir = temp("default");
        let cfg = load_config(&dir);
        assert!(!cfg.auto_snapshot, "自动快照默认关闭");
        assert_eq!(cfg.keep, DEFAULT_KEEP);
        assert_eq!(cfg.min_interval_minutes, DEFAULT_INTERVAL_MIN);
        assert!(!config_path(&dir).exists(), "缺失时不落盘");
    }

    #[test]
    fn save_normalizes_and_roundtrips() {
        let dir = temp("roundtrip");
        let saved = save_config(
            &dir,
            &VersionConfig {
                auto_snapshot: true,
                keep: 0,
                min_interval_minutes: 0,
            },
        )
        .unwrap();
        assert_eq!(saved.keep, 1, "保留份数下限为 1");
        assert_eq!(saved.min_interval_minutes, 1, "间隔下限为 1 分钟");
        assert!(load_config(&dir).auto_snapshot);
        assert_eq!(load_config(&dir), saved);
    }

    #[test]
    fn broken_config_falls_back_to_default() {
        let dir = temp("broken");
        std::fs::write(config_path(&dir), "{not-json").unwrap();
        assert_eq!(load_config(&dir), VersionConfig::default());
    }
}
