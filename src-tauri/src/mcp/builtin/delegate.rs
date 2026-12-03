//! delegate 兼容入口与子代理编排工具执行。

use serde_json::{Value, json};

use crate::provider::SubLlm;
use crate::subagent::{AgentSpawn, AgentStatus, Role, SubagentContext};

pub(super) async fn exec(
    args: &Value,
    sub_llm: Option<&SubLlm>,
    orchestration: Option<&SubagentContext>,
) -> (String, bool) {
    let query = args
        .get("agent")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let task = args
        .get("task")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    if task.is_empty() {
        return ("缺少 task 参数".into(), false);
    }
    let Some(llm) = sub_llm else {
        return ("委派通道不可用(当前 provider 未配置 API Key)".into(), false);
    };
    // 工作区定义优先于同名内置模板，确保项目级覆盖生效。
    if let Some(ctx) = orchestration {
        let custom = match crate::subagent::custom::find(ctx, query) {
            Ok(definition) => definition,
            Err(error) => return (error, false),
        };
        if let Some(definition) = custom {
            let role = definition.role();
            let mut scope = string_array(args.get("scope"));
            if role == Role::Worker && scope.is_empty() {
                scope.push(".".into());
            }
            let spec = AgentSpawn {
                role,
                title: definition.name.clone(),
                task: task.into(),
                scope,
                agent: Some(definition.name.clone()),
                background: args
                    .get("background")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
                isolation: definition.isolation,
                definition: Some(definition),
            };
            let mut tasks = crate::subagent::spawn_owned(ctx.clone(), vec![spec]).await;
            let Some(task) = tasks.pop() else {
                return ("自定义子代理未返回任务回执".into(), false);
            };
            let ok = matches!(task.status, AgentStatus::Completed | AgentStatus::Partial)
                || (task.background
                    && matches!(
                        task.status,
                        AgentStatus::Queued | AgentStatus::Running | AgentStatus::Waiting
                    ));
            let (body, serialized) = json_result(json!({"root_id": ctx.root_id, "task": task}));
            return (body, ok && serialized);
        }
    }
    // 模型常直接把内置角色名当 agent 传(explorer/worker/reviewer):
    // 按角色直接建任务,避免因工作区没有同名模板而整次委派失败。
    if let (Some(role), Some(ctx)) = (role_of(query), orchestration) {
        let mut scope = string_array(args.get("scope"));
        if role == Role::Worker && scope.is_empty() {
            scope.push(".".into());
        }
        let title = task
            .lines()
            .rev()
            .map(str::trim)
            .find(|line| !line.is_empty())
            .map(|line| line.chars().take(48).collect::<String>())
            .unwrap_or_else(|| role_title(role).into());
        let spec = AgentSpawn {
            role,
            title,
            task: task.into(),
            scope,
            agent: None,
            background: args
                .get("background")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            isolation: None,
            definition: None,
        };
        let mut tasks = crate::subagent::spawn_owned(ctx.clone(), vec![spec]).await;
        let Some(task) = tasks.pop() else {
            return ("子智能体未返回任务回执".into(), false);
        };
        let ok = matches!(task.status, AgentStatus::Completed | AgentStatus::Partial);
        return match serde_json::to_string(&task) {
            Ok(body) => (
                format!("【子代理「{}」的执行结果】\n{body}", role_title(role)),
                ok,
            ),
            Err(e) => (format!("子代理回执序列化失败:{e}"), false),
        };
    }
    let agent = crate::agents::find(query).or_else(|| {
        crate::agents::list_all()
            .into_iter()
            .find(|a| a.name == query)
    });
    let Some(agent) = agent else {
        return (
            format!(
                "未找到智能体 `{query}`。agent 可填内置角色 explorer / worker / reviewer,或智能体模板名称/ id。"
            ),
            false,
        );
    };
    let sys = crate::agents::render_prompt(&agent.system_prompt, &llm.model);

    if let Some(ctx) = orchestration {
        let role = role_for(&agent.agent_id);
        let mut scope = string_array(args.get("scope"));
        if role == Role::Worker && scope.is_empty() {
            // 旧 schema 没有 scope；仅兼容入口默认工作区，新调用应使用 spawn_agents 显式声明。
            scope.push(".".into());
        }
        let spec = AgentSpawn {
            role,
            title: agent.name.clone(),
            task: format!("专项模板要求：\n{sys}\n\n实际子任务：\n{task}"),
            scope,
            agent: None,
            background: false,
            isolation: None,
            definition: None,
        };
        let mut tasks = crate::subagent::spawn_owned(ctx.clone(), vec![spec]).await;
        let Some(task) = tasks.pop() else {
            return ("子智能体未返回任务回执".into(), false);
        };
        let ok = matches!(task.status, AgentStatus::Completed | AgentStatus::Partial);
        return match serde_json::to_string(&task) {
            Ok(body) => (
                format!("【子智能体「{}」的执行结果】\n{body}", agent.name),
                ok,
            ),
            Err(e) => (format!("子智能体回执序列化失败:{e}"), false),
        };
    }

    // 无完整调度上下文的低级调用保留旧行为；正常聊天链始终走上面的任务管理器。
    let messages = vec![
        crate::provider::ChatMessage {
            role: "system".into(),
            content: sys,
            ..Default::default()
        },
        crate::provider::ChatMessage {
            role: "user".into(),
            content: task.chars().take(20_000).collect(),
            ..Default::default()
        },
    ];
    match llm.collect(messages, 4096).await {
        Ok(text) if !text.trim().is_empty() => (
            format!(
                "【子智能体「{}」的执行结果】\n{}",
                agent.name,
                text.trim().chars().take(32_000).collect::<String>()
            ),
            true,
        ),
        Ok(_) => (format!("子智能体「{}」返回了空内容", agent.name), false),
        Err(e) => (format!("子智能体「{}」执行失败:{e}", agent.name), false),
    }
}

