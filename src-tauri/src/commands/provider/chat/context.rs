//! 上下文预算裁剪 + 跨轮压缩应用(200 轮工具调用时防止上下文无限膨胀)。
//!
//! P0 变更:
//!   - 去掉隐藏的「40 条」硬上限 —— 会话 `max_context_messages=0` 真正表示「全部」,
//!     只按模型预算裁剪;非 0 时按用户显式设置保留最近 N 条;
//!   - 新增跨轮摘要的应用:按持久化水位线丢弃旧消息,把摘要作为 system 前置。

use crate::provider::ChatMessage;

use super::super::context_budget::ContextBudget;

/// 跨轮压缩摘要的消息标记(用于识别/合并旧摘要,避免叠加多份)。
pub(crate) const SUMMARY_MARKER: &str = "【前情摘要】";

/// 是否是「早期对话摘要」system 消息。
pub(crate) fn is_summary_message(m: &ChatMessage) -> bool {
    m.role == "system" && m.content.starts_with(SUMMARY_MARKER)
}

/// 是否超预算(触发 LLM 压缩;压缩后仍超限由 prune_context 硬裁剪兜底)。
pub(crate) fn context_over_budget(messages: &[ChatMessage], budget: &ContextBudget) -> bool {
    budget.over(messages)
}

/// 应用已落库的跨轮摘要:丢弃水位线及之前的历史消息,在 system 之后插入摘要。
///
/// 只丢弃 `id > 0` 的历史消息;本轮新消息 / 工具回合(id=0)始终保留。
pub(crate) fn apply_stored_compaction(
    messages: &mut Vec<ChatMessage>,
    through_msg_id: i64,
    summary: &str,
) {
    let summary = summary.trim();
    if through_msg_id <= 0 || summary.is_empty() {
        return;
    }
    messages.retain(|m| m.id == 0 || m.id > through_msg_id);
    let at = messages
        .iter()
        .position(|m| m.role != "system")
        .unwrap_or(messages.len());
    messages.insert(
        at,
        ChatMessage {
            role: "system".into(),
            content: format!("{SUMMARY_MARKER}以下为更早对话的压缩摘要,细节已省略:\n{summary}"),
            ..Default::default()
        },
    );
}

/// 会话级条数窗口:只保留最近 `max` 条非 system 消息(0 = 不限制)。
///
/// 这是用户在会话设置里显式选择的语义(0 = 全部),不再叠加任何隐藏硬上限。
pub(crate) fn apply_session_window(messages: &mut Vec<ChatMessage>, max: usize) {
    if max == 0 {
        return;
    }
    let non_system = messages.iter().filter(|m| m.role != "system").count();
    if non_system <= max {
        return;
    }
    let mut keep: Vec<ChatMessage> = Vec::new();
    for m in messages.iter().rev() {
        if m.role == "system" {
            continue;
        }
        if keep.len() >= max {
            break;
        }
        keep.push(m.clone());
    }
    keep.reverse();
    // 丢掉开头没有对应 assistant 的 tool 结果(否则协议 400)
    while keep.first().map(|m| m.role == "tool").unwrap_or(false) {
        keep.remove(0);
    }
    messages.retain(|m| m.role == "system");
    messages.extend(keep);
}

