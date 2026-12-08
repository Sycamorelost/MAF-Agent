use super::*;

#[test]
fn groups_cover_every_optional_tool_once() {
    let all: HashSet<String> = all_builtin_defs()
        .into_iter()
        .map(|d| d.function.name)
        .collect();
    let mut grouped = HashSet::new();
    for (group, names) in GROUPS {
        for name in *names {
            assert!(all.contains(*name), "分组 `{group}` 含未知工具 `{name}`");
            assert!(grouped.insert(*name), "工具 `{name}` 在多个分组中重复");
        }
    }
    let expected: HashSet<&str> = all
        .iter()
        .filter(|n| !CORE.contains(&n.as_str()) && n.as_str() != "tool_load")
        .map(|n| n.as_str())
        .collect();
    assert_eq!(grouped, expected, "分组必须恰好覆盖核心集之外的工具体");
}

#[test]
fn core_set_stays_small() {
    // M5 起 request_user_decision 常驻核心集(任何一轮都可能需要用户决策),
    // 上限由 12 调整为 13;其余新增工具仍必须走按需分组。
    assert!(CORE.len() <= 13, "核心集过大:{}", CORE.len());
    for name in CORE {
        assert!(
            all_builtin_defs().iter().any(|d| d.function.name == *name),
            "核心工具 `{name}` 不存在"
        );
    }
}

#[test]
fn core_specs_stay_within_token_budget() {
    // P2:核心常驻工具集必须足够轻,否则每轮都会挤占上下文预算。
    let core = collect_session_defs(None, true);
    assert!(!core.is_empty(), "核心工具集不应为空");
    let tok = |defs: &[ToolDef]| {
        crate::commands::provider::context_budget::tools_tokens(defs, Some("deepseek-flash"))
    };
    let core_tok = tok(&core);
    assert!(
        core_tok <= 3000,
        "核心工具 spec 共 {core_tok} tokens,超过 3000 上限"
    );

    // 按需下发必须显著小于内置工具全集(否则「按需加载」名存实亡)。
    let all_tok = tok(&all_builtin_defs());
    assert!(
        core_tok * 2 < all_tok,
        "核心集({core_tok})应远小于全集({all_tok})"
    );
}

#[test]
fn trigger_matrix_resolves_to_declared_groups() {
    for (group, keywords) in TRIGGERS {
        let expected = GROUPS
            .iter()
            .find(|(name, _)| name == group)
            .unwrap_or_else(|| panic!("触发器引用了未知分组 `{group}`"))
            .1;
        for keyword in *keywords {
            let actual = heuristic_names(keyword);
            for tool in expected.iter() {
                assert!(
                    actual.contains(*tool),
                    "关键词 `{keyword}` 未预取分组 `{group}` 的工具 `{tool}`"
                );
            }
        }
    }
}

#[test]
fn heuristics_pick_expected_groups() {
    let slides = heuristic_names("帮我做一个产品发布会 PPT");
    assert!(slides.contains("slides_export"));
    let export = heuristic_names("把数据导出成 Excel 表格");
    assert!(export.contains("fs_export_xlsx"));
    let doc = heuristic_names("看一下我上传的附件");
    assert!(doc.contains("doc_search"));
    let web = heuristic_names("打开这个网页 https://example.com");
    assert!(web.contains("web_fetch"));
    assert!(heuristic_names("你好").is_empty());
}

/// `ui` 这种两字母关键词必须按词边界命中,否则 build / require 会误触发 UI 分组。
#[test]
fn short_ascii_keywords_require_word_boundary() {
    assert!(heuristic_names("优化一下 ui").contains("design_check"));
    assert!(heuristic_names("UI 太丑了").contains("design_check"));
    assert!(!heuristic_names("please build the project").contains("design_check"));
    assert!(!heuristic_names("require a quick guide").contains("design_check"));
}
