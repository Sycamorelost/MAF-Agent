//! R5 里程碑与截止时间(场景页)—— 截止字段由用户给定,状态只做事实判断。

import { useEffect, useMemo, useState } from 'react';
import { dueLabel, dueState, type Milestone } from '../../lib/milestones';
import { useMilestonesStore } from '../../stores/milestones';
import { useDevPlanStore } from '../../stores/devPlan';

const EMPTY: Milestone[] = [];

function localToday(): string {
  const d = new Date();
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
}

export function MilestoneCard({ sessionId }: { sessionId: string }) {
  const list = useMilestonesStore((s) => s.bySession[sessionId] ?? EMPTY);
  const load = useMilestonesStore((s) => s.load);
  const add = useMilestonesStore((s) => s.add);
  const update = useMilestonesStore((s) => s.update);
  const remove = useMilestonesStore((s) => s.remove);
  const toggle = useMilestonesStore((s) => s.toggle);
  const importTasks = useMilestonesStore((s) => s.importTasks);
  const plan = useDevPlanStore((s) => s.plan);

  const [title, setTitle] = useState('');
  const [due, setDue] = useState('');
  const [msg, setMsg] = useState<string | null>(null);
  const today = useMemo(localToday, []);

  useEffect(() => {
    load(sessionId);
  }, [sessionId, load]);

  const overdue = list.filter((m) => dueState(m, today) === 'overdue').length;
  const soon = list.filter((m) => dueState(m, today) === 'soon').length;

  const addOne = () => {
    if (!title.trim()) return;
    add(sessionId, title, due || null);
    setTitle('');
    setDue('');
  };

  const importFromPlan = () => {
    if (!plan) {
      setMsg('当前没有计划可导入');
      return;
    }
    const n = importTasks(sessionId, plan.tasks.map((t) => t.title));
    setMsg(n > 0 ? `已从计划导入 ${n} 个里程碑` : '计划任务都已在里程碑里');
  };

  return (
    <div className="dwb-card">
      <div className="dwb-card-head">
        <span className="dwb-card-title">里程碑</span>
        <span className={`dwb-chip ${overdue > 0 ? 'bad' : soon > 0 ? 'warn' : ''}`}>
          共 {list.length} · 逾期 {overdue} · 临近 {soon}
        </span>
        <span className="sp" />
        <button type="button" className="btn xs" disabled={!plan} onClick={importFromPlan}>
          从计划导入
        </button>
      </div>

      <div className="scn-inline">
        <input
          value={title}
          onChange={(e) => setTitle(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === 'Enter') addOne();
          }}
          placeholder="里程碑(如:完成初稿)"
          aria-label="里程碑标题"
        />
        <input type="date" value={due} onChange={(e) => setDue(e.target.value)} aria-label="截止日期" />
        <button type="button" className="btn xs" disabled={!title.trim()} onClick={addOne}>
          添加
        </button>
      </div>

      {list.length === 0 ? (
        <div className="dwb-muted">还没有里程碑。可以直接添加,或从已批准的计划导入任务标题。</div>
      ) : (
        <ul className="scn-milestone-list">
          {list.map((m) => {
            const state = dueState(m, today);
            return (
              <li key={m.id} className={`scn-milestone-row ${state}`}>
                <input
                  type="checkbox"
                  checked={m.done}
                  onChange={() => toggle(sessionId, m.id)}
                  aria-label={`完成 ${m.title}`}
                />
                <span className="scn-milestone-title" title={m.title}>
                  {m.title}
                </span>
                <input
                  type="date"
                  value={m.due ?? ''}
                  onChange={(e) => update(sessionId, m.id, { due: e.target.value || null })}
                  aria-label={`截止日期 ${m.title}`}
                />
                <span className={`scn-milestone-due ${state}`}>{dueLabel(m, today)}</span>
                <button type="button" className="btn xs" onClick={() => remove(sessionId, m.id)}>
                  删
                </button>
              </li>
            );
          })}
        </ul>
      )}
      {msg ? <div className="dwb-muted">{msg}</div> : null}
    </div>
  );
}