pub(super) async fn spawn(args: &Value, ctx: Option<&SubagentContext>) -> (String, bool) {
    let Some(ctx) = ctx else {
        return ("子代理调度上下文不可用".into(), false);
    };
    let specs: Vec<AgentSpawn> =
        match serde_json::from_value(args.get("tasks").cloned().unwrap_or(Value::Null)) {
            Ok(specs) => specs,
            Err(e) => return (format!("tasks 参数无效:{e}"), false),
        };
    let specs = match crate::subagent::custom::resolve(ctx, specs) {
        Ok(specs) => specs,
        Err(error) => return (error, false),
    };
    if specs.is_empty() {
        return ("tasks 至少需要一个独立子任务".into(), false);
    }
    if specs
        .iter()
        .any(|s| s.title.trim().is_empty() || s.task.trim().is_empty())
    {
        return ("每个子任务都必须提供非空 title 与 task".into(), false);
    }
    let root_id = ctx.root_id.clone();
    let tasks = crate::subagent::spawn_owned(ctx.clone(), specs).await;
    json_result(json!({"root_id": root_id, "tasks": tasks}))
}

pub(super) fn status(args: &Value, ctx: Option<&SubagentContext>) -> (String, bool) {
    let Some(ctx) = ctx else {
        return ("子代理调度上下文不可用".into(), false);
    };
    let task_id = args.get("task_id").and_then(Value::as_str).map(str::trim);
    let mut tasks = crate::subagent::status(&ctx.root_id);
    if let Some(id) = task_id.filter(|id| !id.is_empty()) {
        tasks.retain(|task| task.id == id);
        if tasks.is_empty() {
            return (format!("当前任务树中不存在子任务 `{id}`"), false);
        }
    }
    json_result(json!({"root_id": ctx.root_id, "tasks": tasks}))
}

