// ============ 类型 ============

/** 会话级工作台模式覆盖(D16):inherit = 跟随全局默认;chat / work = 强制。 */
export type WorkbenchMode = 'inherit' | 'chat' | 'work';

/** 会话级权限档覆盖(D11):inherit = 跟随全局审批策略;ask / workspace / full = 强制。 */
export type PermissionMode = 'inherit' | 'ask' | 'workspace' | 'full';

/** 运行模式(V50):chat 不接触本机;task 放开全量能力。空串 = 按工作区推断。 */
export type ChatMode = 'chat' | 'task';

export interface SessionRow {
  id: string;
  title: string;
  created: string;
  updated: string;
  model_id: string | null;
  memory_version: number;
  /** 会话级系统提示词(空 = 默认) */
  system_prompt: string | null;
  /** 上下文滑窗:注入 LLM 的最近消息条数上限(0 = 全部) */
  max_context_messages: number;
  /** 对话内联网开关 */
  web_search_enabled: boolean;
  /** 切换模型时的记忆注入策略(D3.1):full / summary / hybrid / none */
  memory_injection_strategy: MemoryStrategy;
  /** 绑定的 Agent 模板 id(B2;null = 空白会话) */
  agent_id: string | null;
  /** 当前激活分支(F4;'main' 或 8 位 hex) */
  active_branch: string;
  /** 会话级工作台模式覆盖(D16) */
  workbench_mode: WorkbenchMode;
  /** 会话级权限档覆盖(D11 / V25) */
  permission_mode: PermissionMode;
  /** 所属文件夹(V28 / P8):null = 未分类 */
  project_id: string | null;
  /** 是否已归档(V41):归档后从会话列表隐藏,数据与属性全部保留,可随时恢复 */
  archived: boolean;
  /** 运行模式(V50);空串 = 未显式选择,前端按是否绑定工作区推断 */
  mode: ChatMode | '';
  /** 计划模式(D-05 / V56):true = 写/执行类工具被拒绝,只读工具照常可用 */
  plan_mode: boolean;
  /** 置顶(V64 / P1-5):true = 置顶,侧栏排最顶,重启保持 */
  pinned: boolean;
  /** 标签(V64 / P1-5):逗号分隔字符串;空 = 无标签 */
  tags: string;
}

/** Agent 模板(迭代 B2,与后端 AgentTemplate 对齐)。 */
export interface AgentTemplate {
  agent_id: string;
  name: string;
  /** 图标 key,映射到 icons.tsx 的线性 SVG */
  icon: string;
  description: string;
  /** chat / doc / dev / create / ops / meta */
  category: string;
  recommended_model: string;
  /** 记忆注入策略:full / summary / none */
  memory_strategy: 'full' | 'summary' | 'none';
  system_prompt: string;
  input_hints: string[];
  /** 是否参与记忆自动提炼 */
  memory_write: boolean;
  /** 提炼写入 memory.md 的节(展示用) */
  memory_sections: string[];
  /** 变体的基座模板 id */
  base_agent: string | null;
  /** 内置模板不可删除/覆盖 */
  builtin: boolean;
  // —— v2 字段(R3,全部可选,旧数据兼容) ——
  /** 开场白:空会话首条展示(空 = 不展示) */
  opening_message?: string;
  /** 输入框追问建议(chips) */
  suggestions?: string[];
  /** 工具策略:null=继承全局;[]=禁用工具;[名单]=仅允许名单内工具 */
  tool_policy?: string[] | null;
  /** 思考档位偏好:'' = 跟随用户设置;off / low / medium / high */
  thinking_level?: string;
  /** 采样温度偏好(null = 跟随模型默认) */
  temperature?: number | null;
  /** 附件文档管线:inline / resident / off(空 = inline) */
  doc_pipeline?: string;
  /** 触发词(Skill 层,Phase A 仅存储) */
  triggers?: string[];
  /** 存储结构:coupled = 单文件;decoupled = 目录多文件(缺省 coupled) */
  storage?: 'coupled' | 'decoupled';
  /** 解耦存储下关联的外部 prompt 文件绝对路径(空 = 使用内部 prompt.md) */
  prompt_file?: string | null;
  /** 解耦存储下关联的外部 tools 文件绝对路径(空 = 使用内部 tools.json 或无) */
  tools_file?: string | null;
  /** 运行时标记:该自定义模板是否覆盖了同 id 的内置模板(用于 UI 显示「恢复内置」) */
  overrides_builtin?: boolean;
}

/** 当前工作区可见的 Skill（内置 / 全局 / 项目）。 */
export interface SkillInfo {
  name: string;
  description: string;
  triggers: string[];
  /** 当前生效层：builtin / global / project */
  source: string;
  /** 磁盘路径；内置 Skill 为 null */
  path: string | null;
  /** 被当前条目覆盖的同名来源 */
  overrides: string[];
}

/** M2:解析失败的 SKILL.md(设置页展示,引导用户修复)。 */
export interface SkillParseError {
  /** 出错 SKILL.md 的绝对路径 */
  path: string;
  /** 来源层:global / project */
  source: string;
  /** 失败原因(frontmatter 缺失 / name 非法 / YAML 错等) */
  reason: string;
}

/** M5:与当前 agent_id 同名的 skill id 冲突。 */
export interface SkillConflict {
  id: string;
  skill_source: string;
}

