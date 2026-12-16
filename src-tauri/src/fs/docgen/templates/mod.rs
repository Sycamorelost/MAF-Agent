//! 文档模板注册表:把「用途」升级为可选择的「文体模板」。
//!
//! 模板只描述元数据与版式覆盖,不写渲染逻辑;识别算法按标题/正文关键词打分,
//! 显式传 `template` 时优先使用显式值。
//!
//! 版式依据:
//! - 公文:GB/T 9704—2012(党政机关公文格式),正文三号仿宋、每页 22 行、页边距上 37/下 35/左 28/右 26mm;
//! - 论文/实验/实践:高校学位论文与实验报告通行版式(宋体小四、1.5 倍行距、三线表);
//! - 总结/通知/纪要:商务排版(微软雅黑/宋体、网格表)。

mod book;
mod business;
mod manual;
mod modeling;
pub mod numbering;
mod official;
pub mod package;
mod reference_docx;
mod thesis;

use super::profile::Profile;
use super::style::{DocStyle, HeadingNumbering};

pub use modeling::validate_summary;

/// 一套文体模板。
pub struct Template {
    /// 稳定 id,工具参数取值
    pub id: &'static str,
    /// 中文名(回执展示)
    pub name: &'static str,
    /// 基础版式来源
    pub profile: Profile,
    /// 标题编号方案
    pub numbering: HeadingNumbering,
    /// 识别关键词(标题权重更高)
    pub keys: &'static [&'static str],
    /// 缺失章节时的建议骨架
    pub skeleton: &'static [&'static str],
    /// 写作提示(随工具回执返回,不进系统提示词)
    pub hints: &'static str,
}

/// 模板的装配参数(只声明数据,不写渲染分支)。
#[derive(Debug, Clone, Copy)]
#[allow(dead_code)] // 字段为声明式数据,由各装配器按需读取
pub struct TemplateSpec {
    /// 封面字段(空表示沿用 `DocMeta` 默认四字段)
    pub cover_fields: &'static [&'static str],
    /// 是否生成原创性声明页
    pub declaration_page: bool,
    /// 标题/列表是否使用原生 `numbering.xml` + `w:numPr`
    pub native_numbering: bool,
    /// 是否按封面/前置/正文/附录分节
    pub sectioned: bool,
    /// 是否支持章清单(「# 第 1 章 …」)
    pub chapter_list: bool,
    /// 章首页是否无页眉
    pub chapter_first_page: bool,
    /// 是否把 Markdown 尾注落成 Word 尾注
    pub endnotes: bool,
}

impl TemplateSpec {
    pub const DEFAULT: TemplateSpec = TemplateSpec {
        cover_fields: &[],
        declaration_page: false,
        native_numbering: false,
        sectioned: false,
        chapter_list: false,
        chapter_first_page: false,
        endnotes: false,
    };

    /// 生效封面字段(为空中沿用 `DocMeta` 的默认行)。
    #[allow(dead_code)]
    pub fn cover_labels(&self) -> &'static [&'static str] {
        self.cover_fields
    }
}

/// 取模板装配参数;未知模板返回默认值。
pub fn spec_of(id: &str) -> TemplateSpec {
    match lookup(id).map(|t| t.id).unwrap_or("general") {
        "thesis" => thesis::SPEC,
        "book" => book::SPEC,
        "modeling" | "modeling_outstanding" => modeling::SPEC,
        _ => TemplateSpec::DEFAULT,
    }
}

