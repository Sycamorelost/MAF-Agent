//! 会话内需求决策:类型、校验、策略与工具执行。
//!
//! 与权限审批(`mcp::approval`)完全独立:决策卡只收集用户对方案/受众/格式等
//! 交付方向的选择,任何选项或补充文本都不构成工具授权,也不改变审批档位。
//!
//! 分层:
//! - 本文件:请求/答案类型、长度与 id 校验;
//! - `text.rs`:用户摘要与自然语言「由你决定」识别;
//! - `policy.rs`:单次任务 / 会话 / 全局默认三级优先级的持久化;
//! - `store.rs`:待决策 oneshot 通道(进程内);
//! - `tool.rs`:`request_user_decision` 的暂停、自动决策与续跑;
//! - `tests.rs`:校验/策略/通道的冻结用例。

pub(crate) mod policy;
mod store;
#[cfg(test)]
mod tests;
mod text;
mod tool;

pub use policy::DecisionMode;
pub use store::DecisionStore;
pub use text::{explicit_auto_hint, summary_text};
pub use tool::{DecisionEvent, auto_resolution_for, event_name, handle_tool_call, user_resolution};

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// 单张决策卡最多合并的关联问题数。
pub const MAX_QUESTIONS: usize = 3;
/// 单个问题的候选方案上限。
pub const MAX_OPTIONS: usize = 8;
/// 主题/问题/选项/补充文本的字符上限(按 Unicode 字符计)。
const MAX_TOPIC_CHARS: usize = 200;
const MAX_PROMPT_CHARS: usize = 2000;
const MAX_CONTEXT_CHARS: usize = 4000;
const MAX_OPTION_TITLE_CHARS: usize = 200;
const MAX_OPTION_DESC_CHARS: usize = 1000;
const MAX_CUSTOM_CHARS: usize = 4000;
/// 稳定 id 允许的字符集与长度。
const MAX_ID_CHARS: usize = 64;

/// 一个候选方案。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DecisionOption {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub description: Option<String>,
}

/// 一个需要用户决定的问题。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DecisionQuestion {
    pub id: String,
    pub prompt: String,
    #[serde(default)]
    pub context: Option<String>,
    #[serde(default = "default_true")]
    pub required: bool,
    /// single | multiple | open
    #[serde(default = "default_single")]
    pub selection_mode: String,
    #[serde(default = "default_true")]
    pub allow_custom: bool,
    #[serde(default)]
    pub options: Vec<DecisionOption>,
    /// 推荐项 id(仅作说明,绝不自动提交)。
    #[serde(default)]
    pub recommended: Vec<String>,
    #[serde(default)]
    pub recommended_reason: Option<String>,
}

/// 待展示/待恢复的一整张决策请求。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DecisionRequest {
    pub decision_id: String,
    pub session_id: String,
    /// 决策所属分支:卡片与摘要随分支隔离,跨分支只继承会话级策略。
    #[serde(default = "default_branch")]
    pub branch_id: String,
    pub run_id: String,
    pub tool_call_id: String,
    pub topic: String,
    /// planning | execution | review | delivery
    pub stage: String,
    /// model | workflow | tool
    pub source: String,
    pub questions: Vec<DecisionQuestion>,
    pub created: String,
}

/// 单题答案:选项 id 列表 + 自定义补充。
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct DecisionAnswer {
    pub question_id: String,
    #[serde(default)]
    pub selected: Vec<String>,
    #[serde(default)]
    pub custom: String,
}

/// 一次决策的结果(用户选择 / 自动决策 / 取消)。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DecisionResolution {
    /// user | auto_decide | cancelled
    pub resolution: String,
    #[serde(default)]
    pub answers: Vec<DecisionAnswer>,
    #[serde(default)]
    pub note: String,
    pub summary: String,
    pub resolved: String,
}

/// 持久化/恢复视图(前端决策摘要与「待处理」列表共用)。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DecisionRecord {
    pub decision_id: String,
    pub session_id: String,
    #[serde(default = "default_branch")]
    pub branch_id: String,
    pub run_id: String,
    pub tool_call_id: String,
    pub topic: String,
    pub stage: String,
    pub source: String,
    pub questions: Vec<DecisionQuestion>,
    pub answers: Vec<DecisionAnswer>,
    pub note: String,
    /// pending | resolved | cancelled
    pub status: String,
    /// user | auto_decide | cancelled | ""
    pub resolution: String,
    pub summary: String,
    pub created: String,
    pub resolved: Option<String>,
}

