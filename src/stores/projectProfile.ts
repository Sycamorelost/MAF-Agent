//! M4 项目画像的前端缓存(§8.1)—— 单一数据源。
//!
//! 为什么要有 store:计划页要展示画像,运行页要用画像预填 dev 命令/端口。
//! 两个面板各自 invoke 会重复扫描 manifest;这里按 root 缓存一份,谁先需要谁触发加载。
//!
//! 失败语义:加载失败只置 error,**不覆盖**已成功加载的画像(避免一次抖动清空界面)。

import { create } from 'zustand';
import { devProjectProfile, devProjectProfileClearCache } from '../lib/ipc/devworkbench';
import { runScriptCommand } from '../lib/devworkbench/commands';
import type { ProjectProfile } from '../lib/devworkbench/types';

export interface ProfileEntry {
  profile: ProjectProfile | null;
  loading: boolean;
  error: string | null;
}

interface ProjectProfileState {
  byRoot: Record<string, ProfileEntry>;
  /** 加载画像;已有且未强制刷新时直接复用 */
  load: (root: string | null, force?: boolean) => Promise<void>;
  /** 清空缓存:root 为 undefined 时清全部 */
  clear: (root?: string) => Promise<void>;
}

const EMPTY: ProfileEntry = { profile: null, loading: false, error: null };

export const useProjectProfileStore = create<ProjectProfileState>((set, get) => ({
  byRoot: {},

  load: async (root, force = false) => {
    if (!root) return;
    const cur = get().byRoot[root] ?? EMPTY;
    if (cur.loading) return;
    if (!force && cur.profile) return;
    set((s) => ({ byRoot: { ...s.byRoot, [root]: { ...cur, loading: true, error: null } } }));
    try {
      // 强制刷新时先清后端缓存,否则拿回的仍是同一份 mtime 指纹命中的旧画像
      if (force) {
        try {
          await devProjectProfileClearCache(root);
        } catch {
          /* 清缓存失败不影响后续拉取 */
        }
      }
      const profile = await devProjectProfile(root);
      set((s) => ({
        byRoot: { ...s.byRoot, [root]: { profile, loading: false, error: null } },
      }));
    } catch (e) {
      set((s) => ({
        byRoot: {
          ...s.byRoot,
          // 保留旧画像,只把错误显示出来
          [root]: { ...cur, loading: false, error: e instanceof Error ? e.message : String(e) },
        },
      }));
    }
  },

  clear: async (root) => {
    try {
      await devProjectProfileClearCache(root ?? null);
    } catch {
      /* 后端缓存清理失败不影响本地清理 */
    }
    if (root) {
      set((s) => {
        const next = { ...s.byRoot };
        delete next[root];
        return { byRoot: next };
      });
    } else {
      set({ byRoot: {} });
    }
  },
}));

/** 从画像里挑一个可直接用于启动开发服务器的命令(只取真实存在的脚本)。 */
export function suggestDevCommand(profile: ProjectProfile | null): { command: string; port: number | null } | null {
  if (!profile) return null;
  for (const app of profile.apps) {
    const script = app.scripts.dev ? 'dev' : app.scripts.start ? 'start' : null;
    if (!script) continue;
    // 子应用要切到自己的 cwd:监管器只接受一条命令行,这里显式 cd
    const base = runScriptCommand(app.manager, script);
    return {
      command: app.dir === '.' ? base : `cd ${app.dir} && ${base}`,
      port: app.port,
    };
  }
  return null;
}
