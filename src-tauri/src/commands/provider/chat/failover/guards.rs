//! 生成轮次的轻量判定辅助。

use std::time::{Duration, Instant};

/// 整体生成剩余预算(总时长扣掉已用)。
pub(super) fn remaining_budget(started: &Instant, total: Duration) -> Duration {
    total.saturating_sub(started.elapsed())
}

/// 整轮生成超时的统一提示:明确保留已生成内容(前端据此不丢弃正文)。
pub(super) fn timeout_message(minutes: u32) -> String {
    format!("生成超时(总时长超过 {minutes} 分钟),已中断;已生成内容会保留。")
}

/// 任务清单同步提醒的触发条件:会话存在未完成任务(in_progress/pending)。
/// 读库失败按「不需要」处理,绝不因面板状态影响主流。
pub(super) async fn todos_sync_needed(session_id: &Option<String>) -> bool {
    let Some(sid) = session_id.clone() else {
        return false;
    };
    if !crate::db::is_initialized() {
        return false;
    }
    crate::db::with_conn_blocking(move |conn| crate::db::todos::list(conn, &sid))
        .await
        .map(|items| {
            items
                .iter()
                .any(|t| matches!(t.status.as_str(), "in_progress" | "pending"))
        })
        .unwrap_or(false)
}

/// 会话是否已有任务清单(读库失败按「已有」处理,避免因 DB 抖动误提醒)。
pub(super) async fn todos_exist(session_id: &Option<String>) -> bool {
    let Some(sid) = session_id.clone() else {
        return true;
    };
    if !crate::db::is_initialized() {
        return true;
    }
    crate::db::with_conn_blocking(move |conn| crate::db::todos::list(conn, &sid))
        .await
        .map(|items| !items.is_empty())
        .unwrap_or(true)
}

/// 收尾答复是否在等待用户决策:尾部出现疑问标点即视为阻塞于用户输入,
/// 此时任务清单未更新是正确状态,不做「先同步清单」补轮(否则会空转刷屏)。
pub(super) fn awaiting_user_decision(text: &str) -> bool {
    let tail: String = text.chars().rev().take(240).collect();
    tail.contains('？') || tail.contains('?')
}
