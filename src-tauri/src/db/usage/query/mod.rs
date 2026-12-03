//! usage_record 查询与聚合(API 流转 · 用量统计)。
//!
//! 口径(与设置页说明一致):
//!   total_tokens = input + output(reasoning 已含在 output 内,单独展示不重复相加)
//!   cost         = (input - cached) × miss_price + cached × hit_price + output × output_price
//!   currency     = CNY;USD 来源按快照内 fx_rate 换算并标注
//!   coverage     = 有定价的成功请求 / 成功请求
//!   缓存三态     = 命中(cached)/ 未命中(uncached_input_tokens)/ 未知(厂商未上报);
//!                  未命中由解析层落库,聚合只求和,不再用 MAX(input - cached, 0) 推断;
//!                  命中与未命中用同一条件(已上报缓存的成功请求),未知不进分母。
//!
//! 成本一律用纳元(1e-9 元)聚合;旧记录只有微元 cost_micro 时按 ×1000 兜底,
//! 保证历史数字不跳变、聚合不丢精度。
//!
//! 拆分:`totals` 负责总览聚合,`entries` 负责明细与 Key 健康度,`hourly` 负责热力图,
//! `tokens` 负责复算输入;本文件保留共享类型与聚合入口(summary)。

#[cfg(test)]
mod cache_tests;
mod entries;
mod hourly;
#[cfg(test)]
mod tests;
mod tokens;
mod totals;

pub use entries::{
    UsageEntry, entries, entries_all_filtered, entries_filtered, key_health, key_health_filtered,
};
pub use hourly::{UsageHour, hourly, hourly_filtered};
pub use tokens::token_mix;

use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};

use crate::db;

use super::record::now_secs;

/// 有效成本表达式:新记录走 cost_nano,旧记录回退 cost_micro × 1000。
const COST: &str = "COALESCE(cost_nano, cost_micro * 1000)";

/// 统计筛选:时间区间(半开 `[since, until)`)+ 本地小时段(含端点)。
#[derive(Debug, Clone, Copy)]
pub struct UsageFilter {
    pub since: i64,
    pub until: Option<i64>,
    pub hour_from: Option<u32>,
    pub hour_to: Option<u32>,
}

impl UsageFilter {
    /// 近 days 天(与旧命令参数 days 行为一致)。
    #[allow(dead_code)] // 旧签名保留,便于调用方按 days 口径使用
    pub fn from_days(days: u32) -> Self {
        Self {
            since: since_secs(days),
            until: None,
            hour_from: None,
            hour_to: None,
        }
    }

    /// `from` 优先于 days;`to` 为 None 表示至今。
    pub fn new(
        days: u32,
        from: Option<i64>,
        to: Option<i64>,
        hour_from: Option<u32>,
        hour_to: Option<u32>,
    ) -> Self {
        Self {
            since: from.unwrap_or_else(|| since_secs(days)),
            until: to,
            hour_from,
            hour_to,
        }
    }

    /// 时段筛选只在起止都提供时生效;值夹到 `0..=23`。
    pub fn effective_hours(&self) -> Option<(i64, i64)> {
        let from = i64::from(self.hour_from?.min(23));
        let to = i64::from(self.hour_to?.min(23));
        Some((from, to))
    }

    /// SQL 绑定参数 `(since, until, hour_from, hour_to)`,与 `FILTER_SQL` 的 ?1..?4 对齐。
    fn sql_params(&self) -> (i64, Option<i64>, Option<i64>, Option<i64>) {
        match self.effective_hours() {
            Some((from, to)) => (self.since, self.until, Some(from), Some(to)),
            None => (self.since, self.until, None, None),
        }
    }
}

/// 时间区间 + 本地时段的公共 SQL 片段(参数 ?2 = until,?3/?4 = 小时段)。
/// 时段跨零点时按「>= from 或 <= to」理解(from > to 视为跨夜窗口)。
pub(crate) const FILTER_SQL: &str = " AND (?2 IS NULL OR created_at < ?2) AND (?3 IS NULL OR ?4 IS NULL OR (CASE WHEN ?3 <= ?4 THEN CAST(strftime('%H', created_at, 'unixepoch', 'localtime') AS INTEGER) BETWEEN ?3 AND ?4 ELSE CAST(strftime('%H', created_at, 'unixepoch', 'localtime') AS INTEGER) >= ?3 OR CAST(strftime('%H', created_at, 'unixepoch', 'localtime') AS INTEGER) <= ?4 END))";

