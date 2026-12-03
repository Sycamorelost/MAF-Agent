//! 用量统计 · 最近请求明细(从 UsageView 原样拆出,零行为变更)。

import { Fragment, useState } from 'react';
import * as ipc from '../../../lib/ipc';
import { toUsageFilter, type UsageData } from '../useUsageData';
import { fmtClock, fmtCostNano, fmtNum, snapshotLines } from './format';

const STATUS_LABEL: Record<string, string> = {
  success: '成功',
  failed: '失败',
  rate_limited: '限流',
};

const KIND_LABEL: Record<string, string> = {
  stream: '流中断',
  auth: '鉴权失败',
  server: '服务端错误',
  network: '网络错误',
  bad_request: '请求错误',
  rate_limited: '限流',
  not_supported: '不支持',
  parse: '解析失败',
  other: '其他',
};

/** 缓存语义标记:同一 cached 数值在包含式 / 排他式下含义不同,必须标出来。 */
const CACHE_MODE_LABEL: Record<string, string> = {
  openai_inclusive: '包含式',
  anthropic_exclusive: '排他式',
  unknown: '未知',
  legacy: '旧口径',
};

export function UsageEntries({ data }: { data: UsageData }) {
  const [openRow, setOpenRow] = useState<number | null>(null);
  const [busy, setBusy] = useState(false);
  const [msg, setMsg] = useState('');
  const groups = data.summary?.groups ?? [];
  const drillLabel = data.drill ? groups.find((g) => g.key === data.drill)?.name ?? data.drill : null;

  /** 导出当前筛选范围内的全部明细(后端不限条数,表头/列宽/数字格式已固化)。 */
  const exportXlsx = async () => {
    if (busy) return;
    setBusy(true);
    setMsg('');
    try {
      const day = new Date();
      const stamp = `${day.getFullYear()}${String(day.getMonth() + 1).padStart(2, '0')}${String(day.getDate()).padStart(2, '0')}`;
      const pick = await ipc.pickSavePath(
        '导出用量明细(Excel)',
        `usage-${stamp}.xlsx`,
        'Excel 工作簿',
        'xlsx',
      );
      if (!pick) return;
      const res = await ipc.exportUsageEntriesXlsx({
        days: data.days,
        dimension: data.drill ? data.dim : undefined,
        key: data.drill ?? undefined,
        filter: toUsageFilter(data.range),
        token: pick.token,
        overwrite: pick.existed,
      });
      setMsg(`已导出 ${res.rows} 条:${res.path}`);
    } catch (e) {
      setMsg(`导出失败:${e instanceof Error ? e.message : String(e)}`);
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="set-card">
      <div className="set-card-h">
        最近请求明细
        <span className="sp" />
        {drillLabel && (
          <span className="usage-drill">
            已下钻:{drillLabel}
            <button onClick={() => data.setDrill(null)}>清除</button>
          </span>
        )}
        <button className="btn-ghost btn-xs" disabled={busy} onClick={() => void exportXlsx()}>
          {busy ? '导出中…' : '导出 Excel'}
        </button>
      </div>
      <div className="set-card-b" style={{ padding: 0 }}>
        {msg && <div className="set-hint usage-export-msg">{msg}</div>}
        <div className="usage-scroll">
          <table className="usage-table">
            <thead>
              <tr>
                <th>时间</th>
                <th>模型</th>
                <th>助手</th>
                <th>槽位</th>
                <th>Key</th>
                <th>状态</th>
                <th>Token</th>
                <th>命中</th>
                <th>未命中</th>
                <th>缓存写入</th>
                <th>成本</th>
                <th>首字</th>
              </tr>
            </thead>
            <tbody>
              {data.entries.map((e) => (
                <Fragment key={e.id}>
                  <tr
                    onClick={() => setOpenRow((id) => (id === e.id ? null : e.id))}
                    title="点击查看当次计价快照"
                    style={{ cursor: 'pointer' }}
                  >
                    <td className="mono">{fmtClock(e.created_at)}</td>
                    <td>{e.model_id}</td>
                    <td>{e.agent_name ?? '—'}</td>
                    <td className="mono">
                      #{e.slot_id}
                      {e.slot_label ? ` ${e.slot_label}` : ''}
                    </td>
                    <td className="mono">{e.key_masked ?? '—'}</td>
                    <td
                      className={
                        e.status === 'success'
                          ? 'st-ok'
                          : e.status === 'rate_limited'
                            ? 'st-rl'
                            : 'st-fail'
                      }
                    >
                      {STATUS_LABEL[e.status] ?? e.status}
                      {e.error_kind ? ` · ${KIND_LABEL[e.error_kind] ?? e.error_kind}` : ''}
                    </td>
                    <td className="mono">{e.total_tokens != null ? fmtNum(e.total_tokens) : '—'}</td>
                    <td className="mono">
                      {e.cached_tokens != null ? fmtNum(e.cached_tokens) : '未知'}
                      {e.cache_mode && (
                        <span className="set-hint"> {CACHE_MODE_LABEL[e.cache_mode] ?? e.cache_mode}</span>
                      )}
                    </td>
                    <td className="mono">
                      {e.uncached_input_tokens != null ? fmtNum(e.uncached_input_tokens) : '未知'}
                    </td>
                    <td className="mono">
                      {e.cache_write_tokens != null ? fmtNum(e.cache_write_tokens) : '—'}
                    </td>
                    <td className="mono">
                      {fmtCostNano(e.cost_nano)}
                      {e.cost_source === 'unpriced' && <span className="set-hint"> 未计价</span>}
                    </td>
                    <td className="mono">{e.first_token_ms != null ? `${e.first_token_ms}ms` : '—'}</td>
                  </tr>
                  {openRow === e.id && (
                    <tr>
                      <td colSpan={12}>
                        <div className="set-hint">
                          {e.cost_source ? `来源:${e.cost_source} · ` : ''}
                          {e.pricing_snapshot ? (
                            snapshotLines(e.pricing_snapshot).map((line) => <div key={line}>{line}</div>)
                          ) : (
                            <div>无计价快照(厂商未提供价格或未匹配到模型卡)。</div>
                          )}
                        </div>
                      </td>
                    </tr>
                  )}
                </Fragment>
              ))}
              {data.entries.length === 0 && (
                <tr>
                  <td colSpan={12}>暂无记录</td>
                </tr>
              )}
            </tbody>
          </table>
        </div>
      </div>
    </div>
  );
}
