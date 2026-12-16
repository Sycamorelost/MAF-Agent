//! 数学建模竞赛论文模板:九段结构 + 附录,引用默认 GB/T 7714。
//!
//! 摘要页按 MCM Summary Sheet 字段化:赛题号必填,摘要 / 关键词 / 结论缺一即阻断导出;
//! 队伍信息可选,复用封面作者与单位字段。

use super::super::profile::Profile;
use super::super::style::HeadingNumbering;
use super::{Template, TemplateSpec};

pub(super) const TEMPLATE: Template = Template {
    id: "modeling",
    name: "数学建模",
    profile: Profile::Paper,
    numbering: HeadingNumbering::Academic,
    keys: &[
        "数学建模",
        "赛题",
        "问题重述",
        "模型假设",
        "符号说明",
        "敏感性分析",
        "模型评价",
    ],
    skeleton: &[
        "摘要",
        "问题重述",
        "模型假设",
        "符号说明",
        "模型建立与求解",
        "结果检验",
        "敏感性分析",
        "模型评价与推广",
        "参考文献",
        "附录",
    ],
    hints: "建模体:摘要页含赛题号/关键词/摘要/结论;正文九段,公式与图表连续编号,数值需给出校验与敏感性;引用用 GB/T 7714。",
};

/// 美赛 O 奖（outstanding）英文模板：Summary Sheet + O 奖骨架。
/// 与中文 `modeling` 模板并存，通过 `doc_kind=modeling_outstanding` 或 `template=modeling_outstanding` 启用。
pub(super) const TEMPLATE_OUTSTANDING: Template = Template {
    id: "modeling_outstanding",
    name: "数学建模O奖(英文)",
    profile: Profile::Paper,
    numbering: HeadingNumbering::Academic,
    keys: &[
        "Summary Sheet",
        "Keywords",
        "MCM",
        "ICM",
        "Assumptions",
        "Notation",
        "Data Processing",
        "Sensitivity",
        "Strengths",
        "Weakness",
    ],
    skeleton: &[
        "Summary Sheet",
        "Introduction",
        "Assumptions and Justification",
        "Notation",
        "Data Processing",
        "Task 1",
        "Task 2",
        "Task 3",
        "Sensitivity Analysis",
        "Evaluation of Model",
        "References",
    ],
    hints: "O奖英文模板:Summary Sheet 独立成页(按 Task 分段+定量结果+Keywords);正文英文被动语态;Data Processing 含清洗与概览;Evaluation 拆 Strengths/Weakness;引用 APA。",
};

pub(super) const SPEC: TemplateSpec = TemplateSpec {
    cover_fields: &["赛题号", "队伍", "作者", "单位", "日期"],
    ..TemplateSpec::DEFAULT
};

/// 建模摘要页字段校验;通过返回 Ok,缺字段返回可直接展示给模型的错误。
pub fn validate_summary(req: &super::super::DocRequest) -> Result<(), String> {
    let kind = req.doc_kind.as_deref().unwrap_or("").trim();
    let template_id = req.effective_template().id;
    let is_chinese = kind.eq_ignore_ascii_case("modeling") || template_id == "modeling";
    let is_outstanding =
        kind.eq_ignore_ascii_case("modeling_outstanding") || template_id == "modeling_outstanding";
    if !is_chinese && !is_outstanding {
        return Ok(());
    }
    let mut missing = Vec::new();
    if req.meta.problem_id.trim().is_empty() {
        missing.push("赛题号(meta.problem_id)");
    }
    if is_outstanding {
        // 英文 O 奖模板：Summary + Keywords + 定量数字
        if !req.body.contains("Summary") {
            missing.push("Summary");
        }
        if !req.body.contains("Keywords") {
            missing.push("Keywords");
        }
    } else {
        if !req.body.contains("摘要") {
            missing.push("摘要");
        }
        if !req.body.contains("关键词") {
            missing.push("关键词");
        }
        if !req.body.contains("结论") && !req.body.contains("模型评价与推广") {
            missing.push("结论(或模型评价与推广)");
        }
    }
    if missing.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "建模论文摘要页缺少必填字段:{};补齐后再导出",
            missing.join("、")
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fs::docgen::DocRequest;

    fn valid() -> DocRequest {
        DocRequest {
            title: "2026 建模赛题".into(),
            body: "## 摘要\n\n本文求解排产优化。\n\n**关键词**:整数规划;排产\n\n## 问题重述\n\n…\n\n## 模型评价与推广\n\n…".into(),
            doc_kind: Some("modeling".into()),
            template: Some("modeling".into()),
            ..Default::default()
        }
    }

    #[test]
    fn summary_requires_problem_id_and_keywords() {
        let mut req = valid();
        req.meta.problem_id = "A2026".into();
        assert!(validate_summary(&req).is_ok());

        req.meta.problem_id.clear();
        let err = validate_summary(&req).unwrap_err();
        assert!(err.contains("赛题号"), "{err}");

        req.meta.problem_id = "A2026".into();
        req.body = "## 摘要\n\n这里只有一段正文。".into();
        let err = validate_summary(&req).unwrap_err();
        assert!(err.contains("关键词") && err.contains("结论"), "{err}");
    }

    #[test]
    fn summary_check_ignores_other_kinds() {
        let mut req = valid();
        req.doc_kind = Some("general".into());
        req.template = Some("general".into());
        req.body = "随便写写".into();
        assert!(validate_summary(&req).is_ok());
    }

    #[test]
    fn outstanding_template_requires_summary_and_keywords() {
        let mut req = valid();
        req.doc_kind = Some("modeling_outstanding".into());
        req.template = Some("modeling_outstanding".into());
        req.meta.problem_id = "C2025".into();
        req.body = "## Summary\n\nIn Question 1, ...\n\nKeywords: Tobit, Hurdle\n".into();
        assert!(validate_summary(&req).is_ok());

        // 缺 Keywords 应阻断
        req.body = "## Summary\n\nIn Question 1, ...\n".into();
        let err = validate_summary(&req).unwrap_err();
        assert!(err.contains("Keywords"), "{err}");

        // 缺 Summary 应阻断
        req.body = "## Introduction\n\nKeywords: Tobit\n".into();
        let err = validate_summary(&req).unwrap_err();
        assert!(err.contains("Summary"), "{err}");
    }
}
