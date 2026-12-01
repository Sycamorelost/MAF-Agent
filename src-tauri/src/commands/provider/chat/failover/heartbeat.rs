//! 无工具长阶段的持续心跳(目前用于上下文压缩)。

use futures::Future;

use crate::provider::StreamChunk;

use super::super::run::RunSink;

struct AbortOnDrop<T>(tauri::async_runtime::JoinHandle<T>);

impl<T> Drop for AbortOnDrop<T> {
    fn drop(&mut self) {
        self.0.abort();
    }
}

pub(super) async fn during<T, F>(sink: &RunSink, phase: &str, future: F) -> T
where
    F: Future<Output = T>,
{
    let sink = sink.clone();
    let phase = phase.to_string();
    let task = tauri::async_runtime::spawn(async move {
        let started = std::time::Instant::now();
        loop {
            tokio::time::sleep(std::time::Duration::from_secs(1)).await;
            let _ = sink.send(StreamChunk::Heartbeat {
                phase: phase.clone(),
                elapsed_ms: started.elapsed().as_millis() as u64,
            });
        }
    });
    let _task = AbortOnDrop(task);
    future.await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::provider::chat::run::ChatRunRegistry;

    #[tokio::test]
    async fn slow_operation_emits_heartbeat_and_stops_after_completion() {
        let builder = tauri::Builder::default();
        #[cfg(any(windows, target_os = "linux"))]
        let builder = builder.any_thread();
        let app = builder
            .build(tauri::test::mock_context(tauri::test::noop_assets()))
            .expect("创建测试 App");
        let sink = ChatRunRegistry::default()
            .start(app.handle().clone(), "heartbeat-test".into(), None)
            .expect("创建测试 RunSink");
        let (release, wait) = futures::channel::oneshot::channel();
        let worker_sink = sink.clone();
        let work = tokio::spawn(async move {
            during(&worker_sink, "compressing", async {
                wait.await.expect("测试释放通道保持打开");
            })
            .await;
        });

        tokio::time::sleep(std::time::Duration::from_millis(1100)).await;
        assert!(sink.snapshot_for_test().iter().any(|chunk| matches!(
            chunk,
            StreamChunk::Heartbeat { phase, .. } if phase == "compressing"
        )));
        release.send(()).unwrap();
        tokio::time::timeout(std::time::Duration::from_secs(1), work)
            .await
            .expect("慢操作释放后应立即完成")
            .unwrap();
    }
}