/// 裁剪过长的工具调用上下文:
///   - 永远保留 system;
///   - 其余按预算保留最近若干条(不再有条数硬上限);
///   - 裁剪后若开头是孤立的 tool 消息(其 assistant 已被裁掉),一并丢弃,
///     否则 OpenAI function-calling 协议不合法(400)。
pub(crate) fn prune_context(messages: &mut Vec<ChatMessage>, budget: &ContextBudget) {
    let mut weight: usize = messages.iter().map(|m| budget.weight(m)).sum();
    if weight <= budget.limit() {
        return;
    }

    // 只移动原消息,不克隆内容;后续用下标定位待丢弃前缀,避免反复 remove(0)。
    let mut system = Vec::new();
    let mut tail = Vec::new();
    for m in messages.drain(..) {
        if m.role == "system" {
            system.push(m);
        } else {
            tail.push(m);
        }
    }

    let mut drop_before = 0;
    while weight > budget.limit() && tail.len() - drop_before > 1 {
        weight = weight.saturating_sub(budget.weight(&tail[drop_before]));
        drop_before += 1;
    }
    // 丢掉开头没有对应 assistant 的 tool 结果
    while drop_before < tail.len() && tail[drop_before].role == "tool" {
        drop_before += 1;
    }
    tail.drain(..drop_before);

    messages.extend(system);
    messages.extend(tail);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::provider::{ToolCall, ToolCallFunction};

    fn msg(role: &str, content: String) -> ChatMessage {
        ChatMessage {
            role: role.into(),
            content,
            ..Default::default()
        }
    }

    fn tool_call_msg(content: String, id: &str) -> ChatMessage {
        ChatMessage {
            role: "assistant".into(),
            content,
            images: vec!["data:image/png;base64,QQ==".into()],
            tool_calls: Some(vec![ToolCall {
                id: id.into(),
                r#type: "function".into(),
                function: ToolCallFunction {
                    name: "fs_read".into(),
                    arguments: format!("{{\"id\":\"{id}\"}}"),
                },
            }]),
            reasoning_content: Some("思考过程".into()),
            id: 7,
            ..Default::default()
        }
    }

    // 优化前实现的逐行参考:所有一致性用例都以它为准,而不是重新描述新算法。
    fn legacy_prune_context(messages: &mut Vec<ChatMessage>, budget: &ContextBudget) {
        let total: usize = messages.iter().map(|m| budget.weight(m)).sum();
        if total <= budget.limit() {
            return;
        }
        let system: Vec<ChatMessage> = messages
            .iter()
            .filter(|m| m.role == "system")
            .cloned()
            .collect();
        let mut tail: Vec<ChatMessage> = messages
            .iter()
            .filter(|m| m.role != "system")
            .cloned()
            .collect();
        let mut weight: usize = system
            .iter()
            .chain(tail.iter())
            .map(|m| budget.weight(m))
            .sum();
        while weight > budget.limit() && tail.len() > 1 {
            weight = weight.saturating_sub(budget.weight(&tail[0]));
            tail.remove(0);
        }
        while tail.first().map(|m| m.role == "tool").unwrap_or(false) {
            tail.remove(0);
        }
        messages.clear();
        messages.extend(system);
        messages.extend(tail);
    }

    fn assert_same_messages(actual: &[ChatMessage], expected: &[ChatMessage]) {
        assert_eq!(actual.len(), expected.len(), "消息条数不同");
        for (index, (a, e)) in actual.iter().zip(expected).enumerate() {
            assert_eq!(a.role, e.role, "消息 {index} role 不同");
            assert_eq!(a.content, e.content, "消息 {index} content 不同");
            assert_eq!(a.images, e.images, "消息 {index} images 不同");
            assert_eq!(
                a.tool_call_id, e.tool_call_id,
                "消息 {index} tool_call_id 不同"
            );
            assert_eq!(
                a.reasoning_content, e.reasoning_content,
                "消息 {index} reasoning_content 不同"
            );
            assert_eq!(a.id, e.id, "消息 {index} id 不同");
            let ac = a.tool_calls.as_deref();
            let ec = e.tool_calls.as_deref();
            assert_eq!(
                ac.map(<[ToolCall]>::len),
                ec.map(<[ToolCall]>::len),
                "消息 {index} tool_calls 结构不同"
            );
            if let (Some(ac), Some(ec)) = (ac, ec) {
                for (call_index, (ac, ec)) in ac.iter().zip(ec).enumerate() {
                    assert_eq!(ac.id, ec.id, "消息 {index} 工具 {call_index} id 不同");
                    assert_eq!(
                        ac.r#type, ec.r#type,
                        "消息 {index} 工具 {call_index} type 不同"
                    );
                    assert_eq!(
                        ac.function.name, ec.function.name,
                        "消息 {index} 工具 {call_index} name 不同"
                    );
                    assert_eq!(
                        ac.function.arguments, ec.function.arguments,
                        "消息 {index} 工具 {call_index} arguments 不同"
                    );
                }
            }
        }
    }

    fn assert_matches_legacy(name: &str, original: Vec<ChatMessage>, budget: &ContextBudget) {
        let mut expected = original.clone();
        legacy_prune_context(&mut expected, budget);
        let mut actual = original;
        prune_context(&mut actual, budget);
        assert_same_messages(&actual, &expected);
        assert_eq!(
            format!("{actual:?}"),
            format!("{expected:?}"),
            "用例 {name}"
        );
    }

    #[test]
    fn prune_matches_legacy_at_budget_boundaries() {
        let budget = ContextBudget::unknown();
        let limit = budget.limit();
        assert_matches_legacy(
            "恰好预算",
            vec![
                msg("system", "s".into()),
                msg("user", "中".repeat(limit - 2)),
                msg("assistant", "z".into()),
            ],
            &budget,
        );
        assert_matches_legacy(
            "超出一个字符",
            vec![
                msg("system", "s".into()),
                msg("user", "x".repeat(limit - 1)),
                msg("assistant", "z".into()),
            ],
            &budget,
        );
        assert_matches_legacy(
            "最后一条本身超预算",
            vec![
                msg("system", "s".into()),
                msg("user", "x".repeat(limit)),
                msg("assistant", "y".repeat(limit + 1)),
            ],
            &budget,
        );
    }

    #[test]
    fn prune_matches_legacy_for_systems_long_text_and_tools() {
        let budget = ContextBudget::unknown();
        let mut orphan = tool_call_msg("a".repeat(20_000), "drop-me");
        orphan.id = 9;
        let cases = vec![
            (
                "交错 system 与长文本",
                vec![
                    msg("user", "u".repeat(30_000)),
                    msg("system", "system-1".into()),
                    msg("assistant", "a".repeat(30_000)),
                    msg("system", "system-2".into()),
                    msg("user", "最新问题".into()),
                ],
            ),
            (
                "预算边界落在 assistant 后并裁掉孤儿 tool 链",
                vec![
                    msg("system", "s".into()),
                    msg("user", "u".repeat(20_000)),
                    orphan,
                    ChatMessage {
                        role: "tool".into(),
                        content: "r".repeat(20_000),
                        tool_call_id: Some("drop-me".into()),
                        id: 10,
                        ..Default::default()
                    },
                    msg("tool", "第二个孤儿".into()),
                    msg("user", "最新问题".into()),
                ],
            ),
            (
                "保留带完整字段的 tool_calls",
                vec![
                    msg("system", "s".into()),
                    msg("user", "u".repeat(budget.limit())),
                    tool_call_msg("调用工具".into(), "keep-me"),
                    ChatMessage {
                        role: "tool".into(),
                        content: "工具结果".into(),
                        tool_call_id: Some("keep-me".into()),
                        id: 8,
                        ..Default::default()
                    },
                ],
            ),
        ];
        for (name, messages) in cases {
            assert_matches_legacy(name, messages, &budget);
        }
    }

    #[test]
    fn prune_under_budget_is_byte_for_byte_untouched() {
        let budget = ContextBudget::unknown();
        let original = vec![
            msg("system", "s".into()),
            msg("user", "短问题".into()),
            tool_call_msg("短回答".into(), "c1"),
        ];
        let mut actual = original.clone();
        prune_context(&mut actual, &budget);
        assert_same_messages(&actual, &original);
    }

    #[test]
    fn prune_matches_legacy_for_many_long_messages() {
        let budget = ContextBudget::unknown();
        let mut messages = vec![msg("system", "s".repeat(100))];
        for i in 0..80 {
            messages.push(msg("user", format!("{i}:{}", "长".repeat(1_500))));
            messages.push(msg("assistant", "答".repeat(900 + i)));
        }
        assert_matches_legacy("多轮长消息", messages, &budget);
    }
}
