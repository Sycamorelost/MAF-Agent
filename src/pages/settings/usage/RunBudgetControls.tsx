//! 用量总览内的单次 run 预算编辑与 run_metrics 文件导出。

import { useEffect, useState } from 'react';
import * as ipc from '../../../lib/ipc';
import { clampRunTokenBudget, runCostNanoToYuanInput, runCostYuanToNano } from '../../../lib/runBudget';

export function RunBudgetControls() {
  const [tokens, setTokens] = useState('0');
  const [yuan, setYuan] = useState('0');
  const [busy, setBusy] = useState(false);
  const [message, setMessage] = useState('');

  useEffect(() => {
    ipc
      .getSettings()
      .then((s) => {
        setTokens(String(clampRunTokenBudget(s.run_token_budget ?? 0)));
        setYuan(runCostNanoToYuanInput(s.run_cost_budget_nano ?? 0));
      })
      .catch(() => {});
  }, []);

  const save = async () => {
    setBusy(true);
    setMessage('');
    try {
      const current = await ipc.getSettings();
      const tokenBudget = clampRunTokenBudget(Number(tokens));
      const costBudget = runCostYuanToNano(Number(yuan));
      await ipc.saveSettings({
        ...current,
        run_token_budget: tokenBudget,
        run_cost_budget_nano: costBudget,
      });
      setTokens(String(tokenBudget));
      setYuan(runCostNanoToYuanInput(costBudget));
      setMessage('预算已保存，对下一次生成生效');
    } catch (e) {
      setMessage(`保存失败:${e instanceof Error ? e.message : String(e)}`);
    } finally {
      setBusy(false);
    }
  };

  const exportFile = async (format: 'json' | 'csv') => {
    setBusy(true);
    setMessage('');
    try {
      const pick = await ipc.pickSavePath(
        `导出运行指标(${format.toUpperCase()})`,
        `run-metrics-${new Date().toISOString().slice(0, 10)}.${format}`,
        format.toUpperCase(),
        format,
      );
      if (!pick) return;
      const path = await ipc.exportRunMetrics(format, pick.token, pick.existed);
      setMessage(`已导出:${path}`);
    } catch (e) {
      setMessage(`导出失败:${e instanceof Error ? e.message : String(e)}`);
    } finally {
      setBusy(false);
    }
  };

  return (
    <div style={{ marginTop: 'var(--space-4)' }}>
      <div className="set-row">
        <label className="lbl">单次 Token 预算</label>
        <input
          className="pg-field"
          type="number"
          min={0}
          step={1}
          value={tokens}
          onChange={(e) => setTokens(e.target.value)}
          style={{ maxWidth: 150 }}
        />
        <label className="lbl">单次费用预算</label>
        <input
          className="pg-field"
          type="number"
          min={0}
          step={0.000000001}
          value={yuan}
          onChange={(e) => setYuan(e.target.value)}
          style={{ maxWidth: 150 }}
        />
        <span className="set-hint">元；两项均为 0 = 不限</span>
        <button className="btn btn-xs" disabled={busy} onClick={() => void save()}>
          保存预算
        </button>
      </div>
      <div className="set-hint" style={{ marginTop: 8 }}>
        单次预算跨主对话的模型与工具轮累计，达到上限后停止后续请求和未执行工具；不影响子代理整树预算。
        无定价信息的模型无法准确执行费用上限。
      </div>
      <div className="set-actions" style={{ marginTop: 'var(--space-3)' }}>
        {message && <span className="set-hint">{message}</span>}
        <span className="sp" />
        <span className="set-hint">导出最近 1000 次运行指标</span>
        <button className="btn-ghost" disabled={busy} onClick={() => void exportFile('json')}>
          导出 JSON
        </button>
        <button className="btn-ghost" disabled={busy} onClick={() => void exportFile('csv')}>
          导出 CSV
        </button>
      </div>
    </div>
  );
}
