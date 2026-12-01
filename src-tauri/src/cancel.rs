//! 可克隆、可等待的取消令牌:同时服务流式请求与工具执行。

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use tokio::sync::Notify;

/// 克隆共享同一个取消状态;可跨任务持有并在任意时刻标记取消。
#[derive(Clone, Default)]
pub struct CancelFlag {
    inner: Arc<Inner>,
}

#[derive(Default)]
struct Inner {
    flag: AtomicBool,
    notify: Notify,
}

impl CancelFlag {
    pub fn new() -> Self {
        Self::default()
    }

    /// 标记取消并唤醒所有等待者(重复调用无副作用)。
    pub fn cancel(&self) {
        self.inner.flag.store(true, Ordering::SeqCst);
        self.inner.notify.notify_waiters();
    }

    pub fn is_cancelled(&self) -> bool {
        self.inner.flag.load(Ordering::SeqCst)
    }

    /// 未取消则挂起到取消;无竞态丢失唤醒(先 enable 再复查)。
    pub async fn cancelled(&self) {
        if self.is_cancelled() {
            return;
        }
        let notified = self.inner.notify.notified();
        tokio::pin!(notified);
        notified.as_mut().enable();
        if self.is_cancelled() {
            return;
        }
        notified.await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[tokio::test]
    async fn cancel_marks_flag_and_returns_immediately() {
        let flag = CancelFlag::new();
        assert!(!flag.is_cancelled());
        flag.cancel();
        assert!(flag.is_cancelled());
        // 已取消时 cancelled() 必须立即就绪(不挂起)
        tokio::time::timeout(Duration::from_millis(100), flag.cancelled())
            .await
            .expect("取消后 cancelled() 不应挂起");
    }

    #[tokio::test]
    async fn waiter_is_woken_after_await_starts() {
        let flag = CancelFlag::new();
        let waiter = flag.clone();
        let task = tokio::spawn(async move {
            waiter.cancelled().await;
        });
        tokio::time::sleep(Duration::from_millis(50)).await;
        flag.cancel();
        tokio::time::timeout(Duration::from_secs(1), task)
            .await
            .expect("等待中的 cancelled() 必须被唤醒")
            .expect("任务不应 panic");
    }
}
