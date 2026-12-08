//! 决策摘要与自然语言跳过识别(纯函数,便于单测与复用)。

use super::{DecisionAnswer, DecisionRequest};

/// 生成展示给用户的摘要(消息流与恢复视图共用同一份文本)。
pub fn summary_text(
    request: &DecisionRequest,
    resolution: &str,
    answers: &[DecisionAnswer],
    note: &str,
) -> String {
    if resolution == "cancelled" {
        return format!("「{}」的需求决策已取消,本次任务已停止。", request.topic);
    }
    let mut lines: Vec<String> = Vec::new();
    for q in &request.questions {
        let Some(a) = answers.iter().find(|a| a.question_id == q.id) else {
            let missing = if resolution == "auto_decide" {
                "由模型选择(见回复中的假设说明)"
            } else {
                "未指定"
            };
            lines.push(format!("- {}:{missing}", q.prompt));
            continue;
        };
        let titles: Vec<&str> = a
            .selected
            .iter()
            .filter_map(|id| q.options.iter().find(|o| &o.id == id))
            .map(|o| o.title.as_str())
            .collect();
        let mut value = titles.join("、");
        if !a.custom.is_empty() {
            if value.is_empty() {
                value = a.custom.clone();
            } else {
                value = format!("{value}(补充:{})", a.custom);
            }
        }
        if value.is_empty() {
            value = if resolution == "auto_decide" {
                "由模型选择(见回复中的假设说明)".into()
            } else {
                "未指定".into()
            };
        }
        lines.push(format!("- {}:{value}", q.prompt));
    }
    if !note.is_empty() {
        lines.push(format!("- 整卡补充:{note}"));
    }
    let head = if resolution == "auto_decide" {
        format!(
            "「{}」已自动决策(以下为模型自行采用的方案与假设,不是用户选择):",
            request.topic
        )
    } else {
        format!("「{}」已按你的决策继续:", request.topic)
    };
    format!("{head}\n{}", lines.join("\n"))
}

/// 用户明确表示「自己决定/不用问」时,当前任务直接进入自动决策。
///
/// 只匹配语义明确的短语;普通的「按最佳实践」等仅约束单个问题,不应扩展为全局跳过。
pub fn explicit_auto_hint(text: &str) -> bool {
    const PHRASES: &[&str] = &[
        "别问我",
        "不要问我",
        "不用问我",
        "不必问我",
        "别再问",
        "不用再问",
        "不要询问",
        "不用询问",
        "不再询问",
        "由你决定",
        "你来决定",
        "你决定",
        "自行决定",
        "自己决定",
        "你看着办",
        "看着办",
        "随便你",
        "都听你的",
        "由你来做主",
        "你来做主",
        "不用确认",
        "无需确认",
        "don't ask me",
        "you decide",
        "up to you",
        "use your judgment",
        "decide yourself",
    ];
    let lower = text.to_lowercase();
    PHRASES.iter().any(|p| lower.contains(p))
}
