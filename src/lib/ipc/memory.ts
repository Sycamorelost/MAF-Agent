import { invoke } from '@tauri-apps/api/core';
import { emit, listen, type UnlistenFn } from '@tauri-apps/api/event';

import type { MemoryDto, VersionItem } from './types';

// ============ memory ============

export const readMemory = (sessionId: string) =>
  invoke<MemoryDto>('read_memory', { sessionId });

export const writeMemory = (sessionId: string, content: string, note?: string) =>
  invoke<void>('write_memory', { sessionId, content, note: note ?? null });

/** 追加文本到 memory.md 指定节(缺省「资料」,节名限 6 个标准节;note=pin_message)。 */
export const appendMemory = (sessionId: string, text: string, section?: string) =>
  invoke<void>('append_memory', { sessionId, text, section: section ?? null });

/** 手动触发一次版本快照,返回该版本的数字 id(可直接用于 rollbackMemory/readMemoryVersion)。 */
export const snapshotMemory = (sessionId: string, note?: string) =>
  invoke<number>('snapshot_memory', { sessionId, note: note ?? null });

export const listMemoryVersions = (sessionId: string) =>
  invoke<VersionItem[]>('list_memory_versions', { sessionId });

export const rollbackMemory = (sessionId: string, versionId: number) =>
  invoke<void>('rollback_memory', { sessionId, versionId });

/** 读取指定历史版本的完整快照内容(D3.3 版本 diff 用)。 */
export const readMemoryVersion = (sessionId: string, versionId: number) =>
  invoke<string>('read_memory_version', { sessionId, versionId });

/** 记忆注入预算状态(D3.5)。 */
export interface BudgetStatus {
  tokens: number;
  limit: number;
  over: boolean;
}

export const memoryBudgetStatus = (sessionId: string) =>
  invoke<BudgetStatus>('memory_budget_status', { sessionId });

export const watchMemory = (sessionId: string) =>
  invoke<void>('watch_memory', { sessionId });

export const unwatchMemory = (sessionId: string) =>
  invoke<void>('unwatch_memory', { sessionId });

export const needsSummarize = (sessionId: string) =>
  invoke<boolean>('needs_summarize', {
    sessionId,
    everyNRounds: null,
    tokenThreshold: null,
  });

export interface SummarizeMemoryInput {
  session_id: string;
  provider_id: string;
  model: string;
  custom_base_url?: string | null;
  custom_display_name?: string | null;
}

/** 调 LLM 提炼记忆:返回更新后的完整 memory.md(含 frontmatter);后端已落盘并写入条目。 */
export const summarizeMemory = (input: SummarizeMemoryInput) =>
  invoke<string>('summarize_memory', { input });

// ============ 统一记忆中心(v49)============

export type MemoryScope = 'global' | 'project' | 'session';
export type MemoryKind =
  | 'summary' | 'fact' | 'preference' | 'decision' | 'term'
  | 'todo' | 'doc' | 'material' | 'custom';
export type MemoryStatus = 'active' | 'candidate' | 'archived' | 'rejected';

export interface MemoryEntry {
  id: number;
  scope: MemoryScope;
  owner_id: string;
  kind: MemoryKind;
  title: string;
  content: string;
  source: string;
  status: MemoryStatus;
  pinned: boolean;
  confidence: number;
  dedupe_key: string;
  source_session: string | null;
  source_msg_id: number | null;
  created: string;
  updated: string;
}

export interface MemoryEntryInput {
  scope: MemoryScope;
  owner_id?: string;
  kind?: MemoryKind;
  title?: string;
  content: string;
  source?: string;
  status?: MemoryStatus | null;
  pinned?: boolean;
  confidence?: number;
  source_session?: string | null;
  source_msg_id?: number | null;
}

export interface MemoryEntryPatch {
  id: number;
  title?: string | null;
  content?: string | null;
  kind?: MemoryKind | null;
  pinned?: boolean | null;
  status?: MemoryStatus | null;
}

export interface MemoryRelation {
  id: number;
  scope: MemoryScope;
  owner_id: string;
  from_title: string;
  to_title: string;
  relation_type: string;
  source: string;
  created: string;
}

export interface MemoryEntryVersion {
  id: number;
  entry_id: number;
  title: string;
  content: string;
  note: string;
  created: string;
}

export interface MemoryAuditRow {
  id: number;
  action: string;
  scope: string;
  owner_id: string;
  entry_id: number | null;
  detail: string;
  created: string;
}

export interface MemorySimilarPair {
  a_id: number;
  a_title: string;
  b_id: number;
  b_title: string;
  score: number;
}

export interface MemoryStats {
  total: number;
  candidates: number;
}

