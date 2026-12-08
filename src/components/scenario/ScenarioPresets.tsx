//! R1 场景预设(场景页)—— 应用后写入待办并记住产物要求。

import { useEffect, useState } from 'react';
import { SCENARIOS, findScenario } from '../../lib/scenarios/presets';
import { todoAppend } from '../../lib/ipc/session';
import { DELIVERY_REQUIREMENTS } from '../../lib/devworkbench/deliveryChecklist';
import { useScenarioStore } from '../../stores/scenario';

const LABEL: Record<string, string> = Object.fromEntries(
  DELIVERY_REQUIREMENTS.map((r) => [r.key, r.label]),
);

export function ScenarioPresets({ sessionId }: { sessionId: string }) {
  const selected = useScenarioStore((s) => s.bySession[sessionId]);
  const load = useScenarioStore((s) => s.load);
  const select = useScenarioStore((s) => s.select);
  const clear = useScenarioStore((s) => s.clear);
  const [busy, setBusy] = useState<string | null>(null);
  const [msg, setMsg] = useState<{ ok: boolean; text: string } | null>(null);

  useEffect(() => {
    load(sessionId);
  }, [sessionId, load]);

  const apply = async (id: string) => {
    const preset = findScenario(id);
    if (!preset) return;
    setBusy(id);
    setMsg(null);
    try {
      await todoAppend(
        sessionId,
        preset.todos.map((content) => ({ content, priority: 'medium' })),
      );
      select(sessionId, preset.id);
      setMsg({ ok: true, text: `已应用「${preset.title}」:待办 ${preset.todos.length} 条` });
    } catch (e) {
      setMsg({ ok: false, text: e instanceof Error ? e.message : String(e) });
    } finally {
      setBusy(null);
    }
  };

  const copyKickoff = async (text: string) => {
    try {
      await navigator.clipboard.writeText(text);
      setMsg({ ok: true, text: '开场提示已复制,粘贴到输入框即可' });
    } catch {
      setMsg({ ok: false, text: '复制失败,请手动选择文本' });
    }
  };

  return (
    <div className="dwb-card">
      <div className="dwb-card-head">
        <span className="dwb-card-title">场景预设</span>
        <span className="dwb-chip">{selected ? findScenario(selected)?.title : '未选择'}</span>
        <span className="sp" />
        {selected ? (
          <button type="button" className="btn xs" onClick={() => clear(sessionId)}>
            清除
          </button>
        ) : null}
      </div>

      <ul className="scn-preset-list">
        {SCENARIOS.map((p) => (
          <li key={p.id} className={`scn-preset${selected === p.id ? ' active' : ''}`}>
            <div className="scn-preset-head">
              <span className="scn-preset-title">{p.title}</span>
              <span className="dwb-muted">建议 Agent:{p.agent}</span>
              <span className="sp" />
              <button
                type="button"
                className="btn xs"
                disabled={busy !== null}
                onClick={() => void apply(p.id)}
              >
                {busy === p.id ? '写入中…' : selected === p.id ? '重新应用' : '应用'}
              </button>
            </div>
            <div className="scn-preset-summary">{p.summary}</div>
            <div className="scn-preset-meta">
              待办 {p.todos.length} 条 · 产物:{p.deliverables.map((d) => LABEL[d] ?? d).join(' / ')}
            </div>
            <details className="scn-preset-kickoff">
              <summary>开场提示</summary>
              <p>{p.kickoff}</p>
              <button type="button" className="btn xs" onClick={() => void copyKickoff(p.kickoff)}>
                复制
              </button>
            </details>
          </li>
        ))}
      </ul>

      {msg ? (
        <div className={msg.ok ? 'dwb-ok' : 'dwb-err'} role={msg.ok ? undefined : 'alert'}>
          {msg.text}
        </div>
      ) : null}
    </div>
  );
}