fn default_true() -> bool {
    true
}

fn default_single() -> String {
    "single".into()
}

/// 旧记录/旧调用没有分支信息时归入主分支。
fn default_branch() -> String {
    "main".into()
}

/// 稳定 id:1—64 个 ASCII 字母/数字/下划线/连字符。
pub fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.chars().count() <= MAX_ID_CHARS
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// 规范化工具参数为可展示/可持久化的请求。
pub fn normalize_request(
    args: &Value,
    session_id: &str,
    run_id: &str,
    tool_call_id: &str,
) -> Result<DecisionRequest, String> {
    let topic = args
        .get("topic")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("");
    if topic.is_empty() || topic.chars().count() > MAX_TOPIC_CHARS {
        return Err(format!(
            "topic 必填且不超过 {MAX_TOPIC_CHARS} 个字符;一次决策只描述一个主题"
        ));
    }
    let stage = match args.get("stage").and_then(Value::as_str) {
        Some(v) if matches!(v, "planning" | "execution" | "review" | "delivery") => v.to_string(),
        Some(other) => {
            return Err(format!(
                "stage 只能是 planning/execution/review/delivery,收到 `{other}`"
            ));
        }
        None => "planning".into(),
    };
    let source = match args.get("source").and_then(Value::as_str) {
        Some(v) if matches!(v, "model" | "workflow" | "tool") => v.to_string(),
        Some(other) => return Err(format!("source 只能是 model/workflow/tool,收到 `{other}`")),
        None => "model".into(),
    };
    let raw = args
        .get("questions")
        .ok_or_else(|| "缺少 questions:一次请求需包含 1—3 个关联问题".to_string())?;
    let questions: Vec<DecisionQuestion> =
        serde_json::from_value(raw.clone()).map_err(|e| format!("questions 结构不合法: {e}"))?;
    let questions = validate_questions(questions)?;
    Ok(DecisionRequest {
        decision_id: uuid::Uuid::new_v4().to_string(),
        session_id: session_id.to_string(),
        branch_id: default_branch(),
        run_id: run_id.to_string(),
        tool_call_id: tool_call_id.to_string(),
        topic: topic.to_string(),
        stage,
        source,
        questions,
        created: chrono::Local::now().to_rfc3339(),
    })
}

fn validate_questions(
    mut questions: Vec<DecisionQuestion>,
) -> Result<Vec<DecisionQuestion>, String> {
    if questions.is_empty() || questions.len() > MAX_QUESTIONS {
        return Err(format!(
            "questions 需要 1—{MAX_QUESTIONS} 个关联问题,不能逐题连弹多张卡"
        ));
    }
    let mut seen = std::collections::HashSet::new();
    for q in questions.iter_mut() {
        if !valid_id(&q.id) {
            return Err(format!(
                "问题 id `{}` 不合法(需 1—64 位字母/数字/-/_)",
                q.id
            ));
        }
        if !seen.insert(q.id.clone()) {
            return Err(format!("问题 id `{}` 重复", q.id));
        }
        q.prompt = q.prompt.trim().to_string();
        if q.prompt.is_empty() || q.prompt.chars().count() > MAX_PROMPT_CHARS {
            return Err(format!(
                "问题 `{}` 的 prompt 不能为空且不超过 {MAX_PROMPT_CHARS} 个字符",
                q.id
            ));
        }
        if let Some(ctx) = q.context.as_mut() {
            *ctx = ctx.trim().to_string();
            if ctx.chars().count() > MAX_CONTEXT_CHARS {
                return Err(format!("问题 `{}` 的 context 过长", q.id));
            }
            if ctx.is_empty() {
                q.context = None;
            }
        }
        if !matches!(q.selection_mode.as_str(), "single" | "multiple" | "open") {
            return Err(format!(
                "问题 `{}` 的 selection_mode 只能是 single/multiple/open",
                q.id
            ));
        }
        if q.options.len() > MAX_OPTIONS {
            return Err(format!("问题 `{}` 最多 {MAX_OPTIONS} 个候选方案", q.id));
        }
        if q.selection_mode != "open" && q.options.is_empty() {
            return Err(format!(
                "问题 `{}` 为选择模式,至少需要 1 个候选方案(纯开放请用 open)",
                q.id
            ));
        }
        let mut option_ids = std::collections::HashSet::new();
        for opt in q.options.iter_mut() {
            if !valid_id(&opt.id) {
                return Err(format!("问题 `{}` 的选项 id `{}` 不合法", q.id, opt.id));
            }
            if !option_ids.insert(opt.id.clone()) {
                return Err(format!("问题 `{}` 的选项 id `{}` 重复", q.id, opt.id));
            }
            opt.title = opt.title.trim().to_string();
            if opt.title.is_empty() || opt.title.chars().count() > MAX_OPTION_TITLE_CHARS {
                return Err(format!(
                    "问题 `{}` 的选项标题不能为空且不超过 {MAX_OPTION_TITLE_CHARS} 字",
                    q.id
                ));
            }
            if let Some(desc) = opt.description.as_mut() {
                *desc = desc.trim().to_string();
                if desc.chars().count() > MAX_OPTION_DESC_CHARS {
                    return Err(format!("问题 `{}` 的选项说明过长", q.id));
                }
            }
        }
        if let Some(reason) = q.recommended_reason.as_mut() {
            *reason = reason.trim().to_string();
            if reason.chars().count() > MAX_OPTION_DESC_CHARS {
                return Err(format!("问题 `{}` 的推荐理由过长", q.id));
            }
        }
        q.recommended.retain(|id| option_ids.contains(id));
        q.recommended.dedup();
    }
    Ok(questions)
}

