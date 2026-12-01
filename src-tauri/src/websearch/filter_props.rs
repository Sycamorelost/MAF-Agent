//! 质量门的属性测试(P1-2):不变量在任意输入下都应成立。
//!
//! 与 `filter_tests.rs` 的定点用例互补:定点用例锁住「已知场景的行为」,
//! 属性测试锁住「无论输入什么都不可违反的约束」,失败时会自动收缩到最小反例。

use proptest::prelude::*;

use super::*;

fn raw(title: &str, url: &str, snippet: &str) -> RawSearchResult {
    RawSearchResult {
        title: title.to_string(),
        url: url.to_string(),
        snippet: snippet.to_string(),
        summary: None,
        published: None,
    }
}

/// 小写字母串:避免生成不可控的 URL 结构,同时保留足够随机性。
fn alpha(min: usize, max: usize) -> impl Strategy<Value = String> {
    prop::collection::vec(prop::char::range('a', 'z'), min..max)
        .prop_map(|c| c.into_iter().collect::<String>())
}

/// 覆盖各档权威性、黑名单与普通域的 URL 生成器。
fn url_strategy() -> impl Strategy<Value = String> {
    prop_oneof![
        alpha(3, 8).prop_map(|h| format!("https://{h}.edu.cn/paper")),
        alpha(3, 8).prop_map(|h| format!("https://{h}.gov.cn/notice")),
        alpha(3, 8).prop_map(|h| format!("http://www.{h}.com/a/b")),
        alpha(3, 8).prop_map(|h| format!("https://zhidao.baidu.com/question/{h}")),
        alpha(3, 8).prop_map(|h| format!("https://gcyfs.cn/{h}")),
        alpha(3, 8).prop_map(|h| format!("https://{h}.org/p?utm_source=x&id=3#frag")),
    ]
}

fn query_strategy() -> impl Strategy<Value = String> {
    prop_oneof![
        Just("牛顿第二定律 推导".to_string()),
        Just("如何 理解 热力学 第一定律".to_string()),
        Just("定义 原理 区别".to_string()),
        Just("".to_string()),
        (alpha(2, 6), alpha(2, 6)).prop_map(|(a, b)| format!("{a} {b}")),
    ]
}

proptest! {
    /// URL 规范化是幂等的:再规范化一次不应产生任何变化。
    #[test]
    fn normalize_url_idempotent(url in url_strategy()) {
        let once = normalize_url(&url);
        let twice = normalize_url(&once);
        prop_assert_eq!(once, twice);
    }

    /// 主机名恒为小写、去 www. 前缀、不含端口与 userinfo。
    #[test]
    fn host_is_canonical(url in url_strategy()) {
        let host = host_of(&url);
        prop_assert!(!host.chars().any(|c| c.is_ascii_uppercase()));
        prop_assert!(!host.starts_with("www."));
        prop_assert!(!host.contains(':'));
        prop_assert!(!host.contains('@'));
        prop_assert!(!host.ends_with('.'));
    }

    /// 结果条数不超过限额,且不超过输入条数。
    #[test]
    fn apply_respects_limit(
        items in prop::collection::vec((any::<String>(), url_strategy(), any::<String>()), 0..12),
        query in query_strategy(),
        limit in 1usize..6,
    ) {
        let raws: Vec<RawSearchResult> = items.iter().map(|(t, u, s)| raw(t, u, s)).collect();
        let input_len = raws.len();
        let out = apply(raws, &query, limit);
        prop_assert!(out.len() <= limit);
        prop_assert!(out.len() <= input_len);
    }

    /// 输出内 URL 规范化后唯一,且同域不超过 PER_HOST_LIMIT 条。
    #[test]
    fn apply_dedups_url_and_host(
        items in prop::collection::vec((any::<String>(), url_strategy(), any::<String>()), 0..12),
        query in query_strategy(),
        limit in 1usize..8,
    ) {
        let raws: Vec<RawSearchResult> = items.iter().map(|(t, u, s)| raw(t, u, s)).collect();
        let out = apply(raws, &query, limit);
        let urls: HashSet<String> = out.iter().map(|r| normalize_url(&r.url)).collect();
        prop_assert_eq!(urls.len(), out.len());

        let mut per_host: HashMap<String, usize> = HashMap::new();
        for r in &out {
            *per_host.entry(host_of(&r.url)).or_insert(0) += 1;
        }
        prop_assert!(per_host.values().all(|n| *n <= PER_HOST_LIMIT));
    }

    /// 黑名单域名永远不会出现在结果里。
    #[test]
    fn apply_never_returns_blocked_hosts(
        items in prop::collection::vec((any::<String>(), url_strategy(), any::<String>()), 0..12),
        query in query_strategy(),
        limit in 1usize..6,
    ) {
        let raws: Vec<RawSearchResult> = items.iter().map(|(t, u, s)| raw(t, u, s)).collect();
        let out = apply(raws, &query, limit);
        prop_assert!(out.iter().all(|r| !is_blocked(&host_of(&r.url))));
    }

    /// 同一输入两次调用必须得到同一顺序(过滤后的排序不能抖动)。
    #[test]
    fn apply_is_deterministic(
        items in prop::collection::vec((any::<String>(), url_strategy(), any::<String>()), 0..12),
        query in query_strategy(),
        limit in 1usize..6,
    ) {
        let raws: Vec<RawSearchResult> = items.iter().map(|(t, u, s)| raw(t, u, s)).collect();
        let first: Vec<String> = apply(raws.clone(), &query, limit).into_iter().map(|r| r.url).collect();
        let second: Vec<String> = apply(raws, &query, limit).into_iter().map(|r| r.url).collect();
        prop_assert_eq!(first, second);
    }
}
