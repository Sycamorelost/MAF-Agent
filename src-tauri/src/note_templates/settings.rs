//! D-02 模板与周期笔记设置(周期生成默认关闭)。
//!
//! 设置落在 `data/note-template-settings.json`;文件缺失/损坏一律回退默认。

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

const CONFIG_FILE: &str = "note-template-settings.json";
pub const DEFAULT_DAILY_TEMPLATE: &str = "tpl-daily";
pub const DEFAULT_WEEKLY_TEMPLATE: &str = "tpl-weekly";
pub const DEFAULT_DAILY_TITLE: &str = "日记 {{date}}";
pub const DEFAULT_WEEKLY_TITLE: &str = "周记 {{week}}";

fn daily_template() -> String {
    DEFAULT_DAILY_TEMPLATE.into()
}

fn daily_title() -> String {
    DEFAULT_DAILY_TITLE.into()
}

fn weekly_template() -> String {
    DEFAULT_WEEKLY_TEMPLATE.into()
}

fn weekly_title() -> String {
    DEFAULT_WEEKLY_TITLE.into()
}

/// 周期笔记设置。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TemplateConfig {
    #[serde(default)]
    pub daily_enabled: bool,
    #[serde(default = "daily_template")]
    pub daily_template: String,
    #[serde(default = "daily_title")]
    pub daily_title: String,
    #[serde(default)]
    pub weekly_enabled: bool,
    #[serde(default = "weekly_template")]
    pub weekly_template: String,
    #[serde(default = "weekly_title")]
    pub weekly_title: String,
}

impl Default for TemplateConfig {
    fn default() -> Self {
        Self {
            daily_enabled: false,
            daily_template: daily_template(),
            daily_title: daily_title(),
            weekly_enabled: false,
            weekly_template: weekly_template(),
            weekly_title: weekly_title(),
        }
    }
}

impl TemplateConfig {
    /// 空模板 id / 空标题回落到默认值,避免生成无名笔记。
    pub fn normalized(mut self) -> Self {
        self.daily_template = self.daily_template.trim().to_string();
        if self.daily_template.is_empty() {
            self.daily_template = daily_template();
        }
        self.daily_title = self.daily_title.trim().to_string();
        if self.daily_title.is_empty() {
            self.daily_title = daily_title();
        }
        self.weekly_template = self.weekly_template.trim().to_string();
        if self.weekly_template.is_empty() {
            self.weekly_template = weekly_template();
        }
        self.weekly_title = self.weekly_title.trim().to_string();
        if self.weekly_title.is_empty() {
            self.weekly_title = weekly_title();
        }
        self
    }
}

pub fn config_path(data_dir: &Path) -> PathBuf {
    data_dir.join(CONFIG_FILE)
}

/// 读取设置;缺失/损坏回退默认(周期生成关闭)。
pub fn load_config(data_dir: &Path) -> TemplateConfig {
    std::fs::read_to_string(config_path(data_dir))
        .ok()
        .and_then(|text| serde_json::from_str::<TemplateConfig>(&text).ok())
        .map(TemplateConfig::normalized)
        .unwrap_or_default()
}

/// 保存设置;返回落盘后的规范化值。
pub fn save_config(data_dir: &Path, config: &TemplateConfig) -> Result<TemplateConfig, String> {
    std::fs::create_dir_all(data_dir).map_err(|e| format!("创建数据目录失败: {e}"))?;
    let config = config.clone().normalized();
    let text =
        serde_json::to_string_pretty(&config).map_err(|e| format!("序列化模板设置失败: {e}"))?;
    std::fs::write(config_path(data_dir), text).map_err(|e| format!("写入模板设置失败: {e}"))?;
    Ok(config)
}
