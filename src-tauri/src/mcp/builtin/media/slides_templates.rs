//! 演示文稿场景模板:组会 / 进度 / 答辩 / 工作汇报 / 数据分析 /
//! 授课 / 路演 / 培训。
//!
//! 模板提供「推荐页序 + 主题 + 数据要求」,不做渲染;`slides_export` 据此:
//! 1) 未显式传 theme 时采用模板主题;
//! 2) 出包后在回执里给出结构与数据缺口建议(不阻断、不改写用户内容);
//! 3) 新场景(授课/路演/培训)声明必备字段,缺字段时返回可定位错误。

use super::slides::{Layout, Slide};

pub(super) struct SlideTemplate {
    pub id: &'static str,
    pub name: &'static str,
    /// 默认主题(用户显式主题优先)
    pub theme: &'static str,
    /// 推荐最少页数
    pub min_pages: usize,
    pub need_chart: bool,
    pub need_table: bool,
    pub need_kpi: bool,
    /// 推荐页序(回执展示)
    pub plan: &'static str,
    /// 必备字段(阻断);空表示只做非阻断建议
    pub required: &'static [&'static str],
}

const TEMPLATES: &[SlideTemplate] = &[
    SlideTemplate {
        id: "group-meeting",
        name: "组会汇报",
        theme: "academic",
        min_pages: 8,
        need_chart: true,
        need_table: false,
        need_kpi: true,
        plan: "封面 → 本期概览(KPI) → 已完成 → 结果图表 → 问题与阻塞 → 下周计划 → 讨论",
        required: &[],
    },
    SlideTemplate {
        id: "progress",
        name: "进度汇报",
        theme: "corporate",
        min_pages: 8,
        need_chart: false,
        need_table: true,
        need_kpi: true,
        plan: "封面 → 目标与范围 → 里程碑表 → 完成度(KPI) → 风险与应对 → 资源需求 → 下一步",
        required: &[],
    },
    SlideTemplate {
        id: "defense",
        name: "答辩",
        theme: "academic",
        min_pages: 12,
        need_chart: true,
        need_table: true,
        need_kpi: false,
        plan: "封面 → 背景 → 问题定义 → 方法(图) → 实验设置(表) → 结果(图) → 对比/消融 → 结论 → 展望 → 致谢 Q&A",
        required: &[],
    },
    SlideTemplate {
        id: "work-summary",
        name: "工作汇报总结",
        theme: "corporate",
        min_pages: 9,
        need_chart: true,
        need_table: true,
        need_kpi: true,
        plan: "封面 → 关键指标(KPI) → 业务回顾(图) → 重点工作(表) → 问题与改进 → 下阶段规划 → 结束",
        required: &[],
    },
    SlideTemplate {
        id: "data-analysis",
        name: "数据分析",
        theme: "modern",
        min_pages: 9,
        need_chart: true,
        need_table: true,
        need_kpi: true,
        plan: "封面 → 结论先行(KPI) → 数据概览(表) → 维度拆解(图) → 归因 → 建议 → 附录口径",
        required: &[],
    },
    SlideTemplate {
        id: "lecture",
        name: "授课课件",
        theme: "academic",
        min_pages: 8,
        need_chart: false,
        need_table: false,
        need_kpi: false,
        plan: "封面 → 课程目标 → 知识点讲解 → 示例 → 练习(含答案) → 小结",
        required: &["练习", "答案"],
    },
    SlideTemplate {
        id: "pitch",
        name: "路演/发布",
        theme: "vibrant",
        min_pages: 8,
        need_chart: true,
        need_table: false,
        need_kpi: true,
        plan: "封面 → 问题 → 方案 → 数据(图表/KPI) → 行动号召",
        required: &["问题", "方案", "数据", "行动"],
    },
    SlideTemplate {
        id: "training",
        name: "培训材料",
        theme: "corporate",
        min_pages: 7,
        need_chart: false,
        need_table: false,
        need_kpi: false,
        plan: "封面 → 培训目标 → 操作步骤 → 检查点 → 常见问题 → 总结",
        required: &["目标", "步骤", "检查点"],
    },
    SlideTemplate {
        id: "reading-notes",
        name: "读书笔记",
        theme: "academic",
        min_pages: 5,
        need_chart: false,
        need_table: false,
        need_kpi: false,
        plan: "封面(书名/作者) → 章节卡片 → 金句摘录(含页码或来源) → 我的思考 → 行动清单",
        // 作者写进封面副标题;卡片承载章节要点;摘录必须带出处才能回溯原文
        required: &["作者", "章节", "卡片", "摘录"],
    },
];

pub(super) fn lookup(raw: &str) -> Option<&'static SlideTemplate> {
    let key = raw.trim().to_ascii_lowercase();
    let canonical = match key.as_str() {
        "组会" | "组会汇报" | "group" | "weekly" => "group-meeting",
        "进度" | "进度汇报" | "milestone" => "progress",
        "答辩" | "thesis-defense" | "defence" => "defense",
        "总结" | "工作汇报" | "汇报" | "summary" => "work-summary",
        "数据分析" | "analysis" | "data" => "data-analysis",
        "授课" | "课件" | "lecture" | "teaching" => "lecture",
        "路演" | "发布" | "pitch" | "launch" => "pitch",
        "培训" | "training" | "onboarding" => "training",
        "读书" | "读书笔记" | "reading" | "book-notes" => "reading-notes",
        _ => key.as_str(),
    };
    TEMPLATES.iter().find(|t| t.id == canonical)
}

