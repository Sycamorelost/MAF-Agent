//! 用量统计 IPC:时间窗 / 时段筛选 / 汇总 / 明细 / 热力图 / 复算。
//!
//! 从 provider.ts 迁出(保持文件行数上限),对外仍由 index.ts 聚合导出。

import { invoke } from '@tauri-apps/api/core';

/** 时间范围筛选:Unix 秒,from 含 / to 不含;时段为本地小时 0–23,两者同时提供才生效。 */
export interface UsageFilterInput {
  from?: number | null;
  to?: number | null;
  hourFrom?: number | null;
  hourTo?: number | null;
}

export interface UsageTotals {
  requests: number;
  tokens: number;
  failed: number;
  rate_limited: number;
  avg_first_token_ms: number | null;
  /** 总成本(纳元,1e-9 元);未计价请求不计入 */
  cost_nano: number;
  /** 成功请求数(coverage 分母) */
  successful_requests: number;
  /** 成功且有定价的请求数 */
  costed_requests: number;
  /** 成功但未计价的请求数 */
  uncosted_requests: number;
  /** 计价覆盖率 0..1 */
  cost_coverage: number;
  /** 输入 token 合计(成功请求) */
  input_tokens: number;
  /** 输出 token 合计(成功请求) */
  output_tokens: number;
  /** 缓存命中输入 token(成功请求;厂商未上报的不计入) */
  cached_tokens: number;
  /** 未命中输入 token(成功请求;解析层按语义算出,聚合只求和) */
  uncached_input_tokens: number;
  /** 厂商未上报缓存用量的成功请求数(未知 ≠ 0 命中) */
  cache_unknown_requests: number;
  /** 缓存命中 Token 占比 0..1,分母为(命中 + 未命中)输入 token */
  cache_hit_rate: number;
  /** 缓存命中(cached > 0)的成功请求数 */
  hit_requests: number;
  /** 已上报缓存的成功请求数(请求命中率分母) */
  reported_requests: number;
  /** 请求命中率 0..1 = hit_requests / reported_requests */
  request_hit_rate: number;
  /** 旧口径(cache_mode = legacy)的成功请求数:数值沿用回填值,不重算 */
  legacy_requests: number;
}

export interface UsageGroup {
  key: string;
  name: string;
  slot_id: number | null;
  cooling: boolean;
  requests: number;
  tokens: number;
  failed: number;
  rate_limited: number;
  avg_first_token_ms: number | null;
  /** 该分组成本(纳元,1e-9 元) */
  cost_nano: number;
  /** 该分组成功但未计价的请求数 */
  uncosted_requests: number;
  /** 该分组缓存命中输入 token */
  cached_tokens: number;
  /** 该分组未命中输入 token */
  uncached_input_tokens: number;
  /** 该分组厂商未上报缓存的成功请求数 */
  cache_unknown_requests: number;
  /** 该分组缓存命中(cached > 0)的成功请求数 */
  hit_requests: number;
  /** 该分组已上报缓存的成功请求数(请求命中率分母) */
  reported_requests: number;
}

export interface UsageSummary {
  totals: UsageTotals;
  groups: UsageGroup[];
}

/** 热力图一格:星期(0=周日)× 小时。 */
export interface UsageHour {
  dow: number;
  hour: number;
  requests: number;
  tokens: number;
}

export interface UsageEntry {
  id: number;
  provider_id: string;
  model_id: string;
  slot_id: number;
  slot_label: string | null;
  key_masked: string | null;
  status: string;
  error_kind: string | null;
  input_tokens: number | null;
  output_tokens: number | null;
  total_tokens: number | null;
  /** 思考 token(V14;思考开启的请求才有) */
  reasoning_tokens: number | null;
  /** 缓存命中输入 token(V17;null = 厂商未返回,未知 ≠ 0) */
  cached_tokens: number | null;
  /** 缓存写入 token(V46;Anthropic 的 cache_creation_input_tokens) */
  cache_write_tokens: number | null;
  /** 未命中输入 token(V46;解析层按语义算出) */
  uncached_input_tokens: number | null;
  /** 缓存口径标记:openai_inclusive / anthropic_exclusive / unknown / legacy */
  cache_mode: string | null;
  first_token_ms: number | null;
  total_ms: number | null;
  created_at: number;
  /** 会话绑定的助手 id(未绑定为 null) */
  agent_id: string | null;
  agent_name: string | null;
  /** 本次有效成本(纳元,1e-9 元,旧记录已折算);null = 未计价 */
  cost_nano: number | null;
  /** 落库当时的计价快照 JSON(单价 / 汇率 / 卡 id),供审计复算 */
  pricing_snapshot: string | null;
  /** model_card | custom | unpriced | none */
  cost_source: string | null;
}

