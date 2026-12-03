//! 模型抽象层(Provider trait)。
//!
//! 对应 plan/01-phase1-mvp.md §3.3:
//!   - Provider trait:chat_stream 流式
//!   - OpenAI 兼容 Provider(base_url + api_key + model)
//!   - API Key 本地加密存储
//!   - 内置 Provider 模板
//!
//! 设计要点:
//!   - 一份 Provider 协议,多模型可插拔
//!   - 流式输出通过 Channel 推到前端(tauri::ipc::Channel)

pub mod custom;
pub mod keychain;
pub mod model_cards;
pub mod model_config;
pub mod openai;
pub mod reasoning;
pub mod rebuild;
pub mod rotation;
pub mod templates;

#[cfg(test)]
mod tests;

use async_trait::async_trait;
use futures::Stream;
use serde::{Deserialize, Serialize};
use std::pin::Pin;
use std::sync::Arc;

/// 对话消息(与 OpenAI chat.completions 协议对齐)。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: String, // system / user / assistant / tool
    pub content: String,
    /// 图片附件(base64 data URL 列表;迭代 D1)。
    /// 非空时序列化为 OpenAI vision content 数组;空数组完全不参与序列化,向后兼容。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub images: Vec<String>,
    // ---- Phase 5e:工具调用字段(Option + skip_serializing_if,完全向后兼容) ----
    /// assistant 角色消息携带的 tool_calls(模型请求调用工具时产生)。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_calls: Option<Vec<ToolCall>>,
    /// tool 角色消息:对应哪个 assistant 的 tool_call(id)。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_call_id: Option<String>,
    /// assistant 消息的思考内容:DeepSeek 等厂商在思考模式下要求下一轮回传,
    /// 仅在对应 Provider 方言下由序列化层下发(见 openai/body.rs)。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning_content: Option<String>,
    /// 对应 DB messages.id(P0 跨轮压缩水位线用)。0 = 非历史消息(本轮新消息 / 工具回合)。
    /// 绝不序列化给 Provider —— 只做后端内部标记。
    #[serde(default, skip_serializing)]
    pub id: i64,
}

impl Default for ChatMessage {
    fn default() -> Self {
        Self {
            role: "user".into(),
            content: String::new(),
            images: Vec::new(),
            tool_calls: None,
            tool_call_id: None,
            reasoning_content: None,
            id: 0,
        }
    }
}

/// 工具调用单元(OpenAI 风格;Phase 5e 新增)。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolCall {
    pub id: String,
    pub r#type: String, // "function"
    pub function: ToolCallFunction,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolCallFunction {
    pub name: String,
    pub arguments: String, // JSON 字符串,需要 serde_json::from_str 解析
}

/// 工具定义(chat_request.tools 字段,告诉模型可用什么工具;Phase 5e 新增)。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolDef {
    pub r#type: String, // "function"
    pub function: ToolFunctionDef,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolFunctionDef {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parameters: Option<serde_json::Value>,
}

/// 统一思考强度档位(与前端四档 Light/Medium/High/Ultra 一一对应)。
/// 适配层按 Provider 方言翻译成原生参数(见 openai.rs::apply_reasoning_params),
/// 有档位差异的模型(如 DeepSeek/K3/GLM-5.3 仅 low/high/max)由适配层向上退化,
/// 前端通过能力接口拿到「实际发送值」做透明化展示。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EffortLevel {
    Light,
    Medium,
    High,
    Ultra,
}

/// 统一思考规格(improving.md §1.4):适配层负责翻译,不把厂商差异泄漏给上层。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReasoningSpec {
    /// 关闭。仅「可关」模型有意义:适配层决定发 disabled 还是干脆省略;
    /// 不可关模型(如 GLM-5.3)传 disabled 会 400,适配层对这类模型省略参数。
    Off,
    /// 档位式(OpenAI / DeepSeek / Kimi K3 / GLM 等 reasoning_effort 生态)。
    Effort { level: EffortLevel },
    /// 预算式(通义 thinking_budget 生态;统一档位经映射得到 token 上限,Ultra 不设上限)。
    Budget { tokens: u32 },
}

impl ReasoningSpec {
    /// 是否处于「思考生效」状态(Effort/Budget)。用于采样参数互斥判断。
    pub fn is_active(&self) -> bool {
        !matches!(self, ReasoningSpec::Off)
    }
}

/// 流式请求参数。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatRequest {
    pub model: String,
    pub messages: Vec<ChatMessage>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub temperature: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_tokens: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub top_p: Option<f32>,
    /// 思考规格;None = 不涉及(不支持思考的调用路径/模型)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning: Option<ReasoningSpec>,
    /// 是否流式;false 时退化为一次性返回(包成单元素流)
    #[serde(default = "default_true")]
    pub stream: bool,
    // ---- Phase 5e:工具调用 ----
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tools: Option<Vec<ToolDef>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_choice: Option<serde_json::Value>,
}