const TEMPLATES: &[Template] = &[
    Template {
        id: "official",
        name: "公文",
        profile: Profile::General,
        numbering: HeadingNumbering::Official,
        keys: &[
            "请示", "批复", "公函", "公告", "通告", "意见", "决定", "命令",
        ],
        skeleton: &[
            "标题",
            "主送机关",
            "正文",
            "附件说明",
            "发文机关署名",
            "成文日期",
            "抄送机关",
            "印发机关和日期",
        ],
        hints: "公文体:标题二号小标宋,正文三号仿宋_GB2312,首行缩进 2 字符,成文日期右空四字。",
    },
    Template {
        id: "paper",
        name: "论文",
        profile: Profile::Paper,
        numbering: HeadingNumbering::Academic,
        keys: &["论文", "摘要", "关键词", "参考文献", "学位"],
        skeleton: &[
            "摘要",
            "关键词",
            "引言",
            "相关工作",
            "方法",
            "实验",
            "结论",
            "参考文献",
        ],
        hints: "论文体:摘要+关键词各一段,章节用 1/1.1/1.1.1 编号,表题在上、图注在下,参考文献 [1] 悬挂缩进。",
    },
    Template {
        id: "nature-article",
        name: "Nature 学术文章",
        profile: Profile::Paper,
        numbering: HeadingNumbering::None,
        keys: &["Nature 投稿", "Nature article"],
        skeleton: &["摘要", "引言", "结果", "讨论", "Methods", "参考文献"],
        hints: "Nature 学术文章:摘要不超过 200 词,正文引用为上标数字,Methods 不含图表,图注少于 300 词。",
    },
    thesis::TEMPLATE,
    book::TEMPLATE,
    modeling::TEMPLATE,
    modeling::TEMPLATE_OUTSTANDING,
    Template {
        id: "lab",
        name: "实验报告",
        profile: Profile::Experiment,
        numbering: HeadingNumbering::Official,
        keys: &["实验", "上机", "仿真", "实验目的", "实验步骤", "实验原理"],
        skeleton: &[
            "实验目的",
            "实验环境",
            "实验原理",
            "实验步骤",
            "数据记录",
            "结果分析",
            "结论与思考",
        ],
        hints: "实验报告:目的/环境/原理/步骤/数据/分析/结论,数据用三线表,图注写「图 N …」。",
    },
    Template {
        id: "practice",
        name: "实践调研报告",
        profile: Profile::Practice,
        numbering: HeadingNumbering::Simple,
        keys: &["实践", "实习", "调研", "调查报告", "走访"],
        skeleton: &[
            "背景与对象",
            "方法与过程",
            "调研发现",
            "问题分析",
            "建议",
            "附录",
        ],
        hints: "实践报告:背景/方法/过程/发现/问题/建议,结论要落到可执行建议。",
    },
    Template {
        id: "summary",
        name: "工作总结",
        profile: Profile::General,
        numbering: HeadingNumbering::Simple,
        keys: &["总结", "周报", "月报", "季度", "年度", "完成情况", "下一步"],
        skeleton: &["概述", "完成情况", "亮点与数据", "问题与不足", "下一步计划"],
        hints: "总结体:概述→完成情况(量化)→亮点→问题→下一步,每节控制在 3-5 条。",
    },
    Template {
        id: "notice",
        name: "通知",
        profile: Profile::General,
        numbering: HeadingNumbering::Simple,
        keys: &["通知", "特此通知", "知照"],
        skeleton: &["标题", "主送单位", "事由", "具体要求", "落款", "日期"],
        hints: "通知体:标题+主送单位+事由+要求+落款日期,时间地点要求必须具体。",
    },
    Template {
        id: "minutes",
        name: "会议纪要",
        profile: Profile::Practice,
        numbering: HeadingNumbering::Simple,
        keys: &["纪要", "会议", "出席", "议题", "决议", "参会"],
        skeleton: &[
            "会议基本信息",
            "出席人员",
            "议题",
            "讨论要点",
            "决议事项",
            "分工与时限",
        ],
        hints: "纪要体:时间地点主持+出席+议题+讨论+决议+分工,决议要写责任人与完成时间。",
    },
    Template {
        id: "whitepaper",
        name: "白皮书",
        profile: Profile::General,
        numbering: HeadingNumbering::Simple,
        keys: &["白皮书", "行业报告", "解决方案", "洞察", "趋势"],
        skeleton: &["摘要", "背景与挑战", "方案", "价值", "案例", "结语"],
        hints: "白皮书体:摘要先行,背景→方案→价值→案例,数据须标注来源,避免空泛口号。",
    },
    Template {
        id: "manual",
        name: "产品手册",
        profile: Profile::General,
        numbering: HeadingNumbering::Simple,
        keys: &["手册", "使用说明", "操作指南", "快速上手", "用户手册"],
        skeleton: &[
            "产品概述",
            "安装与准备",
            "快速上手",
            "功能说明",
            "常见问题",
            "附录",
        ],
        hints: "手册体:按任务组织步骤,每步可执行、可验证;术语首次出现给定义。",
    },
    Template {
        id: "news",
        name: "新闻稿",
        profile: Profile::General,
        numbering: HeadingNumbering::None,
        keys: &["新闻稿", "新闻", "发布", "通讯员", "媒体"],
        skeleton: &["标题", "导语", "主体", "背景", "引语", "媒体联系"],
        hints: "新闻体:导语含 5W1H,正文倒金字塔,引语注明身份,结尾给媒体联系。",
    },
    Template {
        id: "novel",
        name: "小说",
        profile: Profile::General,
        numbering: HeadingNumbering::None,
        keys: &["小说", "连载", "长篇", "短篇小说", "网文", "故事"],
        skeleton: &["卷/章编号", "章节标题", "正文", "章节作者注"],
        hints: "小说体:按「第 N 章 ×××」分章,每章 2000-5000 字,首章给世界观钩子,伏笔与回收前后呼应。",
    },
    Template {
        id: "drama",
        name: "剧本",
        profile: Profile::General,
        numbering: HeadingNumbering::None,
        keys: &["剧本", "场景", "对白", "幕", "场"],
        skeleton: &[
            "场景标题(时间/地点/人物)",
            "动作描述",
            "对白(角色名:台词)",
            "舞台提示",
        ],
        hints: "剧本体:场景标「场景 N 日 地点」,对白独占一行,角色名顶格;动作与舞台提示用括号或独立段。",
    },
    Template {
        id: "essay",
        name: "散文",
        profile: Profile::General,
        numbering: HeadingNumbering::None,
        keys: &["散文", "随笔", "杂文", "有感", "小记"],
        skeleton: &["篇名", "起(引入)", "承(展开)", "转(变化)", "合(收束)"],
        hints: "散文体:结构为起承转合,不拘一格;语言重意境与节奏,避免公文式小标题。",
    },
    Template {
        id: "general",
        name: "通用文档",
        profile: Profile::General,
        numbering: HeadingNumbering::None,
        keys: &[],
        skeleton: &[],
        hints: "通用文档:微软雅黑、网格表,不自动编号。",
    },
];

