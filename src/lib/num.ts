//! 数值辅助的唯一实现(避免各模块各写一份 Math.min/max 组合)。

/** 把 value 钳制到 [min, max]。 */
export function clamp(value: number, min: number, max: number): number {
  return Math.min(max, Math.max(min, value));
}