pub(super) async fn worktree(args: &Value, ctx: Option<&SubagentContext>) -> (String, bool) {
    let Some(ctx) = ctx else {
        return ("子代理调度上下文不可用".into(), false);
    };
    let task_id = args
        .get("task_id")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    let action = args
        .get("action")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim();
    if task_id.is_empty() || action.is_empty() {
        return ("agent_worktree 需要非空 task_id 与 action".into(), false);
    }
    match crate::subagent::worktree_action(ctx.root_id.clone(), task_id.into(), action.into()).await
    {
        Ok(value) => json_result(value),
        Err(error) => (error, false),
    }
}

fn json_result(value: Value) -> (String, bool) {
    match serde_json::to_string(&value) {
        Ok(text) => (text, true),
        Err(e) => (format!("序列化子代理结果失败:{e}"), false),
    }
}

fn string_array(value: Option<&Value>) -> Vec<String> {
    value
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect()
}

fn role_for(agent_id: &str) -> Role {
    match agent_id {
        "coder" | "bug-hunter" => Role::Worker,
        "code-reviewer" | "compliance-check" => Role::Reviewer,
        _ => Role::Explorer,
    }
}

/// `agent` 参数里直接写内置角色名(大小写不敏感,兼容中文别名)。
fn role_of(query: &str) -> Option<Role> {
    match query.trim().to_ascii_lowercase().as_str() {
        "explorer" | "探索" | "探索者" => Some(Role::Explorer),
        "worker" | "执行" | "执行者" => Some(Role::Worker),
        "reviewer" | "审查" | "审查者" => Some(Role::Reviewer),
        _ => None,
    }
}

fn role_title(role: Role) -> &'static str {
    match role {
        Role::Explorer => "探索",
        Role::Worker => "执行",
        Role::Reviewer => "审查",
    }
}

#[cfg(test)]
mod tests {
    use async_trait::async_trait;
    use futures::stream;

    use crate::provider::{ChatRequest, ChatStream, Provider, ProviderError, StreamChunk};

    use super::*;

    struct LegacyProvider;

    #[async_trait]
    impl Provider for LegacyProvider {
        async fn chat_stream(&self, req: ChatRequest) -> Result<ChatStream, ProviderError> {
            assert_eq!(req.messages.len(), 2);
            assert_eq!(req.messages[1].content, "旧调用任务");
            assert!(req.tools.is_none(), "旧 delegate 的一次性通道不得注入工具");
            Ok(Box::pin(stream::iter([
                StreamChunk::Delta {
                    content: "兼容结果".into(),
                },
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
                },
            ])))
        }
    }

    #[tokio::test]
    async fn legacy_delegate_without_context_keeps_one_shot_behavior() {
        let llm = SubLlm {
            provider: std::sync::Arc::new(LegacyProvider),
            model: "legacy-model".into(),
        };
        let args = json!({"agent":"coder","task":"旧调用任务"});
        let (text, ok) = exec(&args, Some(&llm), None).await;
        assert!(ok);
        assert!(text.contains("【子智能体「"));
        assert!(text.ends_with("兼容结果"));
    }

    #[test]
    fn legacy_agent_ids_map_to_constrained_roles() {
        assert_eq!(role_for("coder"), Role::Worker);
        assert_eq!(role_for("bug-hunter"), Role::Worker);
        assert_eq!(role_for("code-reviewer"), Role::Reviewer);
        assert_eq!(role_for("deep-researcher"), Role::Explorer);
    }

    #[test]
    fn builtin_role_names_are_accepted_as_agent() {
        assert_eq!(role_of("explorer"), Some(Role::Explorer));
        assert_eq!(role_of("Worker"), Some(Role::Worker));
        assert_eq!(role_of(" reviewer "), Some(Role::Reviewer));
        assert_eq!(role_of("探索"), Some(Role::Explorer));
        assert_eq!(role_of("code-reviewer"), None);
    }
}