/// 聚合总览。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UsageTotals {
    pub requests: i64,
    pub tokens: i64,
    pub failed: i64,
    pub rate_limited: i64,
    pub avg_first_token_ms: Option<i64>,
    /// 总成本(纳元,1e-9 元);未计价请求不计入
    pub cost_nano: i64,
    /// 成功请求数(coverage 分母)
    pub successful_requests: i64,
    /// 成功且有定价的请求数
    pub costed_requests: i64,
    /// 成功但未计价的请求数
    pub uncosted_requests: i64,
    /// 计价覆盖率 0..1(无成功请求时为 0)
    pub cost_coverage: f64,
    /// 成功请求输入合计
    pub input_tokens: i64,
    /// 成功请求输出合计(含思考 token)
    pub output_tokens: i64,
    /// 命中输入(仅 cached_tokens 非空的成功请求)
    pub cached_tokens: i64,
    /// 未命中输入 = Σ uncached_input_tokens(仅已上报缓存的成功请求)
    pub uncached_input_tokens: i64,
    /// 成功但厂商未上报 cached_tokens 的请求数(未知 ≠ 0 命中)
    pub cache_unknown_requests: i64,
    /// 缓存命中 Token 占比 = cached / (cached + uncached),分母 0 → 0.0
    pub cache_hit_rate: f64,
    /// 缓存命中(cached > 0)的成功请求数
    pub hit_requests: i64,
    /// 已上报缓存的成功请求数(请求命中率分母)
    pub reported_requests: i64,
    /// 请求命中率 = hit_requests / reported_requests,分母 0 → 0.0
    pub request_hit_rate: f64,
    /// 旧口径(cache_mode = legacy)的成功请求数:数值沿用回填值,不重算
    pub legacy_requests: i64,
}

/// 一个分组(按模型 / provider / Key / 助手)。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UsageGroup {
    /// 分组键(model_id / provider_id / slot 号 / agent_id;其他桶为 `__other__`)
    pub key: String,
    /// 供展示的名字(模型名 / 服务商名 / Key 备注 / 助手名)
    pub name: String,
    /// 仅 Key 维度携带:槽位号
    pub slot_id: Option<i64>,
    /// 仅 Key 维度携带:是否为当前冷却中的槽位
    pub cooling: bool,
    pub requests: i64,
    pub tokens: i64,
    pub failed: i64,
    pub rate_limited: i64,
    pub avg_first_token_ms: Option<i64>,
    /// 该分组成本(纳元)
    pub cost_nano: i64,
    /// 该分组成功但未计价的请求数
    pub uncosted_requests: i64,
    /// 该分组命中输入 token(口径同总览)
    pub cached_tokens: i64,
    /// 该分组未命中输入 token(口径同总览)
    pub uncached_input_tokens: i64,
    /// 该分组厂商未上报缓存的成功请求数(未知 ≠ 0 命中)
    pub cache_unknown_requests: i64,
    /// 该分组缓存命中(cached > 0)的成功请求数
    pub hit_requests: i64,
    /// 该分组已上报缓存的成功请求数(请求命中率分母)
    pub reported_requests: i64,
}

/// 归因汇总(总览 + 分组)。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct UsageSummary {
    pub totals: UsageTotals,
    pub groups: Vec<UsageGroup>,
}

/// 会话级用量统计(聊天页标题展示)。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SessionUsageStats {
    pub requests: i64,
    pub input_tokens: i64,
    pub output_tokens: i64,
    pub cached_tokens: i64,
    pub uncached_tokens: i64,
    pub total_tokens: i64,
    pub cache_unknown_requests: i64,
    /// 缓存命中(cached > 0)的成功请求数
    pub hit_requests: i64,
    /// 已上报缓存的成功请求数(请求命中率分母)
    pub reported_requests: i64,
}

/// 时间下界(秒):now - days*86400。
pub(crate) fn since_secs(days: u32) -> i64 {
    now_secs() - (days.max(1) as i64) * 86_400
}

