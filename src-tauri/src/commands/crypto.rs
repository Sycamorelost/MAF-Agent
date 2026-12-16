//! W2.5 可选字段级加密设置(默认关闭)。
//!
//! 只处理记忆条目标题以外的正文字段:开启时把既有明文加密,关闭时还原明文,
//! 保证开关可逆;密钥由系统/派生密钥托管,命令与返回值都不含密钥内容。

use crate::db;
use crate::field_crypt::{self, EncryptionConfig, EncryptionStatus};
use crate::memory;

fn with_conn<T>(f: impl FnOnce(&rusqlite::Connection) -> Result<T, String>) -> Result<T, String> {
    let conn = db::conn().lock().map_err(|e| e.to_string())?;
    f(&conn)
}

/// 读取加密设置与当前加密覆盖情况。
#[tauri::command]
pub async fn encryption_settings_get() -> Result<EncryptionStatus, String> {
    let cfg = field_crypt::load_config(&crate::paths::data_dir());
    field_crypt::set_enabled(cfg.enabled);
    with_conn(|c| memory::crypt::status(c, cfg.enabled))
}

/// 保存加密设置:先同步既有记忆字段,成功后再落盘设置并刷新开关。
/// 同步失败会整体回滚,不会出现「设置已开但字段仍是明文」的半成品。
#[tauri::command]
pub async fn encryption_settings_save(
    config: EncryptionConfig,
) -> Result<EncryptionStatus, String> {
    with_conn(|c| memory::crypt::sweep(c, config.enabled).map(|_| ()))?;
    let saved = field_crypt::save_config(&crate::paths::data_dir(), &config)?;
    field_crypt::set_enabled(saved.enabled);
    with_conn(|c| memory::crypt::status(c, saved.enabled))
}
