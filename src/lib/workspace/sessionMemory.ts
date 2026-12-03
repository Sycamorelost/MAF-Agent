//! 分屏状态记忆:按会话保存最近一次工作区布局。
//!
//! - 工作区每次变化都会写入 `workspace-session-layouts`;
//! - 用户从侧栏再次打开某个会话时,若该会话保存过多面板布局,直接恢复到工作区;
//! - 单面板布局不恢复(与常规会话页等价),避免打断普通阅读;
//! - 最多保留 40 个会话,超出按最近更新时间淘汰。

import { leavesOf, type WorkspaceSnapshotV2 } from './tree';

export const SESSION_LAYOUT_KEY = 'workspace-session-layouts';
const MAX_ENTRIES = 40;

interface StoredLayout extends WorkspaceSnapshotV2 {
  updated: number;
}

type StoredMap = Record<string, StoredLayout>;

function readMap(): StoredMap {
  try {
    const raw = localStorage.getItem(SESSION_LAYOUT_KEY);
    if (!raw) return {};
    const obj = JSON.parse(raw) as StoredMap;
    return obj && typeof obj === 'object' ? obj : {};
  } catch {
    return {};
  }
}

function writeMap(map: StoredMap): void {
  try {
    localStorage.setItem(SESSION_LAYOUT_KEY, JSON.stringify(map));
  } catch {
    /* 隐私模式 / 配额不足:记忆失败不影响主流程 */
  }
}

/** 记录快照到它包含的每个会话下(同一布局对其中任一会话都可恢复)。
 *  快照已收敛为单面板时,改为清除这些会话的记忆:下次进入应回到常规会话页。 */
export function rememberLayout(snap: WorkspaceSnapshotV2, now = Date.now()): void {
  const leaves = leavesOf(snap.tree);
  const ids = leaves
    .map((n) => n.pane.sessionId)
    .filter((id): id is string => !!id);
  if (ids.length === 0) return;
  const map = readMap();
  if (leaves.length < 2) {
    let changed = false;
    for (const id of ids) {
      if (id in map) {
        delete map[id];
        changed = true;
      }
    }
    if (changed) writeMap(map);
    return;
  }
  const entries: StoredMap = {};
  for (const id of ids) entries[id] = { ...snap, updated: now };
  // 保留其它会话的旧记忆,按最近更新时间截断到 40 条
  const merged: StoredMap = { ...map, ...entries };
  const kept = Object.entries(merged)
    .sort((a, b) => b[1].updated - a[1].updated)
    .slice(0, MAX_ENTRIES);
  writeMap(Object.fromEntries(kept));
}

/** 取某个会话保存的分屏布局;只有 ≥2 个面板才返回。 */
export function layoutForSession(sessionId: string): WorkspaceSnapshotV2 | null {
  const entry = readMap()[sessionId];
  if (!entry || !entry.tree) return null;
  if (leavesOf(entry.tree).length < 2) return null;
  return { tree: entry.tree, tabOrder: entry.tabOrder ?? [], activeId: entry.activeId ?? null };
}

/** 会话被删除时清掉对应记忆。 */
export function forgetSessionLayout(sessionId: string): void {
  const map = readMap();
  if (!(sessionId in map)) return;
  delete map[sessionId];
  writeMap(map);
}
