import { useEffect, useMemo, useState } from 'react';
import * as ipc from '../../lib/ipc';
import { IconPlus, IconX } from '../icons';

/**
 * 「新建任务」内联表单。
 *
 * 任务必须归属一个既有会话(后端契约)。表单先拉出最近会话列表,
 * 默认选中最近更新的一条;用户改选后可输入标题与目标。
 * 提交成功由父组件通过 onCreated 回调刷新任务中心。
 */
export function TaskCreateForm({
  onCancel,
  onCreated,
}: {
  onCancel: () => void;
  onCreated: (task: ipc.Task) => void | Promise<void>;
}) {
  const [sessions, setSessions] = useState<ipc.SessionRow[]>([]);
  const [sessionId, setSessionId] = useState<string>('');
  const [title, setTitle] = useState('');
  const [goal, setGoal] = useState('');
  const [priority, setPriority] = useState<ipc.TaskPriority>('normal');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let alive = true;
    ipc
      .listSessions()
      .then((rows) => {
        if (!alive) return;
        setSessions(rows);
        if (rows.length > 0) setSessionId((cur) => cur || rows[0].id);
      })
      .catch((e) => {
        if (!alive) return;
        setError(`会话列表加载失败:${e instanceof Error ? e.message : String(e)}`);
      });
    return () => {
      alive = false;
    };
  }, []);

  const sessionLabel = useMemo(() => {
    const s = sessions.find((r) => r.id === sessionId);
    return s?.title.trim() || '未命名对话';
  }, [sessions, sessionId]);

  const submit = async () => {
    const t = title.trim();
    if (!t) {
      setError('请填写任务标题');
      return;
    }
    if (!sessionId) {
      setError('请先打开一个对话,或在对话里让助手创建任务。');
      return;
    }
    setBusy(true);
    setError(null);
    try {
      const task = await ipc.taskCreate(sessionId, t, goal.trim(), priority);
      await onCreated(task);
    } catch (e) {
      setError(`创建失败:${e instanceof Error ? e.message : String(e)}`);
    } finally {
      setBusy(false);
    }
  };

  return (
    <section className="tc-create" aria-label="新建任务">
      <header className="tc-create-head">
        <h2>新建任务</h2>
        <button type="button" className="tc-create-close" onClick={onCancel} aria-label="取消新建">
          <IconX size={13} />
        </button>
      </header>
      <div className="tc-create-body">
        <label className="tc-create-field">
          <span className="tc-create-lbl">归属对话</span>
          <select
            value={sessionId}
            onChange={(e) => setSessionId(e.target.value)}
            disabled={busy || sessions.length === 0}
            aria-label="任务归属对话"
          >
            {sessions.map((s) => (
              <option key={s.id} value={s.id}>
                {s.title.trim() || '未命名对话'}
              </option>
            ))}
          </select>
          {sessions.length === 0 && (
            <p className="tc-create-hint">没有可归属的对话,请先打开任意对话或让助手创建任务。</p>
          )}
        </label>
        <label className="tc-create-field">
          <span className="tc-create-lbl">标题</span>
          <input
            value={title}
            onChange={(e) => setTitle(e.target.value)}
            placeholder="一句话说明这次要达成什么"
            aria-label="任务标题"
            disabled={busy}
            maxLength={120}
          />
        </label>
        <label className="tc-create-field">
          <span className="tc-create-lbl">目标(可选)</span>
          <textarea
            value={goal}
            onChange={(e) => setGoal(e.target.value)}
            placeholder="补充背景、验收标准,模型会读取"
            aria-label="任务目标"
            disabled={busy}
            rows={2}
            maxLength={500}
          />
        </label>
        <label className="tc-create-field">
          <span className="tc-create-lbl">优先级</span>
          <select
            value={priority}
            onChange={(e) => setPriority(e.target.value as ipc.TaskPriority)}
            disabled={busy}
            aria-label="任务优先级"
          >
            <option value="low">低</option>
            <option value="normal">中</option>
            <option value="high">高</option>
          </select>
        </label>
      </div>
      {error && (
        <div className="tc-create-error" role="alert">
          {error}
        </div>
      )}
      <footer className="tc-create-actions">
        <button type="button" className="tc-mini" onClick={onCancel} disabled={busy}>
          取消
        </button>
        <button
          type="button"
          className="tc-mini ok"
          onClick={() => void submit()}
          disabled={busy || !title.trim() || !sessionId}
          title={`创建并归属到「${sessionLabel}」`}
        >
          <IconPlus size={12} />
          {busy ? '创建中…' : '创建任务'}
        </button>
      </footer>
    </section>
  );
}
