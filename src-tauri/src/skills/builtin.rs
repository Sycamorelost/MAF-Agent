//! 内置 Skill 注册表：随程序编译分发，索引常驻、正文按需加载。
//!
//! 同名 Skill 的优先级：项目级（工作区 `.myagent/skills`）> 全局（data/skills）> 内置。
//! 内置项只作为默认能力，用户可用同名全局/项目 Skill 覆盖，不需要额外的开关。

pub(super) struct BuiltinSkill {
    pub(super) name: &'static str,
    pub(super) description: &'static str,
    pub(super) triggers: &'static [&'static str],
    pub(super) body: &'static str,
}

/// S1-1：数学建模六阶段 Skill，可单独加载，也可按顺序串起来用。
/// S2-2/S2-3：文学创作六阶段 Skill（大纲/写稿/审稿/修稿/一致性审计/合规）。
/// S3：科研综述三阶段 Skill（PRISMA/证据核验/综述写作）。
/// S4：表达优化 Skill（原 chinese-assistant 角色收敛而来）。
pub(super) const SKILLS: &[BuiltinSkill] = &[
    BuiltinSkill {
        name: "expression-polish",
        description: "中文表达优化：病句/错别字/术语统一/文风调整，不改写事实",
        triggers: &["优化", "润色", "改得更正式", "统一术语", "表达"],
        body: include_str!("expression_polish.md"),
    },
    BuiltinSkill {
        name: "math-modeling-start",
        description: "数学建模阶段 1：赛题拆解、数据契约与交付口径确认",
        triggers: &["建模", "赛题", "问题重述", "数据核对"],
        body: include_str!("math_modeling/01-start.md"),
    },
    BuiltinSkill {
        name: "math-modeling-analyze",
        description: "数学建模阶段 2：假设、符号表与模型选择决策树",
        triggers: &["假设", "符号表", "选模型", "决策树"],
        body: include_str!("math_modeling/02-analyze.md"),
    },
    BuiltinSkill {
        name: "math-modeling-code",
        description: "数学建模阶段 3：math_run 受控执行、结果落盘与复现",
        triggers: &["math_run", "求解", "跑脚本", "复现"],
        body: include_str!("math_modeling/03-code.md"),
    },
    BuiltinSkill {
        name: "math-modeling-figure",
        description: "数学建模阶段 4：图型选择、轴与图例规范、图级复现",
        triggers: &["绘图", "图例", "坐标轴", "可视化"],
        body: include_str!("math_modeling/04-figure.md"),
    },
    BuiltinSkill {
        name: "math-modeling-write",
        description: "数学建模阶段 5：九段结构写作、摘要字段与导出",
        triggers: &["写论文", "摘要", "建模报告", "九段"],
        body: include_str!("math_modeling/05-write.md"),
    },
    BuiltinSkill {
        name: "math-modeling-review",
        description: "数学建模阶段 6：九步验收清单与高频错误库",
        triggers: &["验收", "检查", "敏感性", "量纲"],
        body: include_str!("math_modeling/06-review.md"),
    },
    // S2-2/S2-3：文学创作六阶段 Skill，可单独加载，也可按顺序串用。
    BuiltinSkill {
        name: "literary-outline",
        description: "文学创作阶段 1：创作项目模型（人物/世界观/大纲/伏笔/文风卡）与章节钩子",
        triggers: &["写小说", "大纲", "人物卡", "世界观", "伏笔"],
        body: include_str!("literary/01-outline.md"),
    },
    BuiltinSkill {
        name: "literary-draft",
        description: "文学创作阶段 2：按文风卡写章节，称谓/时间线/设定不漂移",
        triggers: &["写章节", "写正文", "连载", "续写"],
        body: include_str!("literary/02-draft.md"),
    },
    BuiltinSkill {
        name: "literary-review",
        description: "文学创作阶段 3：可定位、可执行的审稿意见（结构/人物/设定/语言/逻辑）",
        triggers: &["审稿", "点评", "找问题", "审一审"],
        body: include_str!("literary/03-review.md"),
    },
    BuiltinSkill {
        name: "literary-revise",
        description: "文学创作阶段 4：定点修稿 + 差异说明，不重写无关段落",
        triggers: &["改稿", "修稿", "修改", "根据意见改"],
        body: include_str!("literary/04-revise.md"),
    },
    BuiltinSkill {
        name: "literary-consistency",
        description: "文学创作阶段 5：一致性审计，人物/称谓/时间线/地点/设定冲突表定位",
        triggers: &["一致性", "穿帮", "时间线", "设定冲突", "查矛盾"],
        body: include_str!("literary/05-consistency.md"),
    },
    BuiltinSkill {
        name: "literary-compliance",
        description: "文学创作阶段 6：文体模板、本地相似度自查与合规声明，不联网不上传",
        triggers: &["查重", "相似度", "AI声明", "导出小说"],
        body: include_str!("literary/06-compliance.md"),
    },
    // S3：科研综述三阶段 Skill，PRISMA 流程 / 证据核验 / 综述写作。
    BuiltinSkill {
        name: "research-prisma",
        description: "科研综述阶段 1：系统综述协议、PICO 与 PRISMA 2020 流程图",
        triggers: &["综述", "系统综述", "PRISMA", "检索式", "PICO"],
        body: include_str!("research/01-prisma.md"),
    },
    BuiltinSkill {
        name: "research-evidence",
        description: "科研综述阶段 2：证据链与引用核验，区分原文事实/模型推断/未核验",
        triggers: &["引用", "证据", "核验", "参考文献", "查文献"],
        body: include_str!("research/02-evidence.md"),
    },
    BuiltinSkill {
        name: "research-synthesis",
        description: "科研综述阶段 3：综合结论、证据等级与综述写作导出",
        triggers: &["写综述", "综合结论", "证据等级", "导出综述"],
        body: include_str!("research/03-synthesis.md"),
    },
];
