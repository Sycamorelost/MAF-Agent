use super::*;

#[test]
fn builtin_has_14_unique_agents() {
    let list = builtin_templates();
    assert_eq!(list.len(), 14);
    let mut ids: Vec<&str> = list.iter().map(|t| t.agent_id.as_str()).collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), 14, "agent_id 必须唯一");
    for t in &list {
        assert!(
            CATEGORIES.contains(&t.category.as_str()),
            "非法分类:{}",
            t.category
        );
        assert!(["full", "summary", "none"].contains(&t.memory_strategy.as_str()));
        assert!(t.builtin);
        assert!(
            !t.system_prompt.trim().is_empty(),
            "{} 缺 system_prompt",
            t.agent_id
        );
        assert!(!t.input_hints.is_empty(), "{} 缺 input_hints", t.agent_id);
    }
    // S4 收敛后:文档组 3→1、chinese-assistant→Skill,共 14 个内置角色
    // chat=1,doc=1,dev=3,create=1,ops=1,meta=1,study=2,work=1,academic=3 = 14
    let expect = [
        ("chat", 1),
        ("doc", 1),
        ("dev", 3),
        ("create", 1),
        ("ops", 1),
        ("meta", 1),
        ("study", 2),
        ("work", 1),
        ("academic", 3),
    ];
    for (c, want) in expect {
        let n = list.iter().filter(|t| t.category == c).count();
        assert_eq!(n, want, "分类 {c} 应有 {want} 个内置模板");
    }
    let bare = list
        .iter()
        .find(|t| t.agent_id == "bare-assistant")
        .expect("缺少 bare-assistant");
    assert_eq!(bare.category, "meta");
    assert_eq!(bare.memory_strategy, "full");
}

/// R4:每个内置 id 都必须有对应提示词,且提示词表不再有多余分支。
#[test]
fn builtin_prompts_match_templates() {
    for t in builtin_templates() {
        assert!(
            !crate::agents_prompts::prompt_for(&t.agent_id).is_empty(),
            "{} 缺少提示词",
            t.agent_id
        );
    }
    assert!(
        crate::agents_prompts::prompt_for("diff-reader").is_empty(),
        "未注册的 diff-reader 不应再有提示词"
    );
}

/// 记忆读写矩阵:strategy=none 的模板不允许写记忆;full/summary 必须可写。
#[test]
fn builtin_memory_matrix_consistent() {
    for t in builtin_templates() {
        if t.memory_strategy == "none" {
            assert!(!t.memory_write, "{} strategy=none 不应写记忆", t.agent_id);
        } else {
            assert!(
                t.memory_write,
                "{} strategy={} 应可写记忆",
                t.agent_id, t.memory_strategy
            );
        }
    }
}

#[test]
fn custom_json_roundtrip() {
    let v = AgentTemplate {
        agent_id: "product-assistant--deep".into(),
        name: "产品助手-深度版".into(),
        icon: "sparkles".into(),
        description: "变体".into(),
        category: "chat".into(),
        recommended_model: "deepseek-v3".into(),
        memory_strategy: "summary".into(),
        system_prompt: "base prompt\n\n追加后缀".into(),
        input_hints: vec!["hi".into()],
        memory_write: true,
        memory_sections: vec!["会话摘要".into()],
        base_agent: Some("product-assistant".into()),
        builtin: false,
        ..v2_defaults()
    };
    let text = serde_json::to_string(&[v]).unwrap();
    let back: Vec<AgentTemplate> = serde_json::from_str(&text).unwrap();
    assert_eq!(back.len(), 1);
    assert_eq!(back[0].base_agent.as_deref(), Some("product-assistant"));
    assert!(!back[0].builtin);
}

/// 旧版/缺字段 JSON 能解析为默认(本地优先不报错)。
#[test]
fn custom_json_missing_fields_default() {
    let back: Vec<AgentTemplate> = serde_json::from_str(
        r#"[{"agent_id":"x","name":"x","icon":"bot","description":"","category":"chat",
            "recommended_model":"m","memory_strategy":"full","system_prompt":"p"}]"#,
    )
    .unwrap();
    assert!(back[0].input_hints.is_empty());
    assert!(!back[0].memory_write);
    assert!(back[0].base_agent.is_none());
}

