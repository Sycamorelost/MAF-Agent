//! M4 ChangeSet 执行引擎 —— 写前冲突检测 + 落盘 + 可回滚(§8.2)。
//!
//! 不变量:
//! - 写前必须做冲突检测:当前内容散列与基线不一致 → 拒绝写入,不部分落盘
//! - 每一步写入前记录反向操作(undo),任一步失败时按已记录 undo 回滚
//! - 回滚本身失败只记录,不再次抛错(避免掩盖原始失败)
//! - 全部纯函数 + 注入式 VFS,可在 jsdom/node 下测试,不发 IPC

import type { ChangeSet, ConflictReport } from './types';
import { detectConflicts } from './types';

export interface FileContent {
  path: string;
  content: string;
}

export interface Vfs {
  get(path: string): Promise<string | null>;
  put(path: string, content: string): Promise<void>;
  delete(path: string): Promise<void>;
}

export type Hasher = (content: string) => Promise<string>;

/** 默认散列:浏览器用 crypto.subtle,Node 用 crypto 模块;不可用时退回 djb2 hex。 */
export const defaultHasher: Hasher = async (content) => {
  const g = globalThis as unknown as {
    crypto?: { subtle?: { digest: (a: string, d: Uint8Array) => Promise<ArrayBuffer> } };
  };
  if (g.crypto?.subtle) {
    const buf = new TextEncoder().encode(content);
    const digest = await g.crypto.subtle.digest('SHA-256', buf);
    return [...new Uint8Array(digest)].map((b) => b.toString(16).padStart(2, '0')).join('');
  }
  // Node / 兜底:同步 djb2(测试与不支持 subtle 的环境)
  let h = 5381;
  for (let i = 0; i < content.length; i++) {
    h = (h * 33) ^ content.charCodeAt(i);
  }
  return (h >>> 0).toString(16);
};

type UndoOp =
  | { kind: 'restore'; path: string; content: string }
  | { kind: 'remove'; path: string };

export interface ApplyResult {
  applied: boolean;
  conflicts: ConflictReport[];
  /** 失败时已成功写入、已被回滚的文件数 */
  rolledBack: number;
  error?: string;
}

/** 读取当前文件 → 计算散列映射 → 交给 detectConflicts。 */
export async function detectConflictsLive(
  changeset: ChangeSet,
  vfs: Vfs,
  hash: Hasher = defaultHasher,
): Promise<ConflictReport[]> {
  const current: Record<string, string> = {};
  // 记录当前确实不存在的文件(用于区分"被修改"与"已消失")
  const absent = new Set<string>();
  for (const f of changeset.files) {
    const content = await vfs.get(f.path);
    if (content == null) {
      absent.add(f.path);
      current[f.path] = ''; // 占位:新建文件(基线空)不会被判冲突
    } else {
      current[f.path] = await hash(content);
    }
  }
  const conflicts = detectConflicts(changeset, current);
  // 修正原因:基线非空但文件已消失 → "文件已不存在"
  for (const c of conflicts) {
    const f = changeset.files.find((x) => x.path === c.path);
    if (f && absent.has(c.path) && f.hash !== '') {
      c.reason = '文件已不存在';
      c.current_hash = '';
    }
  }
  return conflicts;
}

/**
 * 应用变更集:把 `contents` 中的文件写入 VFS。
 * 写前对 changeset.files 做冲突检测;有冲突则完全不写。
 * 每写一个文件记录 undo;中途失败则回滚已写文件。
 */
export async function applyChangeSet(
  changeset: ChangeSet,
  contents: FileContent[],
  vfs: Vfs,
  hash: Hasher = defaultHasher,
): Promise<ApplyResult> {
  let conflicts: ConflictReport[];
  try {
    conflicts = await detectConflictsLive(changeset, vfs, hash);
  } catch (e) {
    // 读取失败(权限/越界/超限)不能当成“文件不存在”继续写
    return {
      applied: false,
      conflicts: [],
      rolledBack: 0,
      error: e instanceof Error ? e.message : String(e),
    };
  }
  if (conflicts.length > 0) {
    return { applied: false, conflicts, rolledBack: 0 };
  }

  const byPath = new Map(contents.map((c) => [c.path, c.content]));
  const undo: UndoOp[] = [];

  try {
    for (const f of changeset.files) {
      const newContent = byPath.get(f.path);
      if (newContent === undefined) {
        // 变更集声明了该文件但没给新内容 → 视为删除
        const prev = await vfs.get(f.path);
        await vfs.delete(f.path);
        undo.push(prev == null ? { kind: 'remove', path: f.path } : { kind: 'restore', path: f.path, content: prev });
        continue;
      }
      const prev = await vfs.get(f.path);
      await vfs.put(f.path, newContent);
      undo.push(prev == null ? { kind: 'remove', path: f.path } : { kind: 'restore', path: f.path, content: prev });
    }
    return { applied: true, conflicts: [], rolledBack: 0 };
  } catch (e) {
    // 回滚已写入的部分(逆序)
    let rolledBack = 0;
    for (let i = undo.length - 1; i >= 0; i--) {
      const op = undo[i];
      try {
        if (op.kind === 'restore') await vfs.put(op.path, op.content);
        else await vfs.delete(op.path);
        rolledBack += 1;
      } catch {
        // 回滚失败不掩盖原始错误
      }
    }
    return {
      applied: false,
      conflicts: [],
      rolledBack,
      error: e instanceof Error ? e.message : String(e),
    };
  }
}

/** 构造一个用于测试/内存的 VFS。 */
export function makeMemoryVfs(initial: Record<string, string> = {}): Vfs & {
  snapshot: () => Record<string, string>;
} {
  const store = new Map<string, string>(Object.entries(initial));
  return {
    get(path) {
      return Promise.resolve(store.has(path) ? store.get(path)! : null);
    },
    put(path, content) {
      store.set(path, content);
      return Promise.resolve();
    },
    delete(path) {
      store.delete(path);
      return Promise.resolve();
    },
    snapshot() {
      return Object.fromEntries(store);
    },
  };
}