/// 校验并规范化用户答案:未知题/未知选项、单选多选约束、必答与文本上限。
pub fn validate_answers(
    request: &DecisionRequest,
    answers: &[DecisionAnswer],
    note: &str,
) -> Result<(Vec<DecisionAnswer>, String), String> {
    let note = note.trim();
    if note.chars().count() > MAX_CUSTOM_CHARS {
        return Err(format!("整卡补充不能超过 {MAX_CUSTOM_CHARS} 个字符"));
    }
    let mut given: std::collections::HashMap<&str, &DecisionAnswer> = Default::default();
    for a in answers {
        if !request.questions.iter().any(|q| q.id == a.question_id) {
            return Err(format!("答案包含未知问题 `{}`", a.question_id));
        }
        if given.insert(a.question_id.as_str(), a).is_some() {
            return Err(format!("问题 `{}` 的答案重复", a.question_id));
        }
    }
    let mut out = Vec::with_capacity(request.questions.len());
    for q in &request.questions {
        let empty = DecisionAnswer::default();
        let raw = given.get(q.id.as_str()).copied().unwrap_or(&empty);
        let custom = raw.custom.trim().to_string();
        if custom.chars().count() > MAX_CUSTOM_CHARS {
            return Err(format!(
                "问题 `{}` 的补充文本不能超过 {MAX_CUSTOM_CHARS} 个字符",
                q.id
            ));
        }
        if !q.allow_custom && !custom.is_empty() {
            return Err(format!("问题 `{}` 不接受自定义补充", q.id));
        }
        let mut selected: Vec<String> = Vec::new();
        if q.selection_mode == "open" && !raw.selected.is_empty() {
            return Err(format!("问题 `{}` 是开放回答,不能选择候选项", q.id));
        }
        for id in &raw.selected {
            if !q.options.iter().any(|o| &o.id == id) {
                return Err(format!("问题 `{}` 包含未知选项 `{id}`", q.id));
            }
            if !selected.contains(id) {
                selected.push(id.clone());
            }
        }
        match q.selection_mode.as_str() {
            "single" if selected.len() > 1 => {
                return Err(format!("问题 `{}` 是单选,只能选择一个方案", q.id));
            }
            _ => {}
        }
        if q.required && selected.is_empty() && custom.is_empty() {
            return Err(format!("问题 `{}` 需要选择一个方案或填写补充要求", q.id));
        }
        out.push(DecisionAnswer {
            question_id: q.id.clone(),
            selected,
            custom,
        });
    }
    Ok((out, note.to_string()))
}

#[cfg(test)]
pub(crate) fn sample_request(questions: Vec<DecisionQuestion>) -> DecisionRequest {
    DecisionRequest {
        decision_id: "d-1".into(),
        session_id: "s-1".into(),
        branch_id: "main".into(),
        run_id: "r-1".into(),
        tool_call_id: "t-1".into(),
        topic: "测试主题".into(),
        stage: "planning".into(),
        source: "model".into(),
        questions,
        created: "2026-01-01T00:00:00+08:00".into(),
    }
}
