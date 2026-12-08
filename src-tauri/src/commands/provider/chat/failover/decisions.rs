//! 需求决策在 failover 层的接线:任务级自动决策的判定与清理。
//! 决策卡本身由 dispatcher 的工具分支创建,这里只负责 run 级偏好。

use crate::decision::DecisionStore;
use crate::provider::ChatMessage;

/// run 结束时清理任务级决策偏好,避免进程内映射随长会话无限增长。
pub(super) struct RunModeGuard {
    store: DecisionStore,
    run_id: String,
}

impl RunModeGuard {
    pub(super) fn new(store: DecisionStore, run_id: String) -> Self {
        Self { store, run_id }
    }
}

impl Drop for RunModeGuard {
    fn drop(&mut self) {
        self.store.clear_run(&self.run_id);
    }
}

/// 用户在当前指令里明确要求「由你决定/别问我」:本任务直接进入自动决策,
/// 不下发等待卡片(权限审批仍然照常)。
pub(super) fn apply_explicit_hint(store: &DecisionStore, run_id: &str, messages: &[ChatMessage]) {
    let hint = messages
        .iter()
        .rev()
        .find(|m| m.role == "user")
        .is_some_and(|m| crate::decision::explicit_auto_hint(&m.content));
    if hint {
        store.mark_run_auto(run_id);
    }
}
