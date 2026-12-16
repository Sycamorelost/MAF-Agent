//! 文件服务:路径解析(无沙箱) / 备份回滚 / 读写与办公格式导出。

pub mod backup;
pub mod diagnostics_bundle;
pub mod docgen;
pub mod formats;
pub(crate) mod html_core;
pub mod impact;
pub mod paths;
pub mod review_rules;
pub mod secret_scan;
pub mod symbols;
pub mod text;