/// 变体解析:基座字段继承 + system_prompt 后缀拼接(前端创建时已解析,此处验证拼接约定)。
#[test]
fn variant_prompt_suffix_concat() {
    let base = find("product-assistant").unwrap();
    let variant_prompt = format!("{}\n\n所有回复使用简体中文。", base.system_prompt);
    assert!(variant_prompt.starts_with(&base.system_prompt));
    assert!(variant_prompt.ends_with("简体中文。"));
}

/// B4 / F2:模板变量渲染({date}/{model}/{language}),未知变量保留。
#[test]
fn render_prompt_substitutes_known_vars() {
    let out = render_prompt(
        "今天是{date},模型{model},请用{language}回复。{unknown}",
        "gpt-x",
    );
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    assert_eq!(
        out,
        format!("今天是{today},模型gpt-x,请用中文回复。{{unknown}}")
    );
}

#[test]
fn render_prompt_without_vars_unchanged() {
    assert_eq!(render_prompt("普通提示词", "m"), "普通提示词");
}

#[test]
fn coder_prompt_enforces_project_engineering_gates() {
    let prompt = crate::agents_prompts::prompt_for("coder");
    for pattern in [
        "开发文档 → 冻结测试集 → 解耦实现 → 专项测试 → 全仓回归 → 实机验收",
        "优先复用现有模块、依赖、工具链与设计体系",
        "禁止重复造轮子",
        "400 行 / 24KB",
        "并行修改",
        "未运行",
        "人工待验",
    ] {
        assert!(
            prompt.contains(pattern),
            "编程智能体缺少工程门禁：{pattern}"
        );
    }
}

#[test]
fn orchestrator_prompt_defines_all_selection_rules() {
    let prompt = crate::agents_prompts::orchestrator_prompt();
    for pattern in [
        "orchestrator-worker",
        "pipeline",
        "planner-executor-critic",
        "map-reduce",
        "≥3",
        "高风险",
        "通过/不通过",
        "全库只读扫描",
    ] {
        assert!(
            prompt.contains(pattern),
            "编排提示词缺少选择规则：{pattern}"
        );
    }
}

/// S1-1:数学建模提示词必须含九段强制小节,并绑定受控执行与阶段 Skill。
#[test]
fn math_modeler_prompt_has_nine_sections() {
    let prompt = crate::agents_prompts::prompt_for("math-modeler");
    for section in [
        "## 一、问题重述",
        "## 二、模型假设（逐条可检验）",
        "## 三、符号说明（含单位）",
        "## 四、模型建立",
        "## 五、模型求解",
        "## 六、结果与数值校验",
        "## 七、敏感性分析",
        "## 八、模型评价与推广",
        "## 九、参考文献",
    ] {
        assert!(
            prompt.contains(section),
            "数学建模提示词缺少必备小节:{section}"
        );
    }
    for rule in [
        "math_run",
        "math-modeling-start",
        "math-modeling-review",
        "decision",
    ] {
        assert!(prompt.contains(rule), "数学建模提示词缺少约束:{rule}");
    }
}

/// S4 准入:收敛后被移除的角色不得再出现在内置表;文档工作台必须覆盖三场景。
#[test]
fn s4_removed_roles_absent_and_doc_workbench_covers_scenes() {
    let list = builtin_templates();
    let ids: Vec<&str> = list.iter().map(|t| t.agent_id.as_str()).collect();
    for removed in ["chinese-assistant", "doc-analyst", "meeting-minutes"] {
        assert!(!ids.contains(&removed), "{removed} 应已收敛,不应仍在内置表");
        assert!(
            crate::agents_prompts::prompt_for(removed).is_empty(),
            "{removed} 的提示词分支应已删除"
        );
    }
    let prompt = crate::agents_prompts::prompt_for("report-writer");
    for scene in [
        "报告撰写",
        "文档提炼",
        "会议纪要",
        "## 输出结构",
        "## 不适用",
    ] {
        assert!(prompt.contains(scene), "文档工作台提示词缺少:{scene}");
    }
}
