//! 待决策请求的进程内通道(oneshot)与任务级自动决策标记。
//!
//! 借鉴审批层的「注册 — 一次性解决 — 取消唤醒」机制,但类型、存储与审计
//! 完全独立:这里只服务于需求决策,不做任何权限放行。

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};

use tokio::sync::oneshot;

use super::{DecisionMode, DecisionRequest, DecisionResolution};

struct Pending {
    request: DecisionRequest,
    tx: oneshot::Sender<DecisionResolution>,
}

/// Tauri State:所有会话共享,按 decision_id 索引。
#[derive(Default, Clone)]
pub struct DecisionStore {
    pending: Arc<Mutex<HashMap<String, Pending>>>,
    /// run_id → 任务级偏好(仅进程内,run 结束即清理)。
    run_modes: Arc<Mutex<HashMap<String, DecisionMode>>>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl DecisionStore {
    /// 登记待决策请求,返回等待通道。
    pub fn register(&self, request: DecisionRequest) -> oneshot::Receiver<DecisionResolution> {
        let (tx, rx) = oneshot::channel();
        lock(&self.pending).insert(request.decision_id.clone(), Pending { request, tx });
        rx
    }

    /// 一次性解决;重复提交/迟到事件返回 false(幂等)。
    pub fn resolve(&self, decision_id: &str, resolution: DecisionResolution) -> bool {
        let Some(pending) = lock(&self.pending).remove(decision_id) else {
            return false;
        };
        // receiver 已 drop(用户取消后运行已收尾)时静默忽略。
        pending.tx.send(resolution).is_ok()
    }

    /// 读取请求(提交前校验答案用)。
    pub fn request(&self, decision_id: &str) -> Option<DecisionRequest> {
        lock(&self.pending)
            .get(decision_id)
            .map(|p| p.request.clone())
    }

    /// 某会话(可选分支)仍在等待的请求(按登记顺序)。
    pub fn pending_for(&self, session_id: &str, branch_id: Option<&str>) -> Vec<DecisionRequest> {
        let map = lock(&self.pending);
        let mut out: Vec<DecisionRequest> = map
            .values()
            .filter(|p| p.request.session_id == session_id)
            .filter(|p| branch_id.is_none_or(|b| p.request.branch_id == b))
            .map(|p| p.request.clone())
            .collect();
        out.sort_by(|a, b| a.created.cmp(&b.created));
        out
    }

    /// 任务级自动决策:只影响该 run。
    pub fn mark_run_auto(&self, run_id: &str) {
        lock(&self.run_modes).insert(run_id.to_string(), DecisionMode::Auto);
    }

    pub fn run_mode(&self, run_id: &str) -> Option<DecisionMode> {
        lock(&self.run_modes).get(run_id).copied()
    }

    /// run 结束时清理任务级偏好,避免映射无限增长。
    pub fn clear_run(&self, run_id: &str) {
        lock(&self.run_modes).remove(run_id);
    }
}