/// 全部模板(识别顺序即此顺序,同分时靠前者优先)。
pub fn all() -> &'static [Template] {
    TEMPLATES
}

/// 按 id/别名查找模板(大小写与空格不敏感)。
pub fn lookup(id: &str) -> Option<&'static Template> {
    let key = id.trim().to_ascii_lowercase();
    let canonical = match key.as_str() {
        "公文" | "gongwen" => "official",
        "论文" | "学术论文" => "paper",
        "nature" | "nature_article" | "自然论文" => "nature-article",
        "学位论文" | "毕业论文" | "thesis" => "thesis",
        "书稿" | "图书" | "book" => "book",
        "数学建模" | "建模" | "建模论文" | "modeling" => "modeling",
        "数学建模o奖" | "建模o奖" | "modeling_outstanding" | "outstanding" => "modeling_outstanding",
        "实验" | "实验报告" | "experiment" => "lab",
        "实践" | "调研" | "调研报告" | "practice" | "report" => "practice",
        "总结" | "工作总结" | "work_summary" => "summary",
        "通知" | "notify" => "notice",
        "纪要" | "会议纪要" | "meeting" => "minutes",
        "白皮书" | "whitepaper" => "whitepaper",
        "手册" | "产品手册" | "manual" => "manual",
        "新闻" | "新闻稿" | "news" => "news",
        "小说" | "novel" | "fiction" => "novel",
        "剧本" | "戏剧" | "drama" | "script" => "drama",
        "散文" | "随笔" | "essay" => "essay",
        "通用" | "doc" => "general",
        _ => key.as_str(),
    };
    all().iter().find(|t| t.id == canonical)
}

/// `profile` 参数的兼容映射。
pub fn id_for_profile(profile: Profile) -> &'static str {
    match profile {
        Profile::Experiment => "lab",
        Profile::Paper => "paper",
        Profile::Practice => "practice",
        Profile::General => "general",
    }
}

/// 自动识别:标题命中权重 3、正文前 400 字权重 1,公文文号额外加权。
pub fn detect(title: &str, body: &str) -> &'static Template {
    let probe: String = body.chars().take(400).collect();
    let mut best = &all()[all().len() - 1];
    let mut best_score = 0usize;
    for t in all() {
        let mut score = hits(title, t.keys) * 3 + hits(&probe, t.keys);
        if t.id == "official" && (title.contains('〔') || probe.contains('〔')) {
            score += 3;
        }
        if t.id == "paper" && probe.contains("摘要") && probe.contains("关键词") {
            score += 2;
        }
        if score > best_score {
            best = t;
            best_score = score;
        }
    }
    best
}

fn hits(text: &str, keys: &[&str]) -> usize {
    keys.iter().filter(|k| text.contains(*k)).count()
}

/// 最终版式的环境提示;当前仅公文需要本机字体可用性检查。
pub fn font_warnings(style: &DocStyle) -> Vec<String> {
    if style.heading_east_asia_levels.is_some() {
        official::missing_font_warnings(style)
    } else {
        Vec::new()
    }
}

/// 模板对应的版式(基础版式 + 模板覆盖)。
pub fn style_of(id: &str) -> DocStyle {
    let t = lookup(id).unwrap_or(&TEMPLATES[TEMPLATES.len() - 1]);
    let mut style = DocStyle::for_profile(t.profile);
    style.numbering = t.numbering;
    match t.id {
        "official" => official::apply(&mut style),
        "minutes" => business::apply_minutes(&mut style),
        "thesis" => thesis::apply(&mut style),
        "book" => book::apply(&mut style),
        "whitepaper" => manual::apply_whitepaper(&mut style),
        "manual" => manual::apply_manual(&mut style),
        "news" => manual::apply_news(&mut style),
        _ => {}
    }
    style
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
