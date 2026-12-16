import { invoke } from '@tauri-apps/api/core';

import type {
  SessionRow,
  AgentTemplate,
  MemoryStrategy,
  WorkbenchMode,
  PermissionMode,
  ChatMode,
  SkillListResult,
} from './types';

// ============ session ============

export const createSession = (title: string, modelId: string, agentId?: string | null) =>
  invoke<{ id: string; memory_path: string }>('create_session', {
    title,
    modelId,
    agentId: agentId ?? null,
  });

export const listSessions = () => invoke<SessionRow[]>('list_sessions');

/** 已归档会话列表(侧栏「已归档」分组)。 */
export const listArchivedSessions = () => invoke<SessionRow[]>('list_archived_sessions');

/** 批量归档 / 恢复,返回处理条数。 */
export const setSessionsArchived = (ids: string[], archived: boolean) =>
  invoke<number>('set_sessions_archived', { ids, archived });

/** 批量移入项目(projectId=null 移出项目)。 */
export const setSessionsProject = (ids: string[], projectId: string | null) =>
  invoke<void>('set_sessions_project', { ids, projectId });

/** 批量删除会话,返回删除条数。 */
export const deleteSessions = (ids: string[]) => invoke<number>('delete_sessions', { ids });

// ============ harness 任务清单 ============

/** 任务清单条目(与后端 db::todos::TodoItem 对齐)。 */
export interface TodoItem {
  id: string;
  content: string;
  /** pending | in_progress | completed | cancelled,后端为 String */
  status: string;
  /** high | medium | low,后端为 String */
  priority: string;
  /** 关联的目标级任务 id(V25;可空,空 = 未关联) */
  task_id?: string | null;
  /** 正在推进此 todo 的子代理 id(V65;可空,空 = 主代理自处理) */
  subagent_id?: string | null;
}

/** 初始拉取会话任务清单;后续变更由 `session-todos-{id}` 事件推送。 */
export const sessionGetTodos = (sessionId: string) => invoke<TodoItem[]>('session_get_todos', { sessionId });

/** 追加待办的入参;内容为空会被后端跳过,重复内容按幂等处理。 */
export interface AppendTodoIn {
  content: string;
  priority?: string;
  task_id?: string | null;
}

/**
 * 从界面追加待办(C4 验证失败回灌、R1 场景模板)。
 * 后端合并现有清单后整表替换,并推送 `session-todos-{id}` 事件。
 */
export const todoAppend = (sessionId: string, items: AppendTodoIn[]) =>
  invoke<TodoItem[]>('todo_append', { sessionId, items });

/** todo 变更事件名(后端 dispatcher 在 todo_write 成功后推送)。 */
export const todosEvent = (sessionId: string) => `session-todos-${sessionId}`;

/** 会话通知事件名(如上下文自动压缩提示)。 */
export const chatNoticeEvent = (sessionId: string) => `chat-notice-${sessionId}`;

export const renameSession = (id: string, title: string) => invoke<void>('rename_session', { id, title });

/** 克隆会话:新建「副本-{原标题}」,复制 project_id / settings / 全部消息。 */
export const cloneSession = (id: string) => invoke<string>('clone_session', { id });

/** 导出会话文件(前端组装内容,后端凭 pickSavePath 令牌写盘),返回实际写入路径。
 *  扩展名由令牌路径锁定,后端仅放行 .md / .html。 */
export const sessionExportFile = (id: string, content: string, token: string, overwrite: boolean) =>
  invoke<string>('session_export_file', { id, content, token, overwrite });

export const setSessionModel = (id: string, modelId: string) =>
  invoke<void>('set_session_model', { id, modelId });

export const deleteSession = (id: string) => invoke<void>('delete_session', { id });

/** 仅当会话没有任何消息时删除(空对话默认不保留),返回是否已删。 */
export const deleteSessionIfEmpty = (id: string) => invoke<boolean>('delete_session_if_empty', { id });

/** 批量清理空会话(0 条消息且超过 grace 秒未更新),返回被删 id 列表。 */
export const pruneEmptySessions = (graceSecs?: number) =>
  invoke<string[]>('prune_empty_sessions', { graceSecs: graceSecs ?? null });