export interface MemoryBundle {
  version: number;
  scope: string;
  owner_id: string;
  entries: MemoryEntry[];
  relations: MemoryRelation[];
}

export interface MemorySettings {
  auto_memory: boolean;
  direct_session: boolean;
  project_candidate: boolean;
  global_candidate: boolean;
  budget_global: number;
  budget_project: number;
  budget_session: number;
  mcp_write: 'candidate' | 'direct' | 'readonly';
  legacy_imported: boolean;
  candidate_ttl_days: number;
}

export const memoryEntriesList = (p: {
  scope?: MemoryScope | null;
  ownerId?: string | null;
  status?: MemoryStatus | 'pending' | 'none' | null;
  query?: string | null;
}) =>
  invoke<MemoryEntry[]>('memory_entries_list', {
    scope: p.scope ?? null,
    ownerId: p.ownerId ?? null,
    status: p.status ?? null,
    query: p.query ?? null,
  });

export const memoryEntryCreate = (input: MemoryEntryInput) =>
  invoke<MemoryEntry>('memory_entry_create', { input });

export const memoryEntryUpsert = (input: MemoryEntryInput) =>
  invoke<MemoryEntry>('memory_entry_upsert', { input });

export const memoryEntryUpdate = (patch: MemoryEntryPatch) =>
  invoke<MemoryEntry>('memory_entry_update', { patch });

export const memoryEntryDelete = (id: number) =>
  invoke<void>('memory_entry_delete', { id });

export const memoryEntrySetStatus = (id: number, status: MemoryStatus) =>
  invoke<MemoryEntry>('memory_entry_set_status', { id, status });

export const memoryEntryPromote = (id: number, scope: MemoryScope, ownerId = '') =>
  invoke<MemoryEntry>('memory_entry_promote', { id, scope, ownerId });

export const memoryEntryVersions = (entryId: number) =>
  invoke<MemoryEntryVersion[]>('memory_entry_versions', { entryId });

/** 相似条目提示:同作用域 + 同 kind + 高重合,只提示不自动合并。 */
export const memorySimilar = (scope: MemoryScope, ownerId = '', limit = 20) =>
  invoke<MemorySimilarPair[]>('memory_similar', { scope, ownerId, limit });

export const memoryEntryRollback = (versionId: number) =>
  invoke<MemoryEntry>('memory_entry_rollback', { versionId });

export const memoryRelationsList = (scope?: MemoryScope | null, ownerId?: string | null) =>
  invoke<MemoryRelation[]>('memory_relations_list', {
    scope: scope ?? null,
    ownerId: ownerId ?? null,
  });

export const memoryRelationUpsert = (p: {
  scope: MemoryScope;
  ownerId: string;
  fromTitle: string;
  toTitle: string;
  relationType?: string;
}) =>
  invoke<void>('memory_relation_upsert', {
    scope: p.scope,
    ownerId: p.ownerId,
    fromTitle: p.fromTitle,
    toTitle: p.toTitle,
    relationType: p.relationType ?? 'related_to',
  });

export const memoryRelationDelete = (id: number) =>
  invoke<void>('memory_relation_delete', { id });

export const memoryStats = (sessionId: string) =>
  invoke<MemoryStats>('memory_stats', { sessionId });

export const memoryScopeText = (scope: MemoryScope, ownerId: string) =>
  invoke<string>('memory_scope_text', { scope, ownerId });

export const memoryRenderScope = (scope: MemoryScope, ownerId: string) =>
  invoke<string>('memory_render_scope', { scope, ownerId });

export const memoryClearScope = (scope: MemoryScope, ownerId: string) =>
  invoke<number>('memory_clear_scope', { scope, ownerId });

export const memoryAuditList = (limit = 100) =>
  invoke<MemoryAuditRow[]>('memory_audit_list', { limit });

export const memoryExport = (scope: MemoryScope, ownerId: string) =>
  invoke<MemoryBundle>('memory_export', { scope, ownerId });

export const memoryImport = (
  scope: MemoryScope,
  ownerId: string,
  bundle: MemoryBundle,
  merge = true,
) => invoke<number>('memory_import', { scope, ownerId, bundle, merge });

export const memorySettingsGet = () => invoke<MemorySettings>('memory_settings_get');

export const memorySettingsSave = (settings: MemorySettings) =>
  invoke<void>('memory_settings_save', { settings });

/** 条目变更事件(创建/编辑/删除/候选/外部编辑回读后广播)。 */
export function onMemoryEntriesChanged(
  cb: (p: { scope?: string; owner_id?: string }) => void,
): Promise<UnlistenFn> {
  return listen<{ scope?: string; owner_id?: string }>('memory_entries_changed', (e) =>
    cb(e.payload ?? {}),
  );
}

