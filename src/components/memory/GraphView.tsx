import { useCallback, useEffect, useMemo, useState } from 'react';
import * as ipc from '../../lib/ipc';
import type { MemoryRelation } from '../../lib/ipc';
import { uiConfirm } from '../confirmService';

interface Props {
  scope: 'global' | 'project' | 'session';
  ownerId: string;
}

/** 知识图谱:实体(关系两端)圆环布局 + 关系列表编辑。 */
export function GraphView({ scope, ownerId }: Props) {
  const [relations, setRelations] = useState<MemoryRelation[]>([]);
  const [from, setFrom] = useState('');
  const [to, setTo] = useState('');
  const [type, setType] = useState('related_to');
  const [error, setError] = useState<string | null>(null);

  const load = useCallback(async () => {
    try {
      setRelations(await ipc.memoryRelationsList(scope, ownerId));
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    }
  }, [scope, ownerId]);

  useEffect(() => {
    void load();
  }, [load]);

  const nodes = useMemo(() => {
    const set = new Set<string>();
    for (const r of relations) {
      set.add(r.from_title);
      set.add(r.to_title);
    }
    return [...set];
  }, [relations]);

  const pos = useMemo(() => {
    const map = new Map<string, { x: number; y: number }>();
    const n = Math.max(nodes.length, 1);
    nodes.forEach((name, i) => {
      const angle = (Math.PI * 2 * i) / n - Math.PI / 2;
      map.set(name, { x: 200 + Math.cos(angle) * 140, y: 150 + Math.sin(angle) * 105 });
    });
    return map;
  }, [nodes]);

  const add = async () => {
    if (!from.trim() || !to.trim()) return;
    try {
      await ipc.memoryRelationUpsert({ scope, ownerId, fromTitle: from, toTitle: to, relationType: type });
      setFrom('');
      setTo('');
      await load();
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    }
  };

  const pick = (name: string) => {
    if (!from.trim() || (from.trim() && to.trim())) {
      setFrom(name);
      setTo('');
    } else {
      setTo(name);
    }
  };

  const removeRelation = async (id: number, label: string) => {
    const ok = await uiConfirm({ title: '删除关系', message: `确认删除关系「${label}」?` });
    if (ok) await ipc.memoryRelationDelete(id).then(load);
  };

  return (
    <div className="mc-graph">
      {error && <div className="mc-error">{error}</div>}
      <div className="mc-graph-head">
        <span>{nodes.length} 个实体 · {relations.length} 条关系</span>
        <span className="sp" />
        <span className="mc-graph-hint">点击节点填入端点;连线标签为关系类型</span>
      </div>
      {nodes.length === 0 ? (
        <div className="mc-empty">
          这个作用域还没有关系。可在下方添加,或让 MCP memory_relation_upsert 写入。
        </div>
      ) : (
        <svg viewBox="0 0 400 300" className="mc-graph-svg" role="img" aria-label="记忆关系图">
          {relations.map((r) => {
            const a = pos.get(r.from_title);
            const b = pos.get(r.to_title);
            if (!a || !b) return null;
            return (
              <g key={r.id}>
                <line x1={a.x} y1={a.y} x2={b.x} y2={b.y} stroke="var(--border-strong)" strokeWidth="1" />
                <text x={(a.x + b.x) / 2} y={(a.y + b.y) / 2 - 4} textAnchor="middle" className="mc-graph-edge">
                  {r.relation_type.length > 14 ? `${r.relation_type.slice(0, 14)}…` : r.relation_type}
                </text>
              </g>
            );
          })}
          {nodes.map((name) => {
            const p = pos.get(name);
            if (!p) return null;
            return (
              <g key={name} className="mc-graph-node-g" onClick={() => pick(name)}>
                <title>{name}</title>
                <circle cx={p.x} cy={p.y} r="5" fill="var(--text-1)" />
                <text x={p.x} y={p.y - 10} textAnchor="middle" className="mc-graph-node">
                  {name.length > 12 ? `${name.slice(0, 12)}…` : name}
                </text>
              </g>
            );
          })}
        </svg>
      )}

      <div className="mc-rel-form">
        <input value={from} aria-label="起点实体" placeholder="起点实体" onChange={(e) => setFrom(e.target.value)} />
        <input value={to} aria-label="终点实体" placeholder="终点实体" onChange={(e) => setTo(e.target.value)} />
        <input value={type} aria-label="关系类型" placeholder="关系类型" onChange={(e) => setType(e.target.value)} />
        <button type="button" className="btn ghost" onClick={() => void add()}>添加关系</button>
      </div>

      <div className="mc-rel-list">
        {relations.map((r) => (
          <div key={r.id} className="mc-rel-row">
            <span className="mc-rel-entity" title={r.from_title}>{r.from_title}</span>
            <span className="mc-rel-type">{r.relation_type}</span>
            <span className="mc-rel-entity" title={r.to_title}>{r.to_title}</span>
            <span className="sp" />
            <button
              type="button"
              className="mc-link"
              onClick={() => void removeRelation(r.id, `${r.from_title} ${r.relation_type} ${r.to_title}`)}
            >
              删除
            </button>
          </div>
        ))}
      </div>
    </div>
  );
}