/// 按维度聚合(给定连接)。
/// dimension: "model" | "provider" | "key" | "agent"。
///
/// 分组取前 50;若超过 50 个分类,追加「其他」桶(总数减前 50 之和),
/// 保证 Σ分组 = 总览,避免用户看到"分组加不起来"。
pub fn summary_on(
    conn: &Connection,
    dimension: &str,
    filter: &UsageFilter,
) -> rusqlite::Result<UsageSummary> {
    let (since, until, hour_from, hour_to) = filter.sql_params();
    let totals = totals::totals_on(conn, filter)?;

    let (key_expr, name_expr) = match dimension {
        "provider" => ("provider_id", "COALESCE(provider_name, provider_id)"),
        "key" => (
            "CAST(slot_id AS TEXT)",
            "COALESCE(NULLIF(slot_label,''), '槽位 ' || slot_id)",
        ),
        "agent" => (
            "COALESCE(NULLIF(agent_id,''), 'none')",
            "COALESCE(NULLIF(agent_name,''), NULLIF(agent_id,''), '未绑定助手')",
        ),
        _ => ("model_id", "model_id"),
    };
    let sql = format!(
        "SELECT {key_expr} AS k, {name_expr} AS nm,
                COUNT(*),
                COALESCE(SUM(COALESCE(total_tokens,
                     COALESCE(input_tokens, 0) + COALESCE(output_tokens, 0))), 0),
                SUM(CASE WHEN status <> 'success' THEN 1 ELSE 0 END),
                SUM(CASE WHEN status = 'rate_limited' THEN 1 ELSE 0 END),
                CAST(AVG(CASE WHEN status = 'success' THEN first_token_ms END) AS INTEGER),
                COALESCE(SUM({COST}), 0),
                SUM(CASE WHEN status = 'success' AND {COST} IS NULL THEN 1 ELSE 0 END),
                COALESCE(SUM(CASE WHEN status = 'success' AND cached_tokens IS NOT NULL
                                  THEN cached_tokens ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN status = 'success' AND cached_tokens IS NOT NULL
                                  THEN COALESCE(uncached_input_tokens, 0) ELSE 0 END), 0),
                SUM(CASE WHEN status = 'success' AND cached_tokens IS NULL THEN 1 ELSE 0 END),
                SUM(CASE WHEN status = 'success' AND cached_tokens IS NOT NULL THEN 1 ELSE 0 END),
                SUM(CASE WHEN status = 'success' AND cached_tokens IS NOT NULL AND cached_tokens > 0
                         THEN 1 ELSE 0 END)
         FROM usage_record WHERE created_at >= ?1{FILTER_SQL}
         GROUP BY k ORDER BY 4 DESC, 3 DESC LIMIT 51"
    );
    let mut stmt = conn.prepare(&sql)?;
    let mut groups = stmt
        .query_map(params![since, until, hour_from, hour_to], |r| {
            let key: String = r.get(0)?;
            let name: String = r.get(1)?;
            let slot_id = if dimension == "key" {
                key.parse::<i64>().ok()
            } else {
                None
            };
            Ok(UsageGroup {
                key,
                name,
                slot_id,
                cooling: false,
                requests: r.get(2)?,
                tokens: r.get(3)?,
                failed: r.get::<_, Option<i64>>(4)?.unwrap_or(0),
                rate_limited: r.get::<_, Option<i64>>(5)?.unwrap_or(0),
                avg_first_token_ms: r.get(6)?,
                cost_nano: r.get(7)?,
                uncosted_requests: r.get::<_, Option<i64>>(8)?.unwrap_or(0),
                cached_tokens: r.get::<_, Option<i64>>(9)?.unwrap_or(0),
                uncached_input_tokens: r.get::<_, Option<i64>>(10)?.unwrap_or(0),
                cache_unknown_requests: r.get::<_, Option<i64>>(11)?.unwrap_or(0),
                reported_requests: r.get::<_, Option<i64>>(12)?.unwrap_or(0),
                hit_requests: r.get::<_, Option<i64>>(13)?.unwrap_or(0),
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    if groups.len() > 50 {
        groups.truncate(50);
        let sum = |f: fn(&UsageGroup) -> i64| groups.iter().map(f).sum::<i64>();
        groups.push(UsageGroup {
            key: "__other__".into(),
            name: "其他".into(),
            slot_id: None,
            cooling: false,
            requests: totals.requests - sum(|g| g.requests),
            tokens: totals.tokens - sum(|g| g.tokens),
            failed: totals.failed - sum(|g| g.failed),
            rate_limited: totals.rate_limited - sum(|g| g.rate_limited),
            avg_first_token_ms: None,
            cost_nano: totals.cost_nano - sum(|g| g.cost_nano),
            uncosted_requests: totals.uncosted_requests - sum(|g| g.uncosted_requests),
            cached_tokens: totals.cached_tokens - sum(|g| g.cached_tokens),
            uncached_input_tokens: totals.uncached_input_tokens - sum(|g| g.uncached_input_tokens),
            cache_unknown_requests: totals.cache_unknown_requests
                - sum(|g| g.cache_unknown_requests),
            hit_requests: totals.hit_requests - sum(|g| g.hit_requests),
            reported_requests: totals.reported_requests - sum(|g| g.reported_requests),
        });
    }

    Ok(UsageSummary { totals, groups })
}

/// 汇总(全局连接)。dimension: model | provider | key | agent。
#[allow(dead_code)] // 旧签名保留(内部即 from_days 口径)
pub fn summary(dimension: &str, days: u32) -> Result<UsageSummary, String> {
    summary_filtered(dimension, &UsageFilter::from_days(days))
}

/// 带筛选的汇总(全局连接)。
pub fn summary_filtered(dimension: &str, filter: &UsageFilter) -> Result<UsageSummary, String> {
    let conn = db::conn().lock().unwrap_or_else(|e| e.into_inner());
    summary_on(&conn, dimension, filter).map_err(|e| e.to_string())
}

/// 会话级用量统计(global 连接)。
pub fn session_stats(session_id: &str) -> Result<SessionUsageStats, String> {
    let conn = db::conn().lock().unwrap_or_else(|e| e.into_inner());
    session_stats_on(&conn, session_id).map_err(|e| e.to_string())
}

/// 会话级用量统计(给定连接):仅成功请求;未知缓存上报单独计数。
pub fn session_stats_on(
    conn: &Connection,
    session_id: &str,
) -> rusqlite::Result<SessionUsageStats> {
    // 与总览同口径:未命中取解析层落库值,命中/未命中同一条件,合计统一兜底。
    let sql = "SELECT COUNT(*),
                COALESCE(SUM(COALESCE(input_tokens, 0)), 0),
                COALESCE(SUM(COALESCE(output_tokens, 0)), 0),
                COALESCE(SUM(CASE WHEN cached_tokens IS NOT NULL THEN cached_tokens ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN cached_tokens IS NOT NULL
                                  THEN COALESCE(uncached_input_tokens, 0) ELSE 0 END), 0),
                COALESCE(SUM(COALESCE(total_tokens,
                     COALESCE(input_tokens, 0) + COALESCE(output_tokens, 0))), 0),
                SUM(CASE WHEN cached_tokens IS NULL THEN 1 ELSE 0 END),
                SUM(CASE WHEN cached_tokens IS NOT NULL THEN 1 ELSE 0 END),
                SUM(CASE WHEN cached_tokens IS NOT NULL AND cached_tokens > 0 THEN 1 ELSE 0 END)
         FROM usage_record WHERE session_id = ?1 AND status = 'success'";
    conn.query_row(sql, params![session_id], |r| {
        Ok(SessionUsageStats {
            requests: r.get(0)?,
            input_tokens: r.get(1)?,
            output_tokens: r.get(2)?,
            cached_tokens: r.get(3)?,
            uncached_tokens: r.get(4)?,
            total_tokens: r.get(5)?,
            cache_unknown_requests: r.get::<_, Option<i64>>(6)?.unwrap_or(0),
            reported_requests: r.get::<_, Option<i64>>(7)?.unwrap_or(0),
            hit_requests: r.get::<_, Option<i64>>(8)?.unwrap_or(0),
        })
    })
}