/// 场景必备字段是否满足;关键词只用于容错匹配,失败时给出字段名。
/// `subtitle` 是封面副标题(读书笔记用它承载作者/译者/出版社)。
fn satisfied(field: &str, subtitle: Option<&str>, slides: &[Slide]) -> bool {
    let text = |s: &Slide| {
        let mut t = format!("{} {}", s.title, s.bullets.join(" "));
        if let Some(n) = &s.notes {
            t.push(' ');
            t.push_str(n);
        }
        if let Some(tb) = &s.table {
            t.push(' ');
            t.push_str(&tb.header.join(" "));
            for r in &tb.rows {
                t.push(' ');
                t.push_str(&r.join(" "));
            }
        }
        for c in &s.cards {
            t.push(' ');
            t.push_str(&c.title);
            t.push(' ');
            t.push_str(&c.text);
        }
        if let Some(q) = &s.quote {
            t.push(' ');
            t.push_str(&q.text);
            t.push(' ');
            t.push_str(&q.source);
        }
        t
    };
    let any_word = |words: &[&str]| {
        slides
            .iter()
            .any(|s| words.iter().any(|w| text(s).contains(w)))
    };
    match field {
        "数据" => {
            slides
                .iter()
                .any(|s| s.chart.is_some() || s.table.is_some() || !s.kpis.is_empty())
                || any_word(&["数据", "指标"])
        }
        "练习" => any_word(&["练习", "习题", "自测", "作业"]),
        "答案" => any_word(&["答案", "参考答案", "解析", "解答"]),
        "问题" => any_word(&["问题", "痛点", "挑战"]),
        "方案" => any_word(&["方案", "解决方案", "产品", "解法"]),
        "行动" => any_word(&["行动", "下一步", "计划", "号召", "落地"]),
        "目标" => any_word(&["目标", "学习目标", "课程目标"]),
        "步骤" => any_word(&["步骤", "流程", "操作", "做法"]),
        "检查点" => any_word(&["检查点", "自测", "验收", "练习"]),
        "作者" => {
            subtitle.is_some_and(|s| !s.trim().is_empty())
                || any_word(&["作者", "著", "译者", "出版社"])
        }
        "章节" => any_word(&["章", "节", "Chapter", "chapter"]),
        "卡片" => slides.iter().any(|s| !s.cards.is_empty()),
        "摘录" => slides.iter().any(|s| {
            s.quote
                .as_ref()
                .is_some_and(|q| !q.source.trim().is_empty())
        }),
        _ => true,
    }
}

impl SlideTemplate {
    /// 必备字段校验:缺字段是阻断错误,不是建议。
    pub(super) fn validate(&self, subtitle: Option<&str>, slides: &[Slide]) -> Result<(), String> {
        for field in self.required {
            if !satisfied(field, subtitle, slides) {
                return Err(format!(
                    "{} 模板缺少必备字段「{}」:请在对应页补齐(推荐页序:{})",
                    self.name, field, self.plan
                ));
            }
        }
        Ok(())
    }
}

impl SlideTemplate {
    /// 结构/数据缺口提示;空表示符合模板要求。
    pub(super) fn warnings(&self, slides: &[Slide]) -> Vec<String> {
        let mut out = Vec::new();
        if slides.len() < self.min_pages {
            out.push(format!(
                "页数 {} 偏少,{}模板建议至少 {} 页",
                slides.len(),
                self.name,
                self.min_pages
            ));
        }
        let has_chart = slides.iter().any(|s| s.chart.is_some());
        let has_table = slides.iter().any(|s| s.table.is_some());
        let has_kpi = slides.iter().any(|s| !s.kpis.is_empty());
        if self.need_chart && !has_chart {
            out.push("缺少图表页:结果/趋势用 chart 呈现,比纯文字更有说服力".into());
        }
        if self.need_table && !has_table {
            out.push("缺少表格页:里程碑/对比数据建议用 table 版式".into());
        }
        if self.need_kpi && !has_kpi {
            out.push("缺少指标卡:开头用 kpi 放 2-4 个关键数字".into());
        }
        let has_closing = slides
            .iter()
            .any(|s| matches!(s.layout, Layout::Closing | Layout::Section));
        if matches!(self.id, "defense" | "group-meeting") && !has_closing {
            out.push("建议结尾加 closing 页(讨论 / Q&A)".into());
        }
        out
    }

    /// 回执中的结构建议。
    pub(super) fn plan_hint(&self) -> String {
        format!("{}模板建议页序:{}", self.name, self.plan)
    }
}

#[cfg(test)]
#[path = "slides_templates_tests.rs"]
mod tests;