fn default_true() -> bool {
    true
}

impl Default for ChatRequest {
    fn default() -> Self {
        Self {
            model: String::new(),
            messages: Vec::new(),
            temperature: None,
            max_tokens: None,
            top_p: None,
            reasoning: None,
            stream: true,
            tools: None,
            tool_choice: None,
        }
    }
}

/// 子代理任务快照。随 `chat:run` 按 seq 广播与重放,前端据此实时重建任务树。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SubagentEvent {
    pub task_id: String,
    pub parent_id: Option<String>,
    pub role: String,
    pub title: String,
    pub status: String,
    pub depth: u8,
    pub current_action: Option<String>,
    pub elapsed_ms: u64,
    /// 结构化回执;任务未完成时为 None。字段由 subagent::receipt 校验。
    pub receipt: Option<serde_json::Value>,
}

/// 缓存统计口径(D9:语义在解析层定,聚合层只求和,不再由 SQL 推断)。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CacheMode {
    /// OpenAI 风格:`prompt_tokens` **包含** 缓存命中。
    OpenaiInclusive,
    /// Anthropic 风格:`input_tokens` **不含** `cache_read/creation_input_tokens`。
    AnthropicExclusive,
    /// 厂商未给出可判定的缓存字段(未知 ≠ 0 命中,不参与命中率分母)。
    #[default]
    Unknown,
    /// V46 迁移前落库的历史行(按旧口径回填,不重算)。
    Legacy,
}

impl CacheMode {
    /// 落库 / 展示用的字符串值(与 serde 的 snake_case 一致)。
    pub fn as_str(self) -> &'static str {
        match self {
            CacheMode::OpenaiInclusive => "openai_inclusive",
            CacheMode::AnthropicExclusive => "anthropic_exclusive",
            CacheMode::Unknown => "unknown",
            CacheMode::Legacy => "legacy",
        }
    }
}

/// 一次响应里与缓存相关的用量:解析层直接产出,落库原样保存。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CacheUsage {
    /// 缓存命中输入 token(None = 厂商未上报)
    pub cached_tokens: Option<u32>,
    /// 缓存写入 token(Anthropic 的 cache_creation_input_tokens;OpenAI 无此概念)
    pub cache_write_tokens: Option<u32>,
    /// 未命中输入 token(由解析层按语义算出,聚合不再推断)
    pub uncached_input_tokens: Option<u32>,
    pub cache_mode: CacheMode,
}

