//! 热力图(星期 × 小时)聚合。

use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};

use crate::db;

use super::{FILTER_SQL, UsageFilter};

/// 热力图的一格:星期(0=周日) × 小时。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UsageHour {
    /// 星期(0=周日 … 6=周六)
    pub dow: i64,
    /// 小时(0-23)
    pub hour: i64,
    pub requests: i64,
    pub tokens: i64,
}

/// 热力图数据:星期 × 小时的请求数 / Token 数(按本地时区分桶)。
///
/// 直接在 SQL 里按本地星期 / 小时分组,避免把窗口内全部行拉回 Rust 再分桶。
pub fn hourly_on(conn: &Connection, filter: &UsageFilter) -> rusqlite::Result<Vec<UsageHour>> {
    let (since, until, hour_from, hour_to) = filter.sql_params();
    let sql = format!(
        "SELECT CAST(strftime('%w', created_at,'unixepoch','localtime') AS INTEGER) AS dow,
                CAST(strftime('%H', created_at,'unixepoch','localtime') AS INTEGER) AS hour,
                COUNT(*), COALESCE(SUM(total_tokens),0)
         FROM usage_record WHERE created_at >= ?1{FILTER_SQL}
         GROUP BY 1,2 ORDER BY 1,2"
    );
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt
        .query_map(params![since, until, hour_from, hour_to], |r| {
            Ok(UsageHour {
                dow: r.get(0)?,
                hour: r.get(1)?,
                requests: r.get(2)?,
                tokens: r.get(3)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

/// 热力图数据(全局连接)。
#[allow(dead_code)] // 旧签名保留
pub fn hourly(days: u32) -> Result<Vec<UsageHour>, String> {
    hourly_filtered(&UsageFilter::from_days(days))
}

/// 带筛选的热力图(全局连接)。
pub fn hourly_filtered(filter: &UsageFilter) -> Result<Vec<UsageHour>, String> {
    let conn = db::conn().lock().unwrap_or_else(|e| e.into_inner());
    hourly_on(&conn, filter).map_err(|e| e.to_string())
}
