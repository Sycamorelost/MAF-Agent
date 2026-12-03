﻿import { invoke } from '@tauri-apps/api/core';

import type { MessageRow, BranchInfo } from './types';

// ============ message ============

export interface AppendMessageInput {
  session_id: string;
  role: 'user' | 'assistant' | 'system';
  content: string;
  model_id?: string | null;
  tokens?: number;
  attachments?: string | null;
  sources?: string | null;
  /** 思考过程文本(V14;assistant 消息可选,缺省空串) */
  reasoning?: string | null;
  /** V36(P1):断流/报错时保存的部分内容(true = 已中断,前端气泡显示标记) */
  partial?: boolean;
}

/** 追加一条消息;P12:返回完整行(前端直接乐观插入,无需整页重拉)。 */
export const appendMessage = (input: AppendMessageInput) =>
  invoke<MessageRow>('append_message', { input });

export interface MessagePage {
  messages: MessageRow[];
  has_more: boolean;
}

/** 分页消息:`beforeId` 为空取最近一页,否则取更早一页。 */
export const listMessagesPage = (
  sessionId: string,
  beforeId?: number,
  limit = 100,
  branchId?: string,
) =>
  invoke<MessagePage>('list_messages_page', {
    sessionId,
    branchId: branchId ?? null,
    beforeId: beforeId ?? null,
    limit,
  });

export const deleteMessage = (id: number) => invoke<void>('delete_message', { id });

// ============ 会话分支树(F4) ============

export const listBranches = (sessionId: string) =>
  invoke<BranchInfo[]>('list_branches', { sessionId });

/** 从指定消息处分叉并切换激活分支(旧分支完整保留),返回新 branch_id。 */
export const forkBranch = (sessionId: string, fromMessageId: number) =>
  invoke<string>('fork_branch', { sessionId, fromMessageId });

export const setActiveBranch = (sessionId: string, branchId: string) =>
  invoke<void>('set_active_branch', { sessionId, branchId });

/** 重命名分支(空名 = 恢复默认显示名)。 */
export const renameBranch = (sessionId: string, branchId: string, name: string) =>
  invoke<void>('rename_branch', { sessionId, branchId, name });

/** 删除分支(main 不可删;删除激活分支自动回退 main)。 */
export const deleteBranch = (sessionId: string, branchId: string) =>
  invoke<void>('delete_branch', { sessionId, branchId });