/// 流式输出的最小单元。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum StreamChunk {
    /// 增量文本
    Delta { content: String },
    /// 阶段心跳(P1-4):命令受理后、连接建立等耗时节点主动知会前端,
    /// 让占位文案从「准备中」推进到「连接模型中…」,消除首 chunk 前的空窗。
    /// 仅命令层产生(Provider 内部不发送);前端对未知类型天然忽略,向前兼容。
    Phase { phase: String },
    /// 思考增量(delta.reasoning_content;与正文分流,前端折叠块单独累积展示)。
    /// 老中转站/不支持厂商不产生该 chunk,前端对未知类型亦有忽略分支,天然向前兼容。
    Reasoning { content: String },
    /// Token 用量(stream_options.include_usage 的最后一个 data chunk)。
    /// 仅后端使用:命令层据此落 usage_record,**不转发给前端**。
    Usage {
        input_tokens: Option<u32>,
        output_tokens: Option<u32>,
        total_tokens: Option<u32>,
        /// 思考 token(usage.completion_tokens_details.reasoning_tokens;缺失为 None)
        reasoning_tokens: Option<u32>,
        /// 缓存命中输入 token(prompt_tokens_details.cached_tokens 等;缺失为 None = 未知)
        cached_tokens: Option<u32>,
        /// 缓存写入 token(Anthropic 的 cache_creation_input_tokens;缺失为 None)
        cache_write_tokens: Option<u32>,
        /// 未命中输入 token(解析层按 D9 语义直接产出)
        uncached_input_tokens: Option<u32>,
        /// 缓存口径标记
        cache_mode: CacheMode,
    },
    /// 完成(可选 finish_reason / usage)
    Done {
        finish_reason: Option<String>,
        prompt_tokens: Option<u32>,
        completion_tokens: Option<u32>,
        /// 厂商上报的合计 token(finish_reason 分支也保留,不再丢弃)
        total_tokens: Option<u32>,
        /// 思考 token(仅计数无明文思考的端点如 OpenAI 官方,靠它展示「思考消耗 N tokens」)
        reasoning_tokens: Option<u32>,
        /// 缓存命中输入 token(缺失为 None = 厂商未返回)
        cached_tokens: Option<u32>,
        /// 缓存写入 token(缺失为 None)
        cache_write_tokens: Option<u32>,
        /// 未命中输入 token(解析层按 D9 语义直接产出)
        uncached_input_tokens: Option<u32>,
        /// 缓存口径标记
        cache_mode: CacheMode,
    },
    /// 错误
    Error { message: String },
    // ---- Phase 5e:工具调用 chunk ----
    /// 流式模型返回的 tool_calls(增量累积后组装完整结构)。
    ToolCalls { calls: Vec<ToolCall> },
    /// 工具执行完毕后,dispatch 层注入的 tool 消息结果(转发前端 + 落库)。
    ToolCallResult {
        tool_call_id: String,
        tool_name: String,
        server_name: String,
        content: String,
        ok: bool,
        /// 实际执行参数(JSON 摘要,已截断;P6 工具流水用)
        #[serde(default)]
        arguments: Option<String>,
        /// 执行耗时毫秒(P6 工具流水用;审批等待不计入)
        #[serde(default)]
        elapsed_ms: Option<u64>,
        /// 审计日志行 id(P4:前端「查看完整输出」按 id 拉全文;未记录时为 None)
        #[serde(default)]
        log_id: Option<i64>,
    },
    /// 工具开始执行(P0-A):前端据此显示「运行中」活动条;arguments 为参数摘要(已截断)。
    ToolCallStarted {
        tool_call_id: String,
        tool_name: String,
        server_name: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        arguments: Option<String>,
    },
    /// 工具执行中的增量输出(目前仅 shell_exec 产生;已按 100ms/2KB 合并)。
    ToolProgress { tool_call_id: String, chunk: String },
    /// 长任务心跳:工具执行期间每秒一次,前端据此区分「仍在跑」与「已卡死」。
    Heartbeat { phase: String, elapsed_ms: u64 },
    /// 子代理状态快照(P1-0):不进入模型正文,只驱动前端任务树。
    Subagent { event: SubagentEvent },
}

/// 流式响应:Pin<Box<dyn Stream>>。Provider 内部可自由组合 reqwest SSE / 测试 mock。
pub type ChatStream = Pin<Box<dyn Stream<Item = StreamChunk> + Send>>;

/// Provider 错误分类,便于前端区分处理。
#[derive(Debug, thiserror::Error)]
pub enum ProviderError {
    #[error("网络错误: {0}")]
    Network(String),
    #[error("鉴权失败: {0}")]
    Auth(String),
    /// 限流(429)。`retry_after` 为响应头 Retry-After 解析出的秒数(未提供为 None)。
    #[error("限流: {message}")]
    RateLimited {
        message: String,
        retry_after: Option<u64>,
    },
    #[error("服务端错误: {0}")]
    Server(String),
    #[error("请求参数错误: {0}")]
    BadRequest(String),
    #[error("协议解析失败: {0}")]
    Parse(String),
    #[error("其他: {0}")]
    Other(String),
}

/// Provider 统一抽象。
#[async_trait]
pub trait Provider: Send + Sync {
    /// 流式对话。所有 Provider 必须实现。
    async fn chat_stream(&self, req: ChatRequest) -> Result<ChatStream, ProviderError>;
}

/// 子调用 LLM 通道(harness:上下文压缩 / 子智能体委派共用)。
/// 由 chat 链路按当前会话 provider/模型构造一次、跨轮复用;只活在内存,不落库。
#[derive(Clone)]
pub struct SubLlm {
    pub provider: Arc<dyn Provider>,
    pub model: String,
}

impl SubLlm {
    /// 非流式收集一次对话正文(内部走流式拼接;忽略思考流与用量统计)。
    /// 子调用不带工具,天然不可能递归触发工具链(防 delegate 无限嵌套)。
    pub async fn collect(
        &self,
        messages: Vec<ChatMessage>,
        max_tokens: u32,
    ) -> Result<String, String> {
        use futures::StreamExt;
        let req = ChatRequest {
            model: self.model.clone(),
            messages,
            max_tokens: Some(max_tokens),
            stream: true,
            ..Default::default()
        };
        let mut stream = self
            .provider
            .chat_stream(req)
            .await
            .map_err(|e| e.to_string())?;
        let mut out = String::new();
        while let Some(chunk) = stream.next().await {
            match chunk {
                StreamChunk::Delta { content } => out.push_str(&content),
                StreamChunk::Error { message } => return Err(message),
                StreamChunk::Done { .. } => break,
                _ => {}
            }
        }
        Ok(out)
    }
}