/** 更新会话的对话内联网开关。 */
export const setSessionWebSearch = (id: string, enabled: boolean) =>
  invoke<void>('set_session_web_search', { id, enabled });

/** 更新切换模型时的记忆注入策略(D3.1)。 */
export const setSessionMemoryStrategy = (id: string, strategy: MemoryStrategy) =>
  invoke<void>('set_session_memory_strategy', { id, strategy });

/** 更新会话级工作台模式覆盖(D16):inherit / chat / work。 */
export const setSessionWorkbenchMode = (id: string, mode: WorkbenchMode) =>
  invoke<void>('set_session_workbench_mode', { id, mode });

/** 更新会话级权限档覆盖(D11):inherit / ask / workspace / full。 */
export const setSessionPermissionMode = (id: string, mode: PermissionMode) =>
  invoke<void>('set_session_permission_mode', { id, mode });

/** 更新会话运行模式(V50):chat = 不接触本机;task = 全量能力。 */
export const setSessionMode = (id: string, mode: ChatMode) => invoke<void>('set_session_mode', { id, mode });

/** 切换会话计划模式(D-05):开启后写/执行类工具被拒,只读工具照常可用。 */
export const setSessionPlanMode = (id: string, enabled: boolean) =>
  invoke<void>('set_session_plan_mode', { id, enabled });

/** 置顶/取消置顶(V64 / P1-5)。置顶后会话在侧栏排最顶,重启保持。 */
export const setSessionPinned = (id: string, pinned: boolean) =>
  invoke<void>('set_session_pinned', { id, pinned });

/** 更新会话标签(V64 / P1-5)。tags 为逗号分隔原始字符串,后端统一 trim 去空。 */
export const setSessionTags = (id: string, tags: string) =>
  invoke<void>('set_session_tags', { id, tags });

// ============ Agent 模板(B2) ============

export const listAgentTemplates = () => invoke<AgentTemplate[]>('list_agent_templates');

/** 列出当前工作区可见的 Skills（内置 / 全局 / 项目），用于设置页来源标注。
 *  M2/M5:同时返回解析失败清单与 agent↔skill id 冲突清单。 */
export const listSkills = (sessionId?: string | null) =>
  invoke<SkillListResult>('list_skills', { sessionId: sessionId ?? null });

/** M2:在全局 skills 目录下新建一个 SKILL.md 骨架;成功返回绝对路径。 */
export const createSkill = (name: string, description: string, triggers: string[]) =>
  invoke<string>('create_skill', { name, description, triggers });

export const saveAgentTemplate = (agent: AgentTemplate) => invoke<void>('save_agent_template', { agent });

export const deleteAgentTemplate = (agentId: string) => invoke<void>('delete_agent_template', { agentId });

/** 恢复所有被用户删除的内置智能体(默认助手除外的内置)。 */
export const restoreBuiltinAgents = () => invoke<void>('restore_builtin_agents');

/** 导出智能体并弹出原生「另存为」对话框;用户取消返回 null,成功返回实际写入路径。 */
export const exportAgentToFile = (agentId: string) =>
  invoke<string | null>('export_agent_to_file', { agentId });

/** 弹出原生「打开文件」对话框,供用户选择关联的 prompt / tools 文件;取消返回 null。 */
export const pickAgentFile = (title: string, filterName: string, filterExt: string) =>
  invoke<string | null>('pick_agent_file', { title, filterName, filterExt });

export const importAgentTemplate = (json: string) => invoke<void>('import_agent_template', { json });

/** 绑定/解绑会话的 Agent(agentId=null 解绑;绑定时同步记忆注入策略 + 渲染写入 system_prompt)。 */
export const setSessionAgent = (id: string, agentId: string | null) =>
  invoke<void>('set_session_agent', { id, agentId });

/** 仅把 Agent 渲染后的 system_prompt 写入会话设置(B4 / F2,不改变绑定)。 */
export const applyAgentPrompt = (id: string, agentId: string) =>
  invoke<void>('apply_agent_prompt', { id, agentId });
