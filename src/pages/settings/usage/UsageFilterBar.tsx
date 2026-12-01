//! 用量统计 · 时间筛选条(日期区间 + 本地时段,半开区间)。

import { useEffect, useState } from 'react';
import type { UsageData, UsageRange } from '../useUsageData';

const HOURS = Array.from({ length: 24 }, (_, i) => i);
const EMPTY: UsageRange = { fromDate: '', toDate: '', hourFrom: null, hourTo: null };

/** 当前生效范围的提示文案。 */
function rangeText(r: UsageRange): string {
  let text = '全部时间';
  if (r.fromDate && r.toDate) text = `${r.fromDate} ~ ${r.toDate}`;
  else if (r.fromDate) text = `${r.fromDate} 起`;
  else if (r.toDate) text = `截至 ${r.toDate}`;
  if (r.hourFrom != null && r.hourTo != null) text += ` · ${r.hourFrom}–${r.hourTo} 时`;
  return text;
}

export function UsageFilterBar({ data }: { data: UsageData }) {
  const [fromDate, setFromDate] = useState(data.range.fromDate);
  const [toDate, setToDate] = useState(data.range.toDate);
  const [hourFrom, setHourFrom] = useState(data.range.hourFrom ?? 0);
  const [hourTo, setHourTo] = useState(data.range.hourTo ?? 23);
  const [withHours, setWithHours] = useState(data.range.hourFrom != null);

  // 总览的「今天 / 昨天 / 近 N 天」快捷选择也会改 range:同步回输入框,避免显示与生效不一致
  useEffect(() => {
    setFromDate(data.range.fromDate);
    setToDate(data.range.toDate);
    setWithHours(data.range.hourFrom != null);
    if (data.range.hourFrom != null) setHourFrom(data.range.hourFrom);
    if (data.range.hourTo != null) setHourTo(data.range.hourTo);
  }, [data.range]);

  const apply = () => {
    data.setRange({
      fromDate,
      toDate,
      hourFrom: withHours ? hourFrom : null,
      hourTo: withHours ? hourTo : null,
    });
  };

  const clear = () => {
    setFromDate('');
    setToDate('');
    setHourFrom(0);
    setHourTo(23);
    setWithHours(false);
    data.setRange(EMPTY);
  };

  return (
    <div className="set-card">
      <div className="set-card-h">
        时间筛选
        <span className="sp" />
        <span className="set-hint">生效:{rangeText(data.range)}</span>
      </div>
      <div className="set-card-b">
        <div className="usage-filter">
          <label className="usage-filter-fld">
            起始日期
            <input type="date" value={fromDate} onChange={(e) => setFromDate(e.target.value)} />
          </label>
          <label className="usage-filter-fld">
            截止日期
            <input type="date" value={toDate} onChange={(e) => setToDate(e.target.value)} />
          </label>
          <label className="usage-filter-fld">
            时段起
            <select
              value={hourFrom}
              disabled={!withHours}
              onChange={(e) => setHourFrom(Number(e.target.value))}
            >
              {HOURS.map((h) => (
                <option key={h} value={h}>
                  {h} 时
                </option>
              ))}
            </select>
          </label>
          <label className="usage-filter-fld">
            时段止
            <select value={hourTo} disabled={!withHours} onChange={(e) => setHourTo(Number(e.target.value))}>
              {HOURS.map((h) => (
                <option key={h} value={h}>
                  {h} 时
                </option>
              ))}
            </select>
          </label>
          <label className="usage-filter-chk">
            <input type="checkbox" checked={withHours} onChange={(e) => setWithHours(e.target.checked)} />
            按时段(本地时区)
          </label>
          <div className="set-actions">
            <button className="btn" onClick={apply}>
              应用
            </button>
            <button className="btn-ghost" onClick={clear}>
              清除
            </button>
          </div>
        </div>
        <div className="set-hint" style={{ marginTop: 8 }}>
          日期按本地自然日选取,截止日含当天;时段按本地小时过滤,未勾选则不限时段。
        </div>
      </div>
    </div>
  );
}
