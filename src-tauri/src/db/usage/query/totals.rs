//! 总览聚合(UsageTotals)。

use rusqlite::{Connection, params};

use super::{COST, FILTER_SQL, UsageFilter, UsageTotals};

pub(super) fn totals_on(conn: &Connection, filter: &UsageFilter) -> rusqlite::Result<UsageTotals> {
    let (since, until, hour_from, hour_to) = filter.sql_params();
    // 命中 / 未命中分子分母使用同一条件(已上报缓存的成功请求),
    // 未命中取解析层落库的 uncached_input_tokens,不再用 MAX(input - cached, 0) 推断(U2/U6)。
    let sql = format!(
        "SELECT COUNT(*),
                COALESCE(SUM(COALESCE(total_tokens,
                     COALESCE(input_tokens, 0) + COALESCE(output_tokens, 0))), 0),
                SUM(CASE WHEN status <> 'success' THEN 1 ELSE 0 END),
                SUM(CASE WHEN status = 'rate_limited' THEN 1 ELSE 0 END),
                CAST(AVG(CASE WHEN status = 'success' THEN first_token_ms END) AS INTEGER),
                COALESCE(SUM({COST}), 0),
                SUM(CASE WHEN status = 'success' THEN 1 ELSE 0 END),
                SUM(CASE WHEN status = 'success' AND {COST} IS NOT NULL THEN 1 ELSE 0 END),
                COALESCE(SUM(CASE WHEN status = 'success' THEN COALESCE(input_tokens, 0) ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN status = 'success' THEN COALESCE(output_tokens, 0) ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN status = 'success' AND cached_tokens IS NOT NULL
                                  THEN cached_tokens ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN status = 'success' AND cached_tokens IS NOT NULL
                                  THEN COALESCE(uncached_input_tokens, 0) ELSE 0 END), 0),
                SUM(CASE WHEN status = 'success' AND cached_tokens IS NULL THEN 1 ELSE 0 END),
                SUM(CASE WHEN status = 'success' AND cached_tokens IS NOT NULL THEN 1 ELSE 0 END),
                SUM(CASE WHEN status = 'success' AND cached_tokens IS NOT NULL AND cached_tokens > 0
                         THEN 1 ELSE 0 END),
                SUM(CASE WHEN status = 'success' AND cache_mode = 'legacy' THEN 1 ELSE 0 END)
         FROM usage_record WHERE created_at >= ?1{FILTER_SQL}"
    );
    conn.query_row(&sql, params![since, until, hour_from, hour_to], |r| {
        let successful: i64 = r.get::<_, Option<i64>>(6)?.unwrap_or(0);
        let costed: i64 = r.get::<_, Option<i64>>(7)?.unwrap_or(0);
        let cached: i64 = r.get::<_, Option<i64>>(10)?.unwrap_or(0);
        let uncached: i64 = r.get::<_, Option<i64>>(11)?.unwrap_or(0);
        let cache_denom = cached + uncached;
        let reported: i64 = r.get::<_, Option<i64>>(13)?.unwrap_or(0);
        let hit_requests: i64 = r.get::<_, Option<i64>>(14)?.unwrap_or(0);
        Ok(UsageTotals {
            requests: r.get(0)?,
            tokens: r.get(1)?,
            failed: r.get::<_, Option<i64>>(2)?.unwrap_or(0),
            rate_limited: r.get::<_, Option<i64>>(3)?.unwrap_or(0),
            avg_first_token_ms: r.get(4)?,
            cost_nano: r.get(5)?,
            successful_requests: successful,
            costed_requests: costed,
            uncosted_requests: (successful - costed).max(0),
            cost_coverage: if successful > 0 {
                costed as f64 / successful as f64
            } else {
                0.0
            },
            input_tokens: r.get::<_, Option<i64>>(8)?.unwrap_or(0),
            output_tokens: r.get::<_, Option<i64>>(9)?.unwrap_or(0),
            cached_tokens: cached,
            uncached_input_tokens: uncached,
            cache_unknown_requests: r.get::<_, Option<i64>>(12)?.unwrap_or(0),
            cache_hit_rate: if cache_denom > 0 {
                cached as f64 / cache_denom as f64
            } else {
                0.0
            },
            hit_requests,
            reported_requests: reported,
            request_hit_rate: if reported > 0 {
                hit_requests as f64 / reported as f64
            } else {
                0.0
            },
            legacy_requests: r.get::<_, Option<i64>>(15)?.unwrap_or(0),
        })
    })
}
