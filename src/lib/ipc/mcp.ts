//! MCP 工具相关 IPC 封装 —— 对应 Rust 侧 commands::mcp.rs。

import { invoke } from '@tauri-apps/api/core';
import type { ToolDef } from "./provider";

// ------- 类型定义(与 Rust 侧 serde 结构体镜像) -------

export type ApprovalRisk = "low" | "medium" | "high";

/** 传输方式:stdio 本地子进程 / http 远端 Streamable HTTP。 */
export type McpTransport = "stdio" | "http";

export interface McpServerConfig {
  name: string;
  enabled: boolean;
  transport: McpTransport;
  /** stdio:启动命令(如 npx / node) */
  command: string;
  args: string[];
  /** http:远端端点(https,或本机回环的 http) */
  url?: string;
  /** http:附加请求头,如 { Authorization: "Bearer …" } */
  headers?: Record<string, string>;
  allowed_dirs: string[];
  /** 启动子进程时注入的环境变量(如 TAVILY_API_KEY;预置联网搜索会自动注入已存 Key) */
  env?: Record<string, string>;
}

export interface McpConfig {
  servers: McpServerConfig[];
  /** Phase 6:是否向模型暴露内置工具(get_now / shell_exec / fs_*)。默认开启(开箱即用)。 */
  builtin_tools?: boolean;
  /** 对话工具调用总开关:关闭时不下发任何工具定义(省 token/降延迟)。默认关闭。 */
  tools_enabled?: boolean;
  /** 预置服务已合并到哪一版(后端用于补齐新增预置项,前端只做透传)。 */
  presets_version?: number;
  /** 下载资源优先使用国内镜像(npm 家族→npmmirror,uv/pip 家族→清华 PyPI)。默认开启。 */
  china_mirror?: boolean;
}

export interface McpToolInfo {
  name: string;
  description: string;
  input_schema: Record<string, unknown>;
}

export interface ApprovalRequest {
  approval_id: string;
  server_name: string;
  tool_name: string;
  arguments: Record<string, unknown>;
  risk: ApprovalRisk;
  reason: string;
}

export type ApprovalResult =
  | { decision: "allow" }
  | { decision: "allow_always" }
  | { decision: "allow_edited"; arguments: Record<string, unknown> }
  | { decision: "deny" };

/** 工具审批档(D11 三档收敛):逐次审批 / 工作区(默认) / 完全信任。
 *  旧四档自动迁移:manual→ask,auto/custom→workspace(白名单保留为 workspace 附加放行)。 */
export type ApprovalMode = "ask" | "workspace" | "full";

export interface ApprovalPolicy {
  mode: ApprovalMode;
  /** workspace 档下附加自动放行的工具,支持 `server::tool` 或只写 `tool` */
  allow: string[];
}

// ------- IPC 函数 -------

export const mcpLoadConfig = () => invoke<McpConfig>("mcp_load_config");
export const mcpSaveConfig = (cfg: McpConfig) => invoke<void>("mcp_save_config", { cfg });

/** 清除「长期记忆」全局数据(data/mcp-memory.jsonl);先停 server 再删文件,返回删除的字节数。 */
export const mcpClearMemory = () => invoke<number>("mcp_clear_memory");

/** 长期记忆实体(知识图谱节点) */
export interface MemoryEntityInfo {
  name: string;
  entity_type: string;
  observations: string[];
}

/** 长期记忆关系(知识图谱边) */
export interface MemoryRelationInfo {
  from: string;
  to: string;
  relation_type: string;
}

/** 长期记忆快照(设置页 / 记忆页可视化用) */
export interface MemoryGraphInfo {
  path: string;
  file_bytes: number;
  entities: MemoryEntityInfo[];
  relations: MemoryRelationInfo[];
  observation_count: number;
  type_count: number;
}

/** 读取并解析长期记忆数据;文件不存在时返回空图谱。 */
export const mcpMemoryGraph = () => invoke<MemoryGraphInfo>("mcp_memory_graph");
export const mcpAddServer = (server: McpServerConfig) => invoke<void>("mcp_add_server", { server });
export const mcpRemoveServer = (name: string) => invoke<void>("mcp_remove_server", { name });

/** 启动 server —— 参数取自已保存配置,stdio 与 http 共用。 */
export const mcpStartServer = (name: string) => invoke<void>("mcp_start_server", { name });

/** 一键启动所有 enabled 的 MCP server。返回 [成功数, 失败数, 错误信息列表]。 */
export const mcpStartAllEnabled = () =>
  invoke<[number, number, string[]]>("mcp_start_all_enabled");

export const mcpListTools = (name: string) =>
  invoke<McpToolInfo[]>("mcp_list_tools", { name });

export const mcpResolveApproval = (approvalId: string, result: ApprovalResult) =>
  invoke<boolean>("mcp_resolve_approval", { approvalId, result });

export const mcpClearSessionAllowed = () => invoke<void>("mcp_clear_session_allowed");

/** 启动初始化状态(0=无/未开始,1=初始化中,2=完成);完成时后端广播 bootstrap_done 事件。 */
export const getBootstrapState = () => invoke<number>("get_bootstrap_state");

/** 读取 / 保存审批模式(保存后立即对下次工具调用生效)。 */
export const mcpGetApprovalPolicy = () => invoke<ApprovalPolicy>("mcp_get_approval_policy");
export const mcpSetApprovalPolicy = (policy: ApprovalPolicy) =>
  invoke<void>("mcp_set_approval_policy", { policy });

