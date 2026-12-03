use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use async_trait::async_trait;
use futures::future::BoxFuture;
use futures::stream;
use serde_json::json;
use tokio::sync::watch;

use crate::commands::provider::chat::run::ChatRunRegistry;
use crate::mcp::{ApprovalStore, McpRuntime};
use crate::provider::{
    ChatRequest, ChatStream, Provider, ProviderError, StreamChunk, SubLlm, ToolCall,
    ToolCallFunction,
};

use super::{AgentSpawn, AgentStatus, Role, SubagentContext};

type Handler =
    dyn Fn(ChatRequest) -> BoxFuture<'static, Result<ChatStream, ProviderError>> + Send + Sync;

#[derive(Clone)]
struct TestProvider {
    handler: Arc<Handler>,
    calls: Arc<AtomicUsize>,
}

#[async_trait]
impl Provider for TestProvider {
    async fn chat_stream(&self, req: ChatRequest) -> Result<ChatStream, ProviderError> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        (self.handler)(req).await
    }
}

pub(super) fn llm<F>(handler: F) -> (SubLlm, Arc<AtomicUsize>)
where
    F: Fn(ChatRequest) -> BoxFuture<'static, Result<ChatStream, ProviderError>>
        + Send
        + Sync
        + 'static,
{
    let calls = Arc::new(AtomicUsize::new(0));
    let provider = TestProvider {
        handler: Arc::new(handler),
        calls: calls.clone(),
    };
    (
        SubLlm {
            provider: Arc::new(provider),
            model: "mock-subagent".into(),
        },
        calls,
    )
}

fn done() -> StreamChunk {
    StreamChunk::Done {
        finish_reason: Some("stop".into()),
        prompt_tokens: None,
        completion_tokens: None,
        total_tokens: None,
        reasoning_tokens: None,
        cached_tokens: None,
        cache_write_tokens: None,
        uncached_input_tokens: None,
        cache_mode: crate::provider::CacheMode::Unknown,
    }
}

pub(super) fn response(text: &str) -> Result<ChatStream, ProviderError> {
    Ok(Box::pin(stream::iter([
        StreamChunk::Delta {
            content: text.into(),
        },
        done(),
    ])))
}

pub(super) fn context(root: &str, llm: SubLlm, deadline: Instant) -> (SubagentContext, tauri::App) {
    let builder = tauri::Builder::default();
    #[cfg(any(windows, target_os = "linux"))]
    let builder = builder.any_thread();
    let app = builder
        .build(tauri::test::mock_context(tauri::test::noop_assets()))
        .expect("创建测试 App");
    let sink = ChatRunRegistry::default()
        .start(app.handle().clone(), root.into(), None)
        .expect("创建测试 RunSink");
    let ctx = SubagentContext {
        app: app.handle().clone(),
        run_id: root.into(),
        root_id: root.into(),
        session_id: None,
        data_dir: std::env::temp_dir(),
        runtime: McpRuntime::default(),
        approval: ApprovalStore::default(),
        sink,
        llm: Arc::new(llm),
        depth: 0,
        deadline,
    };
    (ctx, app)
}

pub(super) fn spec(role: Role, title: &str, scope: &[&str]) -> AgentSpawn {
    AgentSpawn {
        role,
        title: title.into(),
        task: format!("独立执行 {title}，最终只返回结构化回执"),
        scope: scope.iter().map(|s| (*s).into()).collect(),
        agent: None,
        background: false,
        isolation: None,
        definition: None,
    }
}

