use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use super::execution_tests::{context, llm, response, spec};
use super::{AgentStatus, Role};

#[tokio::test]
async fn background_returns_immediately_and_finishes_after_tool_return() {
    let (llm, calls) = llm(|_| {
        Box::pin(async {
            tokio::time::sleep(Duration::from_millis(400)).await;
            response("{\"status\":\"completed\",\"summary\":\"后台完成\"}")
        })
    });
    let root = format!("background-{}", uuid::Uuid::new_v4());
    let (ctx, _app) = context(&root, llm, Instant::now() + Duration::from_secs(5));
    let mut spawn = spec(Role::Explorer, "后台检索", &[]);
    spawn.background = true;

    let started = Instant::now();
    let tasks = super::spawn(&ctx, vec![spawn]).await;
    assert!(started.elapsed() < Duration::from_millis(250));
    assert_eq!(tasks.len(), 1);
    assert_eq!(tasks[0].status, AgentStatus::Queued);
    assert_eq!(tasks[0].task_id, tasks[0].id);
    assert!(tasks[0].background && tasks[0].receipt.is_none());

    let final_task = tokio::time::timeout(Duration::from_secs(2), async {
        loop {
            let tasks = super::status(&root);
            if tasks.first().is_some_and(|task| task.status.is_terminal()) {
                break tasks.into_iter().next().unwrap();
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("后台任务必须在工具调用返回后继续到终态");
    assert_eq!(final_task.status, AgentStatus::Completed);
    assert_eq!(
        final_task.receipt.as_ref().map(|r| r.summary.as_str()),
        Some("后台完成")
    );
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    tokio::time::timeout(Duration::from_secs(1), async {
        loop {
            let events = ctx.sink.snapshot_for_test();
            if events.iter().any(|chunk| {
                matches!(
                    chunk,
                    crate::provider::StreamChunk::Subagent { event }
                        if event.task_id == final_task.id && event.status == "completed"
                )
            }) {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("终态事件应与状态回执一同回传");
}

#[tokio::test]
async fn worktree_isolation_is_rejected_for_non_worker_before_model_calls() {
    let (llm, calls) = llm(|_| Box::pin(async { response("{\"summary\":\"不应执行\"}") }));
    let root = format!("isolation-role-{}", uuid::Uuid::new_v4());
    let (ctx, _app) = context(&root, llm, Instant::now() + Duration::from_secs(5));
    let mut spawn = spec(Role::Explorer, "越权隔离", &["."]);
    spawn.isolation = Some(super::Isolation::Worktree);
    let tasks = super::spawn(&ctx, vec![spawn]).await;
    assert_eq!(tasks[0].status, AgentStatus::Failed);
    assert!(
        tasks[0]
            .receipt
            .as_ref()
            .unwrap()
            .summary
            .contains("仅 Worker 可用")
    );
    assert_eq!(calls.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn custom_prompt_model_and_tools_are_applied_without_recursive_tools() {
    let definition = super::custom::parse_for_test(
        "---\nname: reader\ndescription: 项目读取器\ntools: [fs_read, fs_grep]\nmodel: project-model\n---\n只读项目正文",
    )
    .unwrap();
    let (llm, _) = llm(|request| {
        Box::pin(async move {
            assert_eq!(request.model, "project-model");
            assert!(request.messages[0].content.contains("只读项目正文"));
            let names: Vec<_> = request
                .tools
                .unwrap()
                .into_iter()
                .map(|tool| tool.function.name)
                .collect();
            assert_eq!(names, ["fs_read", "fs_grep"]);
            response("{\"status\":\"completed\",\"summary\":\"自定义完成\"}")
        })
    });
    let root = format!("custom-run-{}", uuid::Uuid::new_v4());
    let (ctx, _app) = context(&root, llm, Instant::now() + Duration::from_secs(5));
    let mut spawn = spec(Role::Explorer, "自定义", &[]);
    spawn.definition = Some(definition);
    let tasks = super::spawn(&ctx, vec![spawn]).await;
    assert_eq!(tasks[0].status, AgentStatus::Completed);
}
