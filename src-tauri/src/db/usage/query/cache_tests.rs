//! 用量聚合的缓存口径单测(D9/D10/D13):命中 / 未命中 / 未知三态。
//!
//! 从 `tests` 拆出,保证单文件体积在守卫阈值内;共用其内存库与造数助手。

use super::tests::{f7, mem, rec};
use super::*;

/// 缓存口径:未知 ≠ 0 命中;失败请求不计入;命中率 = cached / (cached + uncached)。
#[test]
fn cache_tokens_hit_miss_and_unknown() {
    let conn = mem();
    // 命中 40 / 未命中 60(解析层已按包含式算出并落库)
    let mut a = rec("success", 0, 140, None);
    a.input_tokens = Some(100);
    a.cached_tokens = Some(40);
    a.uncached_input_tokens = Some(60);
    a.cache_mode = Some("openai_inclusive".into());
    // 显式上报 0 命中 → 全部未命中
    let mut b = rec("success", 1, 40, None);
    b.input_tokens = Some(40);
    b.cached_tokens = Some(0);
    b.uncached_input_tokens = Some(40);
    b.cache_mode = Some("openai_inclusive".into());
    // 厂商未上报 → 未知,不计入命中/未命中分母
    let mut c = rec("success", 2, 60, None);
    c.input_tokens = Some(60);
    c.cached_tokens = None;
    // 失败请求即便带 token 也不参与 token 构成
    let mut f = rec("failed", 3, 0, None);
    f.input_tokens = Some(999);
    f.cached_tokens = Some(999);
    f.uncached_input_tokens = Some(0);
    for r in [&a, &b, &c, &f] {
        super::super::insert_on(&conn, r).unwrap();
    }

    let sum = summary_on(&conn, "model", &f7()).unwrap();
    let t = &sum.totals;
    assert_eq!(t.input_tokens, 200);
    assert_eq!(t.cached_tokens, 40);
    assert_eq!(t.uncached_input_tokens, 100);
    assert_eq!(t.cache_unknown_requests, 1);
    assert!((t.cache_hit_rate - 40.0 / 140.0).abs() < 1e-9);
    // 请求命中率:命中请求 1 / 已上报缓存 2
    assert_eq!(t.hit_requests, 1);
    assert_eq!(t.reported_requests, 2);
    assert!((t.request_hit_rate - 0.5).abs() < 1e-9);
    // 分组同口径
    assert_eq!(sum.groups[0].cached_tokens, 40);
    assert_eq!(sum.groups[0].uncached_input_tokens, 100);
    assert_eq!(sum.groups[0].cache_unknown_requests, 1);
    assert_eq!(sum.groups[0].hit_requests, 1);
    assert_eq!(sum.groups[0].reported_requests, 2);
}

/// D9:Anthropic 排他式 —— 输入 10 + 读取 60 + 写入 5 → 总输入 75、未命中 15。
#[test]
fn anthropic_exclusive_tokens_are_not_deflated() {
    let conn = mem();
    let mut a = rec("success", 0, 80, None);
    a.input_tokens = Some(75);
    a.output_tokens = Some(5);
    a.cached_tokens = Some(60);
    a.cache_write_tokens = Some(5);
    a.uncached_input_tokens = Some(15);
    a.cache_mode = Some("anthropic_exclusive".into());
    super::super::insert_on(&conn, &a).unwrap();

    let t = summary_on(&conn, "model", &f7()).unwrap().totals;
    assert_eq!(t.input_tokens, 75, "总输入含缓存读取与写入");
    assert_eq!(t.cached_tokens, 60);
    assert_eq!(t.uncached_input_tokens, 15, "缓存写入不计入命中");
    assert_eq!(t.cache_unknown_requests, 0);
    assert!((t.request_hit_rate - 1.0).abs() < 1e-9);
    assert!((t.cache_hit_rate - 60.0 / 75.0).abs() < 1e-9);
}

/// D10:只有缓存字段、没有输入字段的记录归入未知,不进命中率分母(不得虚高成 100%)。
#[test]
fn unknown_cache_requests_stay_out_of_denominator() {
    let conn = mem();
    let mut a = rec("success", 0, 120, None);
    a.input_tokens = Some(100);
    a.cached_tokens = Some(40);
    a.uncached_input_tokens = Some(60);
    a.cache_mode = Some("openai_inclusive".into());
    // 厂商只报了 total,没有输入/缓存拆分 → 未知
    let mut b = rec("success", 1, 500, None);
    b.cache_mode = Some("unknown".into());
    for r in [&a, &b] {
        super::super::insert_on(&conn, r).unwrap();
    }

    let t = summary_on(&conn, "model", &f7()).unwrap().totals;
    assert_eq!(t.cache_unknown_requests, 1);
    assert_eq!(t.reported_requests, 1);
    assert_eq!(t.uncached_input_tokens, 60, "未知行不得贡献 0 未命中");
    assert!((t.cache_hit_rate - 40.0 / 100.0).abs() < 1e-9);
}

/// D13:legacy 行按其已有 uncached_input_tokens 参与汇总,不重新推断。
#[test]
fn legacy_rows_use_backfilled_uncached_without_recalc() {
    let conn = mem();
    let mut a = rec("success", 0, 140, None);
    a.input_tokens = Some(100);
    a.cached_tokens = Some(40);
    // 旧口径回填值故意与 input - cached 不同,验证聚合不重算
    a.uncached_input_tokens = Some(55);
    a.cache_mode = Some("legacy".into());
    super::super::insert_on(&conn, &a).unwrap();

    let t = summary_on(&conn, "model", &f7()).unwrap().totals;
    assert_eq!(t.uncached_input_tokens, 55, "legacy 行按回填值汇总");
    assert_eq!(t.legacy_requests, 1);
}

/// 缺 total_tokens 时合计兜底为 输入 + 输出(全局与分组同口径)。
#[test]
fn totals_fall_back_to_input_plus_output() {
    let conn = mem();
    let mut a = rec("success", 0, 0, None);
    a.input_tokens = Some(30);
    a.output_tokens = Some(12);
    a.total_tokens = None;
    super::super::insert_on(&conn, &a).unwrap();

    let sum = summary_on(&conn, "model", &f7()).unwrap();
    assert_eq!(sum.totals.tokens, 42);
    assert_eq!(sum.groups[0].tokens, 42);
}

/// 会话统计与总览同口径:命中 / 未命中 / 未知 + 请求命中率分子分母。
#[test]
fn session_cache_three_states_share_metric_basis() {
    let conn = mem();
    let mut a = rec("success", 0, 140, None);
    a.session_id = Some("s-cache".into());
    a.input_tokens = Some(100);
    a.cached_tokens = Some(40);
    a.uncached_input_tokens = Some(60);
    a.cache_mode = Some("openai_inclusive".into());
    // 未上报缓存 → 未知,不进分母
    let mut b = rec("success", 1, 30, None);
    b.session_id = Some("s-cache".into());
    b.input_tokens = Some(30);
    for r in [&a, &b] {
        super::super::insert_on(&conn, r).unwrap();
    }

    let s = session_stats_on(&conn, "s-cache").unwrap();
    assert_eq!(s.cached_tokens, 40);
    assert_eq!(s.uncached_tokens, 60);
    assert_eq!(s.cache_unknown_requests, 1);
    assert_eq!(s.reported_requests, 1);
    assert_eq!(s.hit_requests, 1);
    assert_eq!(s.total_tokens, 170);
}
