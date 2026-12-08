//! R2 结构化大纲(场景页)—— 章节树可编辑/锁定,可关联消息与产物。

import { useEffect, useMemo, useState } from 'react';
import {
  outlineMarkdown,
  outlineNumbering,
  outlineStats,
  type OutlineLevel,
  type OutlineNode,
} from '../../lib/outline';
import { useOutlineStore } from '../../stores/outline';

const EMPTY: OutlineNode[] = [];

export function OutlineCard({
  sessionId,
  lastMessageId,
  artifactPaths,
}: {
  sessionId: string;
  /** 最新助手消息 id,用于"关联最新回复" */
  lastMessageId: number | null;
  artifactPaths: string[];
}) {
  const nodes = useOutlineStore((s) => s.bySession[sessionId] ?? EMPTY);
  const load = useOutlineStore((s) => s.load);
  const add = useOutlineStore((s) => s.add);
  const update = useOutlineStore((s) => s.update);
  const remove = useOutlineStore((s) => s.remove);
  const toggleLock = useOutlineStore((s) => s.toggleLock);
  const move = useOutlineStore((s) => s.move);

  const [title, setTitle] = useState('');
  const [level, setLevel] = useState<OutlineLevel>(1);
  const [editingId, setEditingId] = useState<string | null>(null);
  const [draft, setDraft] = useState<{ title: string; level: OutlineLevel; messageId: string; deliverablePath: string }>({
    title: '',
    level: 1,
    messageId: '',
    deliverablePath: '',
  });
  const [msg, setMsg] = useState<string | null>(null);

  useEffect(() => {
    load(sessionId);
  }, [sessionId, load]);

  const numbering = useMemo(() => outlineNumbering(nodes), [nodes]);
  const stats = useMemo(() => outlineStats(nodes), [nodes]);

  const addNode = () => {
    if (!title.trim()) return;
    add(sessionId, title, level);
    setTitle('');
  };

  const startEdit = (n: OutlineNode) => {
    setEditingId(n.id);
    setDraft({
      title: n.title,
      level: n.level,
      messageId: n.messageId == null ? '' : String(n.messageId),
      deliverablePath: n.deliverablePath ?? '',
    });
  };

  const saveEdit = (n: OutlineNode) => {
    update(sessionId, n.id, {
      title: draft.title,
      level: draft.level,
      messageId: draft.messageId.trim() === '' ? null : Number(draft.messageId),
      deliverablePath: draft.deliverablePath || null,
    });
    setEditingId(null);
  };

  const copy = async () => {
    try {
      await navigator.clipboard.writeText(outlineMarkdown(nodes));
      setMsg('大纲已复制为 Markdown');
    } catch {
      setMsg('复制失败,请手动选择');
    }
  };

  return (
    <div className="dwb-card">
      <div className="dwb-card-head">
        <span className="dwb-card-title">结构化大纲</span>
        <span className="dwb-chip">
          {stats.total} 章 · 锁定 {stats.locked} · 关联 {stats.linked}
        </span>
        <span className="sp" />
        <button type="button" className="btn xs" disabled={nodes.length === 0} onClick={() => void copy()}>
          复制
        </button>
      </div>

      <div className="scn-inline">
        <input
          value={title}
          onChange={(e) => setTitle(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === 'Enter') addNode();
          }}
          placeholder="章节标题"
          aria-label="新章节标题"
        />
        <select
          value={level}
          onChange={(e) => setLevel(Number(e.target.value) as OutlineLevel)}
          aria-label="章节层级"
        >
          <option value={1}>一级</option>
          <option value={2}>二级</option>
          <option value={3}>三级</option>
        </select>
        <button type="button" className="btn xs" disabled={!title.trim()} onClick={addNode}>
          添加
        </button>
      </div>

      {nodes.length === 0 ? (
        <div className="dwb-muted">还没有章节。先加一级标题,再逐层展开;锁定后不可移动或删除。</div>
      ) : (
        <ul className="scn-outline-list">
          {nodes.map((n, i) => (
            <li key={n.id} className="scn-outline-row" style={{ paddingLeft: `calc(${n.level - 1} * var(--space-3))` }}>
              <span className="scn-outline-num">{numbering.get(n.id)}</span>
              {editingId === n.id ? (
                <div className="scn-outline-edit">
                  <input
                    value={draft.title}
                    onChange={(e) => setDraft({ ...draft, title: e.target.value })}
                    aria-label="编辑章节标题"
                  />
                  <select
                    value={draft.level}
                    onChange={(e) => setDraft({ ...draft, level: Number(e.target.value) as OutlineLevel })}
                    aria-label="编辑章节层级"
                  >
                    <option value={1}>一级</option>
                    <option value={2}>二级</option>
                    <option value={3}>三级</option>
                  </select>
                  <input
                    value={draft.messageId}
                    onChange={(e) => setDraft({ ...draft, messageId: e.target.value.replace(/\D/g, '') })}
                    placeholder="消息 id"
                    aria-label="关联消息 id"
                  />
                  <select
                    value={draft.deliverablePath}
                    onChange={(e) => setDraft({ ...draft, deliverablePath: e.target.value })}
                    aria-label="关联产物"
                  >
                    <option value="">不关联产物</option>
                    {artifactPaths.map((p) => (
                      <option key={p} value={p}>
                        {p}
                      </option>
                    ))}
                  </select>
                  <button type="button" className="btn xs primary" onClick={() => saveEdit(n)}>
                    保存
                  </button>
                  <button type="button" className="btn xs" onClick={() => setEditingId(null)}>
                    取消
                  </button>
                </div>
              ) : (
                <>
                  <span className={`scn-outline-title${n.locked ? ' locked' : ''}`} title={n.title}>
                    {n.title}
                  </span>
                  {n.messageId != null ? <span className="dwb-muted">#{n.messageId}</span> : null}
                  {n.deliverablePath ? (
                    <span className="dwb-muted" title={n.deliverablePath}>
                      {n.deliverablePath.split(/[\\/]/).pop()}
                    </span>
                  ) : null}
                  <span className="sp" />
                  <button type="button" className="btn xs" disabled={i === 0} onClick={() => move(sessionId, n.id, -1)}>
                    ↑
                  </button>
                  <button
                    type="button"
                    className="btn xs"
                    disabled={i === nodes.length - 1}
                    onClick={() => move(sessionId, n.id, 1)}
                  >
                    ↓
                  </button>
                  <button type="button" className="btn xs" onClick={() => toggleLock(sessionId, n.id)}>
                    {n.locked ? '解锁' : '锁定'}
                  </button>
                  <button
                    type="button"
                    className="btn xs"
                    disabled={n.locked || lastMessageId == null}
                    onClick={() => update(sessionId, n.id, { messageId: lastMessageId })}
                  >
                    关联回复
                  </button>
                  <button type="button" className="btn xs" disabled={n.locked} onClick={() => startEdit(n)}>
                    改
                  </button>
                  <button type="button" className="btn xs" disabled={n.locked} onClick={() => remove(sessionId, n.id)}>
                    删
                  </button>
                </>
              )}
            </li>
          ))}
        </ul>
      )}

      {msg ? <div className="dwb-muted">{msg}</div> : null}
    </div>
  );
}
