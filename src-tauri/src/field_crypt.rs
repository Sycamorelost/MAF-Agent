//! W2.5 可选字段级加密(默认关闭)。
//!
//! 只作用于 `memory_entries.content` 与 `memory_entry_versions.content`:
//!   - 关闭时写入/读取逐字节不变(不加前缀、不改 SQL 过滤条件);
//!   - 开启后写入带 `enc:` 前缀的密文:Windows 走 DPAPI(用户级密钥,与
//!     `provider::keychain::value` 同一套实现),其他平台走 AES-256-GCM;
//!   - 读取按前缀自动识别,因此关闭开关后已加密字段仍可读,新写入恢复明文;
//!   - 密钥不落盘、不写日志,诊断信息只暴露布尔状态与计数。
//!
//! 渲染副本 `memory.md` 由条目生成,仍为明文(外部编辑入口),界面上明确提示。

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use serde::{Deserialize, Serialize};

/// 设置文件名(落在数据目录)。
const CONFIG_FILE: &str = "encryption-settings.json";
/// 密文前缀(与 `provider::keychain::value` 保持一致)。
const ENC_PREFIX: &str = "enc:";

/// 进程内开关缓存:启动时读取设置,保存设置时即时刷新。
static ENABLED: AtomicBool = AtomicBool::new(false);

/// 加密设置(`data/encryption-settings.json`),默认关闭。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EncryptionConfig {
    #[serde(default)]
    pub enabled: bool,
}

/// 设置页展示的状态(不含任何密钥内容)。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EncryptionStatus {
    pub enabled: bool,
    /// 已加密的记忆条目正文条数。
    pub encrypted: usize,
    /// 记忆条目总数。
    pub total: usize,
}

pub fn config_path(data_dir: &Path) -> PathBuf {
    data_dir.join(CONFIG_FILE)
}

/// 读取设置;文件缺失/损坏一律回退默认(关闭)。
pub fn load_config(data_dir: &Path) -> EncryptionConfig {
    std::fs::read_to_string(config_path(data_dir))
        .ok()
        .and_then(|t| serde_json::from_str::<EncryptionConfig>(&t).ok())
        .unwrap_or_default()
}

/// 保存设置(只落盘,不改变运行时开关;调用方负责 `set_enabled`)。
pub fn save_config(data_dir: &Path, cfg: &EncryptionConfig) -> Result<EncryptionConfig, String> {
    std::fs::create_dir_all(data_dir).map_err(|e| format!("创建数据目录失败: {e}"))?;
    let text = serde_json::to_string_pretty(cfg).map_err(|e| format!("序列化加密设置失败: {e}"))?;
    std::fs::write(config_path(data_dir), text).map_err(|e| format!("写入加密设置失败: {e}"))?;
    Ok(*cfg)
}

/// 启动初始化:读取设置并填充缓存(必须在 db 初始化与记忆迁移之前)。
pub fn init(data_dir: &Path) {
    let cfg = load_config(data_dir);
    set_enabled(cfg.enabled);
}

pub fn set_enabled(value: bool) {
    ENABLED.store(value, Ordering::Relaxed);
}

/// 当前是否开启加密。
pub fn enabled() -> bool {
    #[cfg(test)]
    if let Some(v) = TEST_ENABLED.with(|c| c.get()) {
        return v;
    }
    ENABLED.load(Ordering::Relaxed)
}

/// 值是否已加密(带 `enc:` 前缀)。
pub fn is_encrypted(value: &str) -> bool {
    value.trim_start().starts_with(ENC_PREFIX)
}

/// 写入前处理:关闭时原样返回(逐字节不变);已带前缀的视为已加密,不重复加密。
pub fn protect(plain: &str) -> Result<String, String> {
    protect_with(enabled(), plain)
}

pub(crate) fn protect_with(on: bool, plain: &str) -> Result<String, String> {
    if !on || plain.is_empty() || is_encrypted(plain) {
        return Ok(plain.to_string());
    }
    crate::provider::keychain::encrypt_value(plain)
}

/// 读取后处理:未带前缀视为明文原样返回;带前缀才解密,
/// 错密钥/密文损坏返回错误而不是静默给出空值。
pub fn reveal(stored: &str) -> Result<String, String> {
    if !is_encrypted(stored) {
        return Ok(stored.to_string());
    }
    crate::provider::keychain::decrypt_value(stored)
}

// ---------------- 测试专用开关(线程级,避免并行用例互相干扰) ----------------

#[cfg(test)]
thread_local! {
    static TEST_ENABLED: std::cell::Cell<Option<bool>> = const { std::cell::Cell::new(None) };
}

/// 仅在测试中临时覆盖开关:同线程内生效,退出后恢复。
#[cfg(test)]
pub(crate) fn with_enabled<R>(on: bool, f: impl FnOnce() -> R) -> R {
    let prev = TEST_ENABLED.with(|c| c.replace(Some(on)));
    let out = f();
    TEST_ENABLED.with(|c| c.set(prev));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let p =
            std::env::temp_dir().join(format!("maf-enc-{name}-{}", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn disabled_is_byte_identical() {
        let plain = "统一用 pnpm;不要把密钥写进日志";
        assert_eq!(protect_with(false, plain).unwrap(), plain);
        assert_eq!(reveal(plain).unwrap(), plain, "明文读取不做任何改写");
        assert!(!is_encrypted(plain));
    }

    #[test]
    fn enabled_roundtrip_and_prefix() {
        let plain = "记忆正文:项目采用 Tauri 2 + React";
        let stored = protect_with(true, plain).unwrap();
        assert!(is_encrypted(&stored), "开启后写入必须带 enc: 前缀");
        assert_ne!(stored, plain);
        assert_eq!(reveal(&stored).unwrap(), plain, "加密必须可逆");
        assert_eq!(
            protect_with(true, &stored).unwrap(),
            stored,
            "已加密值不重复加密"
        );
        assert_eq!(protect_with(true, "").unwrap(), "", "空值不加密");
    }

    #[test]
    fn corrupted_ciphertext_errors() {
        let err = reveal("enc:!!!not-base64!!!").unwrap_err();
        assert!(!err.is_empty(), "错密钥/损坏必须返回可读错误");
        assert!(reveal("enc:").is_err(), "空密文视为损坏");
    }

    #[test]
    fn config_defaults_to_disabled() {
        let data = temp("cfg");
        let cfg = load_config(&data);
        assert!(!cfg.enabled, "默认关闭");
        assert!(!config_path(&data).exists(), "缺失时不落盘");

        let saved = save_config(&data, &EncryptionConfig { enabled: true }).unwrap();
        assert!(saved.enabled);
        assert!(
            with_enabled(true, enabled),
            "线程级开关覆盖对读取路径立即生效"
        );
        assert!(load_config(&data).enabled, "设置可读回");
        assert_eq!(load_config(&data), saved);
    }

    #[test]
    fn broken_config_falls_back_to_disabled() {
        let data = temp("broken");
        std::fs::write(config_path(&data), "{not-json").unwrap();
        assert!(!load_config(&data).enabled);
    }
}
