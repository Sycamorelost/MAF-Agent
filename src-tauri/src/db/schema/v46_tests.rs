//! V46 迁移单测:缓存三列新增 + 历史行按旧口径回填(D13)。

use super::*;

/// V46:旧库(45)升级后新增三列,既有行标为 legacy 并按旧口径回填未命中输入。
#[test]
fn migrate_v45_to_v46_backfills_legacy_cache_columns() {
    let conn = Connection::open_in_memory().unwrap();
    migrate(&conn).unwrap();
    // 模拟升级前的历史行:直接写 v45 结构下的数据(新列置空)
    conn.execute(
        "INSERT INTO usage_record(request_id, provider_id, model_id, slot_id, status,
             input_tokens, output_tokens, total_tokens, cached_tokens, created_at, cache_mode,
             uncached_input_tokens)
         VALUES('r1','openai','gpt-4o',0,'success',100,20,120,40,?1,NULL,NULL)",
        [1_700_000_000],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO usage_record(request_id, provider_id, model_id, slot_id, status,
             input_tokens, output_tokens, total_tokens, cached_tokens, created_at, cache_mode,
             uncached_input_tokens)
         VALUES('r2','openai','gpt-4o',0,'success',NULL,10,10,NULL,?1,NULL,NULL)",
        [1_700_000_001],
    )
    .unwrap();
    // 回退版本号,模拟 V45 旧库升级
    conn.pragma_update(None, "user_version", 45).unwrap();

    migrate(&conn).unwrap();

    let v: i32 = conn
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .unwrap();
    assert_eq!(v, SCHEMA_VERSION);

    let (mode, uncached): (Option<String>, Option<i64>) = conn
        .query_row(
            "SELECT cache_mode, uncached_input_tokens FROM usage_record WHERE request_id='r1'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(mode.as_deref(), Some("legacy"));
    assert_eq!(uncached, Some(60), "旧口径回填 = MAX(input - cached, 0)");

    // 缺输入/缓存的旧行无法回填 → 保持 NULL,不虚构 0
    let (mode2, uncached2): (Option<String>, Option<i64>) = conn
        .query_row(
            "SELECT cache_mode, uncached_input_tokens FROM usage_record WHERE request_id='r2'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(mode2.as_deref(), Some("legacy"));
    assert_eq!(uncached2, None);

    // 幂等:二次迁移不改写已回填值
    conn.execute(
        "UPDATE usage_record SET uncached_input_tokens = 55 WHERE request_id='r1'",
        [],
    )
    .unwrap();
    migrate(&conn).unwrap();
    let again: Option<i64> = conn
        .query_row(
            "SELECT uncached_input_tokens FROM usage_record WHERE request_id='r1'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(again, Some(55));
}
