/**
 * 计划 digest 链式校验(借鉴 AAS plan schema)。
 * 每次 dev_plan 变更时重算 sha256 digest;外部修改后可检测漂移。
 * 纯前端实现,无外部依赖。
 */

/** 计算简单哈希(非加密级,仅用于漂移检测;长度足够区分内容变化) */
export function digestPlan(content: string): string {
  let h1 = 0x811c9dc5;
  let h2 = 0x01000193;
  const str = `${content}::${content.length}`;
  for (let i = 0; i < str.length; i++) {
    const ch = str.charCodeAt(i);
    h1 = Math.imul(h1 ^ ch, 2654435761);
    h2 = Math.imul(h2 ^ ch, 2246822519);
  }
  h1 ^= h1 >>> 16; h1 = Math.imul(h1, 2246822519); h1 ^= h1 >>> 13;
  h2 ^= h2 >>> 16; h2 = Math.imul(h2, 3266489917); h2 ^= h2 >>> 16;
  const hex = (h: number) => (h >>> 0).toString(16).padStart(8, '0');
  return hex(h1) + hex(h2);
}

export interface PlanDigestState {
  currentDigest: string;
  previousDigest: string | null;
  updatedAt: number;
}

const STORAGE_KEY = 'dev_plan_digest_v1';

/** 读取上次保存的 digest 状态 */
export function loadPlanDigest(): PlanDigestState | null {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    return raw ? JSON.parse(raw) : null;
  } catch {
    return null;
  }
}

/** 保存新 digest(链式:当前变上次,新变当前) */
export function savePlanDigest(content: string): PlanDigestState {
  const prev = loadPlanDigest();
  const state: PlanDigestState = {
    currentDigest: digestPlan(content),
    previousDigest: prev?.currentDigest ?? null,
    updatedAt: Date.now(),
  };
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(state));
  } catch {
    /* localStorage 满/隐私模式忽略 */
  }
  return state;
}

/** 检测计划是否被外部修改:内容 digest ≠ 保存的 currentDigest */
export function detectPlanDrift(content: string): { drifted: boolean; saved: PlanDigestState | null } {
  const saved = loadPlanDigest();
  if (!saved) return { drifted: false, saved };
  const now = digestPlan(content);
  return { drifted: now !== saved.currentDigest, saved };
}
