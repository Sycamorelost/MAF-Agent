use rusqlite::Connection;

use super::migrate_v1::ensure_column;

/// V46(D9/D13):缓存口径落库。
///   - cache_mode:openai_inclusive / anthropic_exclusive / unknown(legacy = 升级前历史行);
///   - cache_write_tokens:Anthropic 的缓存写入 token(不计入命中);
///   - uncached_input_tokens:未命中输入,由解析层直接算出,聚合只求和。
///
/// 既有行统一标为 legacy,并按旧口径回填未命中输入 `MAX(input - cached, 0)`,
/// 保证升级前后汇总数值不变;不重算历史数据(缺少原始响应,重算会制造假精度)。
pub(super) fn migrate_v46(conn: &Connection) -> rusqlite::Result<()> {
    ensure_column(conn, "usage_record", "cache_mode", "TEXT")?;
    ensure_column(conn, "usage_record", "cache_write_tokens", "INTEGER")?;
    ensure_column(conn, "usage_record", "uncached_input_tokens", "INTEGER")?;
    conn.execute_batch(MIGRATION_V46_CACHE_SEMANTICS)?;
    Ok(())
}

const MIGRATION_V46_CACHE_SEMANTICS: &str = "
UPDATE usage_record SET cache_mode = 'legacy' WHERE cache_mode IS NULL;
UPDATE usage_record SET uncached_input_tokens =
  CASE WHEN input_tokens IS NOT NULL AND cached_tokens IS NOT NULL
       THEN MAX(input_tokens - cached_tokens, 0) ELSE NULL END
WHERE cache_mode = 'legacy' AND uncached_input_tokens IS NULL;
";
