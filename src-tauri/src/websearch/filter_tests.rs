//! 质量门单测(P0-2):黑名单、答案页降级、相关性、去重、权威性、证据分级。

use super::*;

fn raw(title: &str, url: &str, snippet: &str) -> RawSearchResult {
    RawSearchResult {
        title: title.into(),
        url: url.into(),
        snippet: snippet.into(),
        summary: None,
        published: None,
    }
}

#[test]
fn host_and_url_normalization_are_stable() {
    assert_eq!(host_of("https://www.GCYFS.cn/a/b?x=1"), "gcyfs.cn");
    assert_eq!(host_of("http://example.com:8080/x"), "example.com");
    assert_eq!(
        normalize_url("https://Example.com/a/?utm_source=x&id=7#sec"),
        "https://example.com/a?id=7"
    );
}

#[test]
fn blocked_exam_sites_are_dropped_even_when_relevant() {
    let out = apply(
        vec![
            raw("【答案】BC", "https://gcyfs.cn/t/1", "预编码 正确答案 BC"),
            raw("预编码 定义", "https://example.edu.cn/p/1", "预编码是……"),
        ],
        "预编码 定义 原理",
        6,
    );
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].url, "https://example.edu.cn/p/1");
}

#[test]
fn off_topic_results_are_dropped_by_relevance() {
    let out = apply(
        vec![
            raw("天气预报", "https://weather.com/a", "今日多云"),
            raw("预编码原理", "https://example.com/p", "预编码用于……"),
        ],
        "预编码 相关编码 区别",
        6,
    );
    assert_eq!(out.len(), 1);
    assert!(out[0].title.contains("预编码"));
}

#[test]
fn answer_pages_only_survive_as_a_last_resort_clue() {
    // 有 2 条以上可靠来源:答案页完全不注入
    let strong = apply(
        vec![
            raw("预编码 定义", "https://a.edu.cn/1", "预编码的定义与原理"),
            raw("相关编码 原理", "https://b.edu.cn/2", "相关编码的原理"),
            raw(
                "【答案】BC",
                "https://c.com/3",
                "预编码 相关编码 参考答案 BC",
            ),
        ],
        "预编码 相关编码 定义",
        6,
    );
    assert_eq!(strong.len(), 2);
    assert!(strong.iter().all(|r| !is_answer_page(&r.title, &r.snippet)));

    // 可靠来源不足 2 条:保留 1 条答案页作为「待验证线索」,且排在最后
    let weak = apply(
        vec![
            raw("【答案】BC", "https://c.com/3", "预编码 参考答案 BC"),
            raw("预编码 定义", "https://a.edu.cn/1", "预编码的定义与原理"),
        ],
        "预编码 定义",
        6,
    );
    assert_eq!(weak.len(), 2);
    assert!(!is_answer_page(&weak[0].title, &weak[0].snippet));
    assert!(is_answer_page(&weak[1].title, &weak[1].snippet));
}

#[test]
fn duplicate_urls_and_host_flooding_are_collapsed() {
    let out = apply(
        vec![
            raw("甲", "https://same.com/a#s1", "预编码 甲"),
            raw("甲重复", "https://same.com/a", "预编码 甲重复"),
            raw("乙", "https://same.com/b", "预编码 乙"),
            raw("丙", "https://same.com/c", "预编码 丙"),
        ],
        "预编码",
        6,
    );
    // 同域最多 2 条,重复 URL 被合并
    assert_eq!(out.len(), 2);
}

#[test]
fn authoritative_sources_rank_first() {
    let out = apply(
        vec![
            raw("预编码 博客", "https://blog.example.com/p", "预编码 原理"),
            raw(
                "预编码 百科",
                "https://baike.baidu.com/item/x",
                "预编码 定义 原理",
            ),
            raw("预编码 论文", "https://arxiv.org/abs/1", "预编码 原理 推导"),
        ],
        "预编码 原理",
        6,
    );
    assert_eq!(out.len(), 3);
    assert!(out[0].url.contains("baike.baidu.com") || out[0].url.contains("arxiv.org"));
    assert!(out[2].url.contains("blog.example.com"));
}

#[test]
fn evidence_kind_separates_principles_facts_and_answers() {
    assert_eq!(evidence_kind("预编码 定义", "预编码的原理与推导"), "原理");
    assert_eq!(evidence_kind("统计报告", "截至 2024 年数据"), "事实");
    assert_eq!(evidence_kind("【答案】BC", "无推导"), "结论");
    assert_eq!(evidence_kind("一点看法", "我认为……"), "观点");
}

#[test]
fn limit_is_respected() {
    let out = apply(
        (0..8)
            .map(|i| {
                raw(
                    &format!("预编码{i}"),
                    &format!("https://s{i}.com/p"),
                    "预编码 原理",
                )
            })
            .collect(),
        "预编码 原理",
        4,
    );
    assert_eq!(out.len(), 4);
}
