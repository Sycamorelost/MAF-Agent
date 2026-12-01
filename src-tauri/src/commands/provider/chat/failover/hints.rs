//! 工具轮次的三类提醒文案(纯函数,便于单独审阅与测试)。

use crate::provider::ChatMessage;

use super::guards::{todos_exist, todos_sync_needed};

/// 工具轮次后的全部提醒;集中组装避免主循环膨胀,并保持既有触发顺序。
#[allow(clippy::too_many_arguments)]
pub(super) async fn after_tool_hints(
    round: usize,
    write_calls: usize,
    wrote_todos: bool,
    all_ok: bool,
    denied: bool,
    session_id: &Option<String>,
    hint_sent: &mut bool,
    idle_rounds: &mut u32,
    verification_stop: Option<String>,
) -> Vec<ChatMessage> {
    let mut out = Vec::new();
    if let Some(m) = complexity_hint(
        round,
        write_calls,
        wrote_todos,
        todos_exist(session_id).await,
        hint_sent,
    ) {
        out.push(m);
    }
    if let Some(m) = failure_hint(all_ok, denied) {
        out.push(m);
    }
    if let Some(content) = verification_stop {
        out.push(ChatMessage {
            role: "system".into(),
            content,
            ..Default::default()
        });
    }
    if let Some(m) = todo_idle_hint(
        wrote_todos,
        idle_rounds,
        todos_sync_needed(session_id).await,
    ) {
        out.push(m);
    }
    out
}

/// 智能建档:已多轮工具/多次写文件但仍无清单 → 只提醒一次;简单任务不打扰。
pub(super) fn complexity_hint(
    round: usize,
    write_calls: usize,
    wrote_todos: bool,
    has_todos: bool,
    sent: &mut bool,
) -> Option<ChatMessage> {
    if *sent || wrote_todos || (round < 2 && write_calls < 2) || has_todos {
        return None;
    }
    *sent = true;
    Some(ChatMessage {
        role: "system".into(),
        content: "提醒:本轮任务已涉及多轮工具调用或多次文件改动。若它确实包含 3 个以上步骤或多个文件,请先用 todo_write 建立任务清单,并在每完成一步后立即更新;若只有一步,请忽略本提醒继续完成。"
            .into(),
        ..Default::default()
    })
}

/// 工具全部失败且非用户拒绝(如 server 未启用/执行报错)→ 提醒模型别再重试同一工具。
pub(super) fn failure_hint(all_ok: bool, denied: bool) -> Option<ChatMessage> {
    if all_ok || denied {
        return None;
    }
    Some(ChatMessage {
        role: "system".into(),
        content: "上一轮工具调用未成功。请勿重复调用同一工具,直接基于现有信息回答用户。".into(),
        ..Default::default()
    })
}

/// 任务清单多轮未同步:随下一轮请求顺带提醒(不额外消耗轮次)。
pub(super) fn todo_idle_hint(
    wrote_todos: bool,
    idle: &mut u32,
    sync_needed: bool,
) -> Option<ChatMessage> {
    *idle = if wrote_todos { 0 } else { *idle + 1 };
    if *idle < 3 || !sync_needed {
        return None;
    }
    *idle = 0;
    Some(ChatMessage {
        role: "system".into(),
        content: "提醒:任务清单已多轮未更新。每完成一步须立即调用 todo_write(完成项→completed、下一项→in_progress),保持面板进度实时同步。"
            .into(),
        ..Default::default()
    })
}
