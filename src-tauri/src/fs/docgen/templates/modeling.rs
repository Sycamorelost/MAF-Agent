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

pub(super) const SPEC: TemplateSpec = TemplateSpec {
    cover_fields: &["赛题号", "队伍", "作者", "单位", "日期"],
    ..TemplateSpec::DEFAULT
};

/// 建模摘要页字段校验;通过返回 Ok,缺字段返回可直接展示给模型的错误。
pub fn validate_summary(req: &super::super::DocRequest) -> Result<(), String> {
    let by_kind = req
        .doc_kind
        .as_deref()
        .is_some_and(|k| k.trim().eq_ignore_ascii_case("modeling"));
    if !by_kind && req.effective_template().id != "modeling" {
        return Ok(());
    }
    let mut missing = Vec::new();
    if req.meta.problem_id.trim().is_empty() {
        missing.push("赛题号(meta.problem_id)");
    }
    if !req.body.contains("摘要") {
        missing.push("摘要");
    }
    if !req.body.contains("关键词") {
        missing.push("关键词");
    }
    if !req.body.contains("结论") && !req.body.contains("模型评价与推广") {
        missing.push("结论(或模型评价与推广)");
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
}
