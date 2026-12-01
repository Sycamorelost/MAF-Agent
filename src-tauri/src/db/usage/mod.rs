//! API 流转 · 用量统计(usage_record)读写。
//!
//! 拆分(§10.2.1 A 阶段):`record` 负责写入与掩码,`query` 负责聚合与明细;
//! 本文件仅做声明与再导出,调用方路径保持不变(`crate::db::usage::*`)。

mod query;
mod record;

pub use query::{
    SessionUsageStats, UsageEntry, UsageFilter, UsageGroup, UsageHour, UsageSummary,
    entries_all_filtered, entries_filtered, hourly_filtered, key_health_filtered, session_stats,
    summary_filtered, token_mix,
};
// 旧 days 口径入口保留(向后兼容;命令层统一走 *_filtered)。
#[allow(unused_imports)]
pub use query::{entries, hourly, key_health, summary};
#[cfg(test)]
pub use record::insert_on;
pub use record::{UsageRecord, mask_key, record_async};
