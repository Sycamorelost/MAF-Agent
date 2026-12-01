//! 用量统计数据源:时间窗 / 时段 / 分类维度 / 下钻全部下沉 SQL,图表与明细同口径。
//!
//! 从 SettingsPage 抽出(§10.2.1 A 阶段),页面只负责展示。

import { useEffect, useState } from 'react';
import * as ipc from '../../lib/ipc';

export type UsageDim = 'model' | 'provider' | 'key' | 'agent';

/** 时间筛选(界面态):日期为 YYYY-MM-DD;时段为本地小时 0–23,两者都非 null 才生效。 */
export interface UsageRange {
  fromDate: string;
  toDate: string;
  hourFrom: number | null;
  hourTo: number | null;
}

export const EMPTY_USAGE_RANGE: UsageRange = {
  fromDate: '',
  toDate: '',
  hourFrom: null,
  hourTo: null,
};

/** YYYY-MM-DD 的本地零点秒数;offsetDays 用于取「次日零点」构成半开区间。 */
function localDaySecs(date: string, offsetDays = 0): number | null {
  if (!date) return null;
  const [y, m, d] = date.split('-').map(Number);
  if (!y || !m || !d) return null;
  const secs = Math.floor(new Date(y, m - 1, d + offsetDays).getTime() / 1000);
  return Number.isFinite(secs) ? secs : null;
}

/** 界面态 → 后端筛选参数(空日期为 null;时段需两者齐全)。
 *  导出 Excel 与页面明细共用,保证口径一致。 */
export function toUsageFilter(range: UsageRange): ipc.UsageFilterInput {
  const hasHours = range.hourFrom != null && range.hourTo != null;
  const from = localDaySecs(range.fromDate);
  const to = localDaySecs(range.toDate, 1);
  return {
    // 只选「截止日期」时应覆盖全部历史,而不是被默认 days 窗口截断
    from: from ?? (to != null ? 0 : null),
    to,
    hourFrom: hasHours ? range.hourFrom : null,
    hourTo: hasHours ? range.hourTo : null,
  };
}

export interface UsageData {
  dim: UsageDim;
  days: number;
  range: UsageRange;
  summary: ipc.UsageSummary | null;
  entries: ipc.UsageEntry[];
  hours: ipc.UsageHour[];
  health: Record<string, ipc.UsageGroup[]>;
  drill: string | null;
  recalc: ipc.UsageRecalcReport | null;
  recalcBusy: boolean;
  setDays: (d: number) => void;
  /** 切换维度时自动清除下钻(分类键不可跨维度复用) */
  setDim: (d: UsageDim) => void;
  /** 修改时间筛选时清除下钻(下钻键可能在新区间内不存在) */
  setRange: (r: UsageRange) => void;
  setDrill: (key: string | null) => void;
  runRecalc: () => void;
}

/**
 * @param active 当前是否停留在「用量统计」分区;离开时不发起请求。
 */
export function useUsageData(active: boolean): UsageData {
  const [dim, setDimState] = useState<UsageDim>('model');
  const [days, setDays] = useState(30);
  const [range, setRangeState] = useState<UsageRange>(EMPTY_USAGE_RANGE);
  const [summary, setSummary] = useState<ipc.UsageSummary | null>(null);
  const [entries, setEntries] = useState<ipc.UsageEntry[]>([]);
  const [hours, setHours] = useState<ipc.UsageHour[]>([]);
  const [health, setHealth] = useState<Record<string, ipc.UsageGroup[]>>({});
  const [drill, setDrill] = useState<string | null>(null);
  const [recalc, setRecalc] = useState<ipc.UsageRecalcReport | null>(null);
  const [recalcBusy, setRecalcBusy] = useState(false);

  const setDim = (d: UsageDim) => {
    setDrill(null);
    setDimState(d);
  };

  const setRange = (r: UsageRange) => {
    setDrill(null);
    setRangeState(r);
  };

  useEffect(() => {
    if (!active) return;
    let cancelled = false;
    void (async () => {
      try {
        // 明细与图表同窗口、同维度:下钻条件交给 SQL,避免"图表近 7 天、明细全历史"
        const filter = toUsageFilter(range);
        const [sum, list, hrs] = await Promise.all([
          ipc.usageSummary(dim, days, filter),
          ipc.usageEntries(200, days, drill ? dim : undefined, drill ?? undefined, filter),
          ipc.usageHourly(days, filter),
        ]);
        if (cancelled) return;
        setSummary(sum);
        setEntries(list);
        setHours(hrs);
        const ids = await ipc.listStoredProviderIds();
        const pairs = await Promise.all(
          ids.map(
            async (id) =>
              [id, await ipc.usageKeyHealth(id, days, filter).catch(() => [])] as const,
          ),
        );
        if (!cancelled) setHealth(Object.fromEntries(pairs));
      } catch {
        // 统计失败不影响设置项本身
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [active, dim, days, drill, range]);

  const runRecalc = () => {
    if (recalcBusy) return;
    setRecalcBusy(true);
    ipc
      .usageRecalc(days)
      .then(setRecalc)
      .catch(() => setRecalc(null))
      .finally(() => setRecalcBusy(false));
  };

  return {
    dim,
    days,
    range,
    summary,
    entries,
    hours,
    health,
    drill,
    recalc,
    recalcBusy,
    setDays,
    setDim,
    setRange,
    setDrill,
    runRecalc,
  };
}