/** 复算报告的一行(按 provider × model 聚合,只读对比)。 */
export interface UsageRecalcRow {
  provider_id: string;
  model_id: string;
  requests: number;
  /** 当时落库的成本(纳元) */
  stored_nano: number;
  /** 按当前定价试算的成本(纳元);null = 当前无定价 */
  current_nano: number | null;
  /** 差异(试算 - 落库);null = 无法试算 */
  delta_nano: number | null;
  unpriced_requests: number;
}

export interface UsageRecalcReport {
  days: number;
  rows: UsageRecalcRow[];
  stored_total_nano: number;
  current_total_nano: number;
}

/** 单会话用量(仅成功请求)。 */
export interface SessionUsageStats {
  requests: number;
  input_tokens: number;
  output_tokens: number;
  cached_tokens: number;
  uncached_tokens: number;
  total_tokens: number;
  cache_unknown_requests: number;
  /** 缓存命中(cached > 0)的成功请求数 */
  hit_requests: number;
  /** 已上报缓存的成功请求数 */
  reported_requests: number;
}

/** 时间筛选 → invoke 参数(Tauri 会把 camelCase 映射到 Rust snake_case)。 */
function filterArgs(filter?: UsageFilterInput) {
  return {
    from: filter?.from ?? null,
    to: filter?.to ?? null,
    hourFrom: filter?.hourFrom ?? null,
    hourTo: filter?.hourTo ?? null,
  };
}

export const usageSummary = (
  dimension: 'model' | 'provider' | 'key' | 'agent',
  days: number,
  filter?: UsageFilterInput,
) => invoke<UsageSummary>('usage_summary', { dimension, days, ...filterArgs(filter) });

export const usageEntries = (
  limit: number,
  days: number,
  dimension?: 'model' | 'provider' | 'key' | 'agent',
  key?: string,
  filter?: UsageFilterInput,
) => invoke<UsageEntry[]>('usage_entries', { limit, days, dimension, key, ...filterArgs(filter) });

export const usageKeyHealth = (providerId: string, days: number, filter?: UsageFilterInput) =>
  invoke<UsageGroup[]>('usage_key_health', { providerId, days, ...filterArgs(filter) });

/** 热力图数据:近 days 天按「星期 × 小时」分桶。 */
export const usageHourly = (days: number, filter?: UsageFilterInput) =>
  invoke<UsageHour[]>('usage_hourly', { days, ...filterArgs(filter) });

/** 按当前定价试算历史成本(干跑,不写库)。 */
export const usageRecalc = (days: number) => invoke<UsageRecalcReport>('usage_recalc', { days });

/** 用量明细导出为格式化 Excel:返回实际写入路径与行数。 */
export const exportUsageEntriesXlsx = (p: {
  days: number;
  dimension?: 'model' | 'provider' | 'key' | 'agent';
  key?: string;
  filter?: UsageFilterInput;
  token: string;
  overwrite: boolean;
}) =>
  invoke<{ path: string; rows: number }>('export_usage_entries_xlsx', {
    dimension: p.dimension ?? null,
    key: p.key ?? null,
    days: p.days,
    ...filterArgs(p.filter),
    token: p.token,
    overwrite: p.overwrite,
  });

export const sessionUsageStats = (sessionId: string) =>
  invoke<SessionUsageStats>('session_usage_stats', { sessionId });

export const exportRunMetrics = (
  format: 'json' | 'csv',
  token: string,
  overwrite: boolean,
  limit = 1000,
  sessionId?: string,
) =>
  invoke<string>('export_run_metrics', {
    sessionId: sessionId ?? null,
    limit,
    format,
    token,
    overwrite,
  });