/** listSkills 返回的聚合结果:列表 + 解析失败 + id 冲突。 */
export interface SkillListResult {
  skills: SkillInfo[];
  parse_errors: SkillParseError[];
  conflicts: SkillConflict[];
}

/** 记忆注入策略(与后端 INJECTION_STRATEGIES 对齐)。 */
export type MemoryStrategy = 'full' | 'summary' | 'hybrid' | 'none';

export interface MessageRow {
  id: number;
  session_id: string;
  role: 'user' | 'assistant' | 'system';
  content: string;
  model_id: string | null;
  created: string;
  tokens: number;
  /** 附件元数据 JSON 数组字符串(无附件为 null) */
  attachments: string | null;
  /** 联网来源 JSON 数组字符串(assistant 消息,无联网为 null) */
  sources: string | null;
  /** 链上父消息 id(F4;分支可见历史回溯指针) */
  parent_id: number | null;
  /** 所属分支(F4;'main' 或 8 位 hex) */
  branch_id: string;
  /** 思考过程文本(V14;assistant 专用,无思考为空串) */
  reasoning: string;
  /** V36(P1):断流/报错时保存的部分内容(true = 已中断,可继续) */
  partial?: boolean;
}

/** 分支信息(F4,与后端 BranchInfo 对齐)。 */
export interface BranchInfo {
  branch_id: string;
  /** 用户自定义名(空 = 显示默认名) */
  name: string;
  created: string;
  /** 分叉点(main 为 null) */
  fork_parent_id: number | null;
  /** 分支自有消息数(不含共享前缀) */
  message_count: number;
  /** 首条自有消息摘要 */
  first_summary: string;
}

/** 附件元数据(messages.attachments JSON 数组的元素)。 */
export interface AttachmentMeta {
  name: string;
  path: string;
  kind: 'docx' | 'xlsx' | 'pdf' | 'pptx' | 'epub' | 'html' | 'text' | 'image' | 'other';
  size: number;
  /** 文本类附件的提取文本(已截断) */
  extracted_text: string | null;
  /** 文档指纹(路径 sha256 前 12 位),doc_search / doc_read 定位用(R3 C1) */
  doc_id?: string | null;
  /** 已驻留的块数(缺省 = 未驻留,回退全文注入) */
  chunk_count?: number | null;
  /** 200 字摘要(「文档卡」注入用) */
  summary?: string | null;
  /** 提取失败/无文本的原因(F7 失败显性化) */
  extract_note?: string | null;
  /** 内容资产 id；历史消息在 v44 迁移后补齐 */
  asset_id?: string | null;
  /** 消息引用 id；发送前草稿为空 */
  reference_id?: string | null;
}

export interface Frontmatter {
  conversation: string;
  id: string;
  created: string;
  models_used: string[];
  memory_version: number;
  updated: string;
  [extra: string]: unknown;
}

export interface MemoryDto {
  frontmatter: Frontmatter;
  body: string;
}

export interface VersionItem {
  id: number;
  created: string;
  note: string;
}

export interface ProviderTemplate {
  id: string;
  display_name: string;
  base_url: string;
  /** 已启用模型(按用户排序),供模型选择器使用 */
  models: string[];
  /** 全部模型(含已停用,按用户排序),仅设置页展示/启用开关使用 */
  all_models: string[];
  docs_url: string | null;
  /** 使用提示(如「勿用 GLM Coding Plan 的 Key」),无则为 null */
  notice: string | null;
  openai_compat: boolean;
}

export interface SubagentReceipt {
  status: 'completed' | 'partial' | 'failed';
  summary: string;
  files: string[];
  artifacts: string[];
  issues: string[];
  tests: string | null;
}

export interface SubagentEvent {
  task_id: string;
  parent_id: string | null;
  role: 'explorer' | 'worker' | 'reviewer' | 'planner' | 'researcher' | 'writer' | 'devops';
  title: string;
  status: 'queued' | 'running' | 'waiting' | 'completed' | 'partial' | 'failed' | 'cancelled';
  depth: number;
  current_action: string | null;
  elapsed_ms: number;
  receipt: SubagentReceipt | null;
}

export type StreamChunk =
  | { type: 'delta'; content: string }
  | { type: 'reasoning'; content: string }
  | { type: 'phase'; phase: string }
  | {
      type: 'tool_call_started';
      tool_call_id: string;
      tool_name: string;
      server_name: string;
      /** 实际执行参数 JSON 摘要(旧版本后端无此字段) */
      arguments?: string | null;
    }
  | { type: 'tool_progress'; tool_call_id: string; chunk: string }
  | { type: 'heartbeat'; phase: string; elapsed_ms: number }
  | { type: 'subagent'; event: SubagentEvent }
  | {
      type: 'tool_call_result';
      tool_call_id: string;
      tool_name: string;
      server_name: string;
      content: string;
      ok: boolean;
      /** 实际执行参数 JSON 摘要(截断 500;旧版本后端无此字段) */
      arguments?: string | null;
      /** 执行耗时(毫秒,不含审批等待;旧版本后端无此字段) */
      elapsed_ms?: number | null;
      /** 审计日志行 id(P4:按 id 拉取结果全文;旧版本后端/未记录时为 null) */
      log_id?: number | null;
    }
  | {
      type: 'done';
      finish_reason: string | null;
      prompt_tokens: number | null;
      completion_tokens: number | null;
      /** 思考 token(仅计数无明文思考的端点如 OpenAI 官方) */
      reasoning_tokens: number | null;
    }
  | { type: 'error'; message: string };
