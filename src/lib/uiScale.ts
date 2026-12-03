//! 全局字号缩放 —— 仅缩放字号 token(-font-*),间距/圆角也按同一比例跟随。
//! 用户值存 localStorage,启动时写回 --ui-scale;设置页「字体大小」实时调整。
//!
//! 非 CSS 渲染层(xterm 字号按像素算)无法通过 CSS 变量跟随,
//! 因此 applyUiScale 会派发 UI_SCALE_EVENT,由需要自适应的组件监听。

import { clamp } from './num';

const KEY = 'maf.uiScale';

export const UI_SCALE_DEFAULT = 1;
export const UI_SCALE_MIN = 0.85;
export const UI_SCALE_MAX = 1.3;
/** 缩放变更事件:detail 为实际生效值 */
export const UI_SCALE_EVENT = 'maf:ui-scale';

/** 保留两位小数后钳制到允许区间。 */
function normalize(v: number): number {
  return clamp(Math.round(v * 100) / 100, UI_SCALE_MIN, UI_SCALE_MAX);
}

/** 读取已保存的缩放比例;缺失或非法时回落 1。 */
export function loadUiScale(): number {
  try {
    const raw = Number(localStorage.getItem(KEY));
    return Number.isFinite(raw) && raw > 0 ? normalize(raw) : UI_SCALE_DEFAULT;
  } catch {
    return UI_SCALE_DEFAULT; // 非浏览器环境(如 node 单测)无 localStorage,回落默认
  }
}

/** 读取当前生效的缩放值(以 CSS 变量为准,避免设置页改了变量但 store 未同步)。 */
export function readUiScale(): number {
  try {
    const v = Number(document.documentElement.style.getPropertyValue('--ui-scale'));
    return Number.isFinite(v) && v > 0 ? normalize(v) : loadUiScale();
  } catch {
    return UI_SCALE_DEFAULT;
  }
}

/** 应用缩放:写 CSS 变量并持久化,广播事件,返回实际生效值。 */
export function applyUiScale(scale: number): number {
  const v = normalize(scale);
  document.documentElement.style.setProperty('--ui-scale', String(v));
  try {
    localStorage.setItem(KEY, String(v));
  } catch {
    /* 隐私模式下写失败不影响本次生效 */
  }
  window.dispatchEvent(new CustomEvent<number>(UI_SCALE_EVENT, { detail: v }));
  return v;
}
