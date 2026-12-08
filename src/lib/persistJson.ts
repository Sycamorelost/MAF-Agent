//! 本地面板数据的 JSON 持久化(大纲/证据/里程碑/场景)。
//!
//! 只在浏览器环境读写;解析失败一律回落到默认值,不让坏数据阻断渲染。

export function readJson<T>(key: string, fallback: T): T {
  if (typeof localStorage === 'undefined') return fallback;
  try {
    const raw = localStorage.getItem(key);
    if (!raw) return fallback;
    return JSON.parse(raw) as T;
  } catch {
    return fallback;
  }
}

export function writeJson(key: string, value: unknown): void {
  if (typeof localStorage === 'undefined') return;
  try {
    localStorage.setItem(key, JSON.stringify(value));
  } catch {
    // 配额满/隐私模式:内存态仍然可用,静默降级
  }
}
