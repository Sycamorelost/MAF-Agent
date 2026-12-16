//! 任务(V25 / D8)IPC 封装 —— 对应 Rust 侧 commands::tasks。
//! 任务 = 目标级卡片(标题/目标/状态/优先级/计划);步骤级清单见 session.ts 的 todos。

import { invoke } from '@tauri-apps/api/core';

/** 任务状态:pending / running / paused / done / failed / cancelled。 */
export type TaskStatus = 'pending' | 'running' | 'paused' | 'done' | 'failed' | 'cancelled';

/** 任务优先级:low / normal / high。 */
export type TaskPriority = 'low' | 'normal' | 'high';

/** Task Mode 阶段(A1):空串 = 未启用阶段控制(不限制工具)。 */
export type TaskPhase = '' | 'planning' | 'executing' | 'verifying';

/** 目标级任务(与后端 tasks::Task 对齐)。 */
export interface Task {
  id: string;
  session_id: string;
  title: string;
  goal: string;
  status: TaskStatus;
  priority: TaskPriority;
  /** 计划步骤 JSON 字符串(TaskPlan);null = 未规划 */
  plan: string | null;
  /** 阶段控制(V51):空 = 未启用 */
  phase: TaskPhase;
  /** 截止时间(RFC3339);null = 无 */
  deadline: string | null;
  /** 阻塞原因:approval / decision / error;null = 未阻塞 */
  blocked: string | null;
  /** P1-3:重复规则 JSON;null/空 = 一次性任务 */
  recurrence: string | null;
  /** P1-3:阻塞任务 id JSON 数组;null/空 = 无依赖 */
  blocked_by: string | null;
  created: string;
  updated: string;
}

/** 部分更新补丁:只传需要改的字段;phase / deadline / blocked / recurrence / blocked_by 传空串表示清除。 */
export interface TaskPatch {
  title?: string;
  goal?: string;
  status?: TaskStatus;
  priority?: TaskPriority;
  phase?: TaskPhase;
  deadline?: string;
  blocked?: string;
  /** P1-3:重复规则 JSON;不传 = 不改,空串 = 清除 */
  recurrence?: string;
  /** P1-3:阻塞任务 id JSON 数组;不传 = 不改,空串 = 清除 */
  blocked_by?: string;
}

/** 跨会话任务总览条目(N1)。 */
export interface BoardTask {
  id: string;
  session_id: string;
  session_title: string;
  project_name: string | null;
  title: string;
  goal: string;
  status: TaskStatus;
  phase: TaskPhase;
  priority: TaskPriority;
  blocked: string | null;
  deadline: string | null;
  updated: string;
  steps_total: number;
  steps_done: number;
}

export interface BoardData {
  tasks: BoardTask[];
  /** 符合条件的任务总数(未截断);tasks 最多 300 条 */
  total: number;
  /** 全局待审批数(内存队列) */
  pending_approvals: number;
  /** 待处理决策数(库内 pending) */
  pending_decisions: number;
}

/** 计划步骤(plan JSON 的元素)。 */
export interface TaskStep {
  id: string;
  title: string;
  status: 'pending' | 'in_progress' | 'completed';
}

/** plan JSON 结构:只存步骤数组,不存大段正文。 */
export interface TaskPlan {
  steps: TaskStep[];
}

/** 解析 plan JSON;空/非法一律视为无步骤(不让坏数据炸掉面板)。 */
export function parseTaskPlan(plan: string | null): TaskStep[] {
  if (!plan) return [];
  try {
    const v = JSON.parse(plan) as Partial<TaskPlan>;
    return Array.isArray(v.steps) ? v.steps : [];
  } catch {
    return [];
  }
}

export const taskList = (sessionId: string) => invoke<Task[]>('task_list', { sessionId });

/** 新建目标级任务(归属指定会话,新建即进入执行阶段)。 */
export const taskCreate = (
  sessionId: string,
  title: string,
  goal = '',
  priority: TaskPriority = 'normal',
) => invoke<Task>('task_create', { sessionId, title, goal, priority });

/** 删除任务;步骤清单的 task_id 关联不清空,仍按会话维度可用。 */
export const taskDelete = (id: string) => invoke<void>('task_delete', { id });

/** 把一组步骤清单(todos)提升为目标级任务(B3);后端回写 todos.task_id 并广播 session-todos 事件。 */
export const taskPromoteTodos = (
  sessionId: string,
  title: string,
  todoIds: string[],
) =>
  invoke<Task>('task_promote_todos', {
    input: { session_id: sessionId, title, todo_ids: todoIds },
  });

/** 部分更新任务(只写 patch 中出现的字段)。 */
export const taskUpdate = (id: string, patch: TaskPatch) =>
  invoke<void>('task_update', { id, patch });

/** N1:跨会话任务总览 + 待审批 / 待决策计数。 */
export const taskBoardList = () => invoke<BoardData>('task_board_list');

/** 写回计划步骤(null 清除)。 */
export const taskSetPlan = (id: string, steps: TaskStep[] | null) =>
  invoke<void>('task_set_plan', { id, plan: steps ? JSON.stringify({ steps }) : null });