// ============ 应用设置(D3.7 / D9)============

export interface AppSettings {
  /** 提炼专用 provider_id(null = 用当前会话模型) */
  summarize_provider_id: string | null;
  /** 提炼专用模型(null = 用当前会话模型) */
  summarize_model: string | null;
  /** 图片生成服务商 provider_id(null = 未启用) */
  image_provider_id: string | null;
  /** 图片生成模型(null = gpt-image-1) */
  image_model: string | null;
  /** 关闭主窗口时隐藏到托盘(最小化仍是普通最小化) */
  minimize_to_tray: boolean;
  /** 导航菜单中隐藏的功能项(对话/设置始终显示) */
  hidden_nav_items: string[];
  /** 导航菜单的显示顺序(存功能项 key;未列出的项按内置顺序补在末尾) */
  nav_order: string[];
  /** 首次启动引导是否已完成(R3 首次安装向导) */
  first_run_completed: boolean;
  /** 用户自定义应用图标路径(空 = 使用内置图标,仅影响窗口/托盘/快捷方式) */
  custom_app_icon: string | null;
  /** 用户自定义首页提示语(空 = 使用默认「Question For Truth」) */
  home_prompt: string | null;
  /** 默认工作区根目录(空 = <数据目录>/workspace;环境变量 MYAGENT_WORKSPACE 仍优先) */
  workspace_root: string | null;
  /** 默认工作台模式(D16):chat = 普通会话首页;work = 专业 Agent 工作台首页 */
  default_workbench: 'chat' | 'work';
  /** 拖入文件夹时单文件夹最多加入的附件数(1..=50;默认 10) */
  attachment_folder_limit: number;
  /** 附件扩展名黑名单追加项(内置默认清单始终生效) */
  attachment_blocked_ext: string[];
  /** 单会话附件数量配额(去重文件数;1..=2000;默认 200) */
  attachment_session_max_files: number;
  /** 单会话附件容量配额(MB;1..=10240;默认 1024) */
  attachment_session_max_mb: number;
  /** 单次生成的总时长上限(分钟):1..=1440,默认 10 */
  chat_timeout_minutes: number;
  /** 单次主对话 run 的累计 token 上限；0 = 不限 */
  run_token_budget: number;
  /** 单次主对话 run 的累计费用上限(纳元)；0 = 不限 */
  run_cost_budget_nano: number;
  /** 需求决策默认模式:smart(智能询问) | auto(自动决策) */
  decision_mode?: 'smart' | 'auto';
  /** 敏感信息落盘扫描(N6):off | warn(默认) | block;仅 Task 模式生效 */
  secret_scan?: 'off' | 'warn' | 'block';
}

export const getSettings = () => invoke<AppSettings>('get_settings');

/** 保存设置并广播 settings_changed。 */
export const saveSettings = async (settings: AppSettings) => {
  await invoke<void>('save_settings', { settings });
  await emit('settings_changed', settings);
};

// ============ 数据目录(可自定义)============

export interface DataDirInfo {
  /** 当前数据根目录(绝对路径) */
  path: string;
  /** 引导配置文件路径(exe 旁 config.json,不可写时回退 %APPDATA%) */
  config_path: string;
  /** 是否已由用户显式选定过 */
  configured: boolean;
  /** 是否采用了历史数据目录(老版本升级) */
  legacy_adopted: boolean;
  /** 当前目录是否已有数据库文件 */
  has_data: boolean;
  /** 上次迁移失败的原因 */
  migration_error: string | null;
  /** 是否为开发构建(开发期不弹首次启动引导) */
  is_dev: boolean;
}

export interface SetDataDirResult {
  /** 是否需要重启应用才能生效 */
  restart_required: boolean;
  /** 待迁移的旧目录(无则 null) */
  old_dir: string | null;
}

export const getDataDir = () => invoke<DataDirInfo>('get_data_dir');

/** 弹出原生文件夹选择器;用户取消返回 null。 */
export const pickDataDir = () => invoke<string | null>('pick_data_dir');

/** 切换数据目录;migrate=true 时把旧目录数据搬到新目录(下次启动执行)。 */
export const setDataDir = (path: string, migrate: boolean) =>
  invoke<SetDataDirResult>('set_data_dir', { path, migrate });

/** 在资源管理器中打开当前数据目录。 */
export const openDataDir = () => invoke<void>('open_data_dir');

/** 重启应用(目录切换与迁移需要新进程生效)。 */
export const restartApp = () => invoke<void>('restart_app');