async fn wait_for_calls(calls: &AtomicUsize, expected: usize) {
    tokio::time::timeout(Duration::from_secs(2), async {
        while calls.load(Ordering::SeqCst) < expected {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("子代理应在超时前实际进入模型调用");
}

#[tokio::test]
async fn three_explorers_run_concurrently_and_emit_tree_events() {
    let (release, wait_release) = watch::channel(false);
    let (llm, calls) = llm(move |_| {
        let mut released = wait_release.clone();
        Box::pin(async move {
            while !*released.borrow() {
                released.changed().await.expect("测试释放通道保持打开");
            }
            response("{\"status\":\"completed\",\"summary\":\"定位完成\"}")
        })
    });
    let root = format!("parallel-{}", uuid::Uuid::new_v4());
    let (ctx, _app) = context(&root, llm, Instant::now() + Duration::from_secs(5));
    let sink = ctx.sink.clone();
    let run = tokio::spawn(async move {
        super::spawn(
            &ctx,
            vec![
                spec(Role::Explorer, "模块 A", &[]),
                spec(Role::Explorer, "模块 B", &[]),
                spec(Role::Explorer, "模块 C", &[]),
            ],
        )
        .await
    });
    wait_for_calls(&calls, 3).await;
    release.send(true).unwrap();
    let tasks = tokio::time::timeout(Duration::from_secs(1), run)
        .await
        .expect("三个 Explorer 应同时完成")
        .unwrap();
    assert_eq!(calls.load(Ordering::SeqCst), 3);
    assert!(tasks.iter().all(|t| t.status == AgentStatus::Completed));
    assert!(
        tasks
            .iter()
            .all(|t| t.depth == 1 && t.parent_id.as_deref() == Some(&root))
    );
    assert!(
        tasks
            .iter()
            .all(|t| t.receipt.as_ref().is_some_and(|r| r.summary == "定位完成"))
    );

    let events: Vec<_> = sink
        .snapshot_for_test()
        .into_iter()
        .filter_map(|chunk| match chunk {
            StreamChunk::Subagent { event } => Some(event),
            _ => None,
        })
        .collect();
    assert!(events.len() >= 12);
    assert!(
        events
            .iter()
            .all(|e| e.parent_id.as_deref() == Some(&root) && e.depth == 1)
    );
    for task in tasks {
        assert!(
            events.iter().any(|e| {
                e.task_id == task.id && e.status == "completed" && e.receipt.is_some()
            })
        );
    }
}

#[tokio::test]
async fn overlapping_or_missing_worker_scope_rejects_before_execution() {
    let (llm, calls) = llm(|_| Box::pin(async { response("{\"summary\":\"不应执行\"}") }));
    let root = format!("scope-{}", uuid::Uuid::new_v4());
    let (ctx, _app) = context(&root, llm, Instant::now() + Duration::from_secs(5));
    let tasks = super::spawn(
        &ctx,
        vec![
            spec(Role::Worker, "写 A", &["src/lib.rs"]),
            spec(Role::Worker, "写 B", &["src"]),
        ],
    )
    .await;
    assert_eq!(calls.load(Ordering::SeqCst), 0);
    assert!(tasks.iter().all(|t| t.status == AgentStatus::Failed));
    assert!(tasks[0].receipt.as_ref().unwrap().summary.contains("冲突"));

    let tasks = super::spawn(&ctx, vec![spec(Role::Worker, "无边界写入", &[])]).await;
    assert!(
        tasks[0]
            .receipt
            .as_ref()
            .unwrap()
            .summary
            .contains("非空写 scope")
    );
}

#[tokio::test]
async fn parent_cancel_and_deadline_stop_running_children() {
    let (llm, calls) = llm(|_| {
        Box::pin(async { std::future::pending::<Result<ChatStream, ProviderError>>().await })
    });
    let root = format!("cancel-{}", uuid::Uuid::new_v4());
    let (ctx, _app) = context(&root, llm.clone(), Instant::now() + Duration::from_secs(30));
    let cancel = ctx.sink.cancel_flag();
    let run = tokio::spawn(async move {
        super::spawn(
            &ctx,
            vec![
                spec(Role::Explorer, "慢查询 A", &[]),
                spec(Role::Explorer, "慢查询 B", &[]),
            ],
        )
        .await
    });
    wait_for_calls(&calls, 2).await;
    let started = Instant::now();
    cancel.cancel();
    let tasks = tokio::time::timeout(Duration::from_secs(1), run)
        .await
        .expect("父取消应在一秒内停止整批子代理")
        .unwrap();
    assert!(started.elapsed() < Duration::from_secs(1));
    assert!(tasks.iter().all(|t| t.status == AgentStatus::Cancelled));
    assert!(tasks.iter().all(|t| t.receipt.is_some()));

    let root = format!("deadline-{}", uuid::Uuid::new_v4());
    let (ctx, _app) = context(&root, llm, Instant::now() + Duration::from_millis(30));
    let tasks = super::spawn(&ctx, vec![spec(Role::Explorer, "超时任务", &[])]).await;
    assert_eq!(tasks[0].status, AgentStatus::Partial);
    assert!(
        tasks[0]
            .receipt
            .as_ref()
            .unwrap()
            .summary
            .contains("deadline")
    );
}

#[tokio::test]
#[ignore = "TOKEN_BUDGET 已取消(=0 不限);若未来恢复预算请移除 ignore"]
async fn token_budget_failure_cancels_root_and_rejects_later_work() {
    let (llm, calls) = llm(|_| {
        Box::pin(async {
            Ok(Box::pin(stream::iter([
                StreamChunk::Usage {
                    input_tokens: None,
                    output_tokens: None,
                    total_tokens: Some(u32::MAX),
                    reasoning_tokens: None,
                    cached_tokens: None,
                    cache_write_tokens: None,
                    uncached_input_tokens: None,
                    cache_mode: crate::provider::CacheMode::Unknown,
                },
                done(),
            ])) as ChatStream)
        })
    });
    let root = format!("budget-{}", uuid::Uuid::new_v4());
    let (ctx, _app) = context(&root, llm, Instant::now() + Duration::from_secs(5));
    let tasks = super::spawn(&ctx, vec![spec(Role::Explorer, "超额任务", &[])]).await;
    assert_eq!(tasks[0].status, AgentStatus::Failed);
    assert!(
        tasks[0]
            .receipt
            .as_ref()
            .unwrap()
            .issues
            .iter()
            .any(|i| i.contains("token 预算"))
    );
    assert!(super::manager::root_cancel(&root).is_cancelled());

    let rejected = super::spawn(&ctx, vec![spec(Role::Explorer, "预算后任务", &[])]).await;
    assert_eq!(rejected[0].status, AgentStatus::Failed);
    assert_eq!(
        calls.load(Ordering::SeqCst),
        1,
        "预算耗尽后不得再次调用模型"
    );
}

#[tokio::test]
async fn readonly_failure_retries_once_but_worker_does_not() {
    let attempt = Arc::new(AtomicUsize::new(0));
    let handler_attempt = attempt.clone();
    let (explorer_llm, explorer_calls) = llm(move |_| {
        let current = handler_attempt.fetch_add(1, Ordering::SeqCst);
        Box::pin(async move {
            if current == 0 {
                Err(ProviderError::Other("瞬时失败".into()))
            } else {
                response("{\"status\":\"completed\",\"summary\":\"重试成功\"}")
            }
        })
    });
    let root = format!("retry-read-{}", uuid::Uuid::new_v4());
    let (ctx, _app) = context(&root, explorer_llm, Instant::now() + Duration::from_secs(5));
    let tasks = super::spawn(&ctx, vec![spec(Role::Explorer, "只读重试", &[])]).await;
    assert_eq!(tasks[0].status, AgentStatus::Completed);
    assert_eq!(explorer_calls.load(Ordering::SeqCst), 2);

    let (worker_llm, worker_calls) =
        llm(|_| Box::pin(async { Err(ProviderError::Other("写入模型失败".into())) }));
    let root = format!("retry-write-{}", uuid::Uuid::new_v4());
    let (ctx, _app) = context(&root, worker_llm, Instant::now() + Duration::from_secs(5));
    let tasks = super::spawn(&ctx, vec![spec(Role::Worker, "写失败升级", &["."])]).await;
    assert_eq!(tasks[0].status, AgentStatus::Failed);
    assert_eq!(worker_calls.load(Ordering::SeqCst), 1);
    assert!(
        tasks[0]
            .receipt
            .as_ref()
            .unwrap()
            .summary
            .contains("写入模型失败")
    );
}

#[tokio::test]
async fn unauthorized_tool_is_blocked_with_structured_receipt() {
    let (llm, calls) = llm(|_| {
        Box::pin(async {
            let call = ToolCall {
                id: "forbidden".into(),
                r#type: "function".into(),
                function: ToolCallFunction {
                    name: "fs_write".into(),
                    arguments: json!({"path":"x.txt","content":"x"}).to_string(),
                },
            };
            Ok(Box::pin(stream::iter([
                StreamChunk::ToolCalls { calls: vec![call] },
                done(),
            ])) as ChatStream)
        })
    });
    let root = format!("forbidden-{}", uuid::Uuid::new_v4());
    let (ctx, _app) = context(&root, llm, Instant::now() + Duration::from_secs(5));
    let tasks = super::spawn(&ctx, vec![spec(Role::Explorer, "越权写入", &[])]).await;
    assert_eq!(tasks[0].status, AgentStatus::Failed);
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    let receipt = tasks[0].receipt.as_ref().unwrap();
    assert!(
        receipt
            .issues
            .iter()
            .any(|i| i.contains("无权调用") && i.contains("fs_write"))
    );
}

#[tokio::test]
async fn reviewer_returns_findings_and_actual_test_summary() {
    let (llm, _) = llm(|_| {
        Box::pin(async {
            response(
                "{\"status\":\"partial\",\"summary\":\"不通过：存在边界回归\",\"issues\":[\"src/a.rs:10 未处理空输入\"],\"tests\":\"cargo test：1 failed\"}",
            )
        })
    });
    let root = format!("review-{}", uuid::Uuid::new_v4());
    let (ctx, _app) = context(&root, llm, Instant::now() + Duration::from_secs(5));
    let tasks = super::spawn(&ctx, vec![spec(Role::Reviewer, "独立审查", &[])]).await;
    assert_eq!(tasks[0].status, AgentStatus::Partial);
    let receipt = tasks[0].receipt.as_ref().unwrap();
    assert!(receipt.summary.contains("不通过"));
    assert!(receipt.issues[0].contains("src/a.rs:10"));
    assert_eq!(receipt.tests.as_deref(), Some("cargo test：1 failed"));
}
