//! PreviewHost 有界 LRU 缓存 —— key = descriptor.id:version。
//!
//! 目的:
//! - 缩略层 / 停靠层 / 专注层 同文件不重复 IPC
//! - 文件变化后 version 变,自动 miss 重新拉取
//! - 上限 24 条 / 64MB,切页关窗时可手动 evict

interface CacheEntry<T> {
  data: T;
  sizeBytes: number;
  timestamp: number;
}

export class PreviewCache<T> {
  private readonly map = new Map<string, CacheEntry<T>>();
  private readonly maxEntries: number;
  private readonly maxBytes: number;

  constructor(maxEntries = 24, maxBytes = 64 * 1024 * 1024) {
    this.maxEntries = maxEntries;
    this.maxBytes = maxBytes;
  }

  get(key: string): T | undefined {
    const entry = this.map.get(key);
    if (!entry) return undefined;
    entry.timestamp = Date.now();
    // 重排到末尾 = 最近使用
    this.map.delete(key);
    this.map.set(key, entry);
    return entry.data;
  }

  set(key: string, data: T, sizeBytes = 0): void {
    // 如果已有,先删掉旧的
    this.map.delete(key);
    this.map.set(key, { data, sizeBytes, timestamp: Date.now() });
    this.evictIfNeeded();
  }

  has(key: string): boolean {
    return this.map.has(key);
  }

  delete(key: string): void {
    this.map.delete(key);
  }

  clear(): void {
    this.map.clear();
  }

  get size(): number {
    let total = 0;
    for (const e of this.map.values()) total += e.sizeBytes;
    return total;
  }

  get count(): number {
    return this.map.size;
  }

  private evictIfNeeded(): void {
    // 先按 entries 清理
    while (this.map.size > this.maxEntries) {
      const oldestKey = this.map.keys().next().value as string;
      this.map.delete(oldestKey);
    }
    // 再按 bytes 清理
    let total = 0;
    const keys: string[] = [];
    for (const [k, v] of this.map) {
      total += v.sizeBytes;
      keys.push(k);
    }
    // keys 保持插入顺序(即最近使用在尾)
    let i = 0;
    while (total > this.maxBytes && i < keys.length) {
      const key = keys[i++];
      const entry = this.map.get(key);
      if (entry) {
        total -= entry.sizeBytes;
        this.map.delete(key);
      }
    }
  }
}

/** 全局单例:PreviewHost 共用。 */
export const previewCache = new PreviewCache<unknown>();
