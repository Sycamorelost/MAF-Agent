import { invoke } from '@tauri-apps/api/core';

// ============ 全局搜索 ============

export interface SessionHit {
  id: string;
  title: string;
  updated: string;
}

export interface MessageHit {
  session_id: string;
  session_title: string;
  message_id: number;
  role: string;
  snippet: string;
  created: string;
  /** 消息所属分支(F4;跳转时若与会话激活分支不同,先切换再定位) */
  branch_id: string;
}

export interface MemoryHit {
  session_id: string;
  session_title: string;
  snippet: string;
}

/** 知识库命中(迭代 D8)。 */
export interface NoteHit {
  id: string;
  title: string;
  snippet: string;
  updated: string;
}

/** 附件命中(文件名 / 解析摘要 / 提取正文)。 */
export interface AttachmentHit {
  path: string;
  name: string;
  kind: string;
  session_id: string;
  session_title: string;
  message_id: number;
  branch_id: string;
  snippet: string;
}

export interface SearchResults {
  sessions: SessionHit[];
  messages: MessageHit[];
  memory: MemoryHit[];
  notes: NoteHit[];
  attachments: AttachmentHit[];
  /** 任务命中(P0-3):点击跳转任务中心并按 id 高亮。 */
  tasks?: TaskHit[];
  /** 决策命中(P0-3):点击跳回对应会话并滚动到该 run。 */
  decisions?: DecisionHit[];
  /** 产物命中(P0-3):点击在会话中定位产物卡片。 */
  deliverables?: DeliverableHit[];
}

/** 任务命中(P0-3 / B8)。 */
export interface TaskHit {
  id: string;
  session_id: string;
  session_title: string;
  title: string;
  snippet: string;
  status: string;
  updated: string;
}

/** 决策命中(P0-3 / B8)。 */
export interface DecisionHit {
  decision_id: string;
  session_id: string;
  session_title: string;
  topic: string;
  snippet: string;
  status: string;
  created: string;
}

/** 产物命中(P0-3 / B8)。 */
export interface DeliverableHit {
  id: number;
  session_id: string;
  session_title: string;
  message_id: number | null;
  name: string;
  path: string;
  note: string;
  created: string;
}

export const searchAll = (query: string) => invoke<SearchResults>('search_all', { query });

// ============ 知识库 / 笔记库(迭代 D8) ============

export interface NoteMeta {
  id: string;
  title: string;
  tags: string[];
  created: string;
  updated: string;
  /** 正文摘要(列表预览) */
  excerpt: string;
}

export interface NoteDoc {
  id: string;
  title: string;
  tags: string[];
  created: string;
  updated: string;
  body: string;
  /** 笔记文件绝对路径(data/notes/{id}.md),版本历史按此路径快照 */
  path: string;
}

export const notesList = () => invoke<NoteMeta[]>('notes_list');

export const notesGet = (id: string) => invoke<NoteDoc>('notes_get', { id });

/** 新建/保存笔记(id=null 表示新建)。 */
export const notesSave = (id: string | null, title: string, tags: string[], body: string) =>
  invoke<NoteDoc>('notes_save', { id, title, tags, body });

export const notesDelete = (id: string) => invoke<void>('notes_delete', { id });

// ============ 预置知识库一键重新导入 ============

/** 单条处理结果(弹窗逐条展示)。 */
export interface ReimportItem {
  id: string;
  title: string;
  /** 处理说明:合并细节 / 恢复原因 / 跳过原因 */
  detail: string;
}

/** 重新导入报告:恢复 / 合并 / 完全重复 三组。 */
export interface ReimportReport {
  added: ReimportItem[];
  merged: ReimportItem[];
  skipped: ReimportItem[];
}

/** 一键重新导入预置内容:恢复缺失 + 合并不覆盖,返回报告。 */
export const notesReimportPresets = () => invoke<ReimportReport>('notes_reimport_presets');