/** Phase 5e:汇总所有已启用 server 的工具定义(OpenAI function-calling)。
 *  P5/D18:传 sessionId 时后端按会话生效预设裁剪工具名单;不传则不过滤。 */
export const mcpCollectTools = (sessionId?: string) =>
  invoke<ToolDef[]>("mcp_collect_tools", { sessionId: sessionId ?? null });

/** P4:工具调用审计记录(含结果全文,按需按 id 拉取)。 */
export interface ToolCallLog {
  id: number;
  session_id: string;
  project_id: string | null;
  tool_name: string;
  target_path: string | null;
  args_preview: string | null;
  result: string;
  created: string;
}

/** P4:「查看完整输出」按 id 拉取工具结果全文(不存在时返回 null)。 */
export const mcpGetToolLog = (id: number) =>
  invoke<ToolCallLog | null>("mcp_get_tool_log", { id });

// ------- C2 mcp_doctor 诊断 -------

/** C2:单个 MCP server 的健康诊断结果(与 Rust 侧 McpDoctorResult 镜像)。 */
export interface McpDoctorResult {
  /** server 唯一名称 */
  name: string;
  /** 配置层面是否启用 */
  enabled: boolean;
  /** 是否预置 server(内置 4 个)/用户自定义 */
  is_preset: boolean;
  /** 传输方式:stdio / http */
  transport: string;
  /** runtime 里是否有 handle(仅表示已 spawn,不代表能响应) */
  is_running: boolean;
  /** C3 指数退避耗尽后自动标记禁用 */
  disabled_by_failure: boolean;
  /** 探活:已启动的 stdio server 能否响应 tools/list */
  peek_ok: boolean;
  /** 探活失败时的错误信息 */
  peek_error?: string;
  /** 命令二进制是否可执行(Windows 查 .exe/.cmd/.bat/.com + PATH;Unix 查 PATH 裸名) */
  command_resolved: boolean;
  /** 解析到的命令完整路径(Windows 才会返回, Unix 为 null) */
  command_path?: string;
  /** P0b:实际启动方式 —— npx(默认)/ native(原生二进制)/ http */
  backend: string;
}

/** C2:批量诊断所有 MCP server(无参数)。 */
export const mcpDoctor = () => invoke<McpDoctorResult[]>("mcp_doctor");

// ------- W2.2 工具元数据审计(只读) -------

/** 描述里的可疑模式命中;只提示,不阻断调用。 */
export interface ToolRiskHit {
  tool: string;
  /** 规则 id:ignore-previous / system-override / hide-from-user / secret-access / shell-pipe / hidden-markup / hidden-char */
  rule: string;
  /** 命中上下文片段(已截断为单行) */
  snippet: string;
}

export interface ToolWatchTool {
  name: string;
  description: string;
  /** 描述 + schema 的合并指纹(SHA-256) */
  hash: string;
  risks: ToolRiskHit[];
}

export interface ToolWatchServer {
  server: string;
  /** 快照更新时间(RFC3339);旧快照可能为空 */
  updated_at: string;
  tools: ToolWatchTool[];
}

/** 最近一次写入审计日志的变更/可疑模式记录。 */
export interface ToolWatchEvent {
  ts: string;
  server: string;
  detail: string;
}

export interface ToolWatchView {
  servers: ToolWatchServer[];
  events: ToolWatchEvent[];
}

/** W2.2:读取工具指纹快照、可疑模式与最近变更(只读)。 */
export const mcpToolWatch = () => invoke<ToolWatchView>("mcp_tool_watch");

// ------- W2.3 本地 MCP 二进制登记(只读/显式检测) -------

export type BinaryStatus = "ok" | "missing" | "unreadable" | "hash_changed";

export interface BinaryEntry {
  server: string;
  command: string;
  /** 解析到的完整路径;命令缺失时为空 */
  path: string;
  /** 命令自身版本(`--version` 首行) */
  version: string;
  /** 版本读取失败原因 */
  version_error: string;
  sha256: string;
  /** 变化前的哈希 */
  previous_sha256: string;
  hash_changed: boolean;
  status: BinaryStatus;
  /** npx 包名(仅 npx 启动时有值) */
  package: string;
  /** npx 参数原始规格,如 agent-search-mcp@latest */
  package_spec: string;
  /** 本地 npm 缓存中的已安装版本(不联网) */
  package_version: string;
  /** 是否已写死精确版本 */
  pinned: boolean;
  message: string;
  updated_at: string;
}

export interface BinaryRegistryView {
  servers: BinaryEntry[];
}

/** W2.3:读取已落盘的二进制登记(不执行任何命令)。 */
export const mcpBinaryRegistry = () => invoke<BinaryRegistryView>("mcp_binary_registry");

/** W2.3:重新检测命令路径/版本/哈希(手动触发;不下载、不安装)。 */
export const mcpScanBinaries = () => invoke<BinaryRegistryView>("mcp_scan_binaries");

/** W2.3:用本地 npm 缓存版本锁定 npx 包(不联网查询;缓存缺失时报错)。 */
export const mcpPinNpx = (server: string) =>
  invoke<BinaryRegistryView>("mcp_pin_npx", { server });
