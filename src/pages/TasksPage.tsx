import { useCallback, useEffect, useMemo, useState } from 'react';
import { useNavigate, useSearchParams } from 'react-router-dom';
import * as ipc from '../lib/ipc';
import { sessionPath } from '../lib/workbench';
import { TaskCard } from '../components/tasks/TaskCard';
import { TaskCreateForm } from '../components/tasks/TaskCreateForm';
import {
  FILTERS,
  bucketOf,
  compareUpdatedDesc,
  rankOf,
  type TaskBucket,
  type TaskFilter,
} from '../components/tasks/taskModel';
import {
  IconArchive,
  IconChat,
  IconChevronRight,
  IconClock,
  IconPlus,
  IconRefresh,
  IconSearch,
  IconX,
} from '../components/icons';
import '../styles/tasks.css';
import '../styles/tasks-card.css';

/** 对话分组:同一会话的任务归集在一起。 */
interface TaskGroup {
  sessionId: string;
  sessionTitle: string;
  projectName: string | null;
  /** 组内最近更新时间(毫秒;解析失败按 0) */
  latest: number;
  tasks: ipc.BoardTask[];
  counts: Record<TaskBucket, number>;
}

/**
 * 任务中心(/tasks)。
 *
 * 按对话归集的跨会话任务总览:顶部是状态筛选与搜索,下面每个对话一组;
 * 组内按「阻塞/运行中/待开始/暂停/终态」排序,卡片可切阶段与状态,
 * 对话标题和「打开对话」都回到对应会话。尺寸走 --ui-scale,颜色走主题 token。
 */
export default function TasksPage() {
  const nav = useNavigate();
  const [params] = useSearchParams();
  const highlightId = params.get('task') ?? '';
  const [data, setData] = useState<ipc.BoardData | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [filter, setFilter] = useState<TaskFilter>('all');
  const [query, setQuery] = useState('');
  const [creating, setCreating] = useState(false);

  const load = useCallback(async () => {
    try {
      setData(await ipc.taskBoardList());
      setError(null);
    } catch (e) {
      setError(`任务中心加载失败:${e instanceof Error ? e.message : String(e)}`);
    }
  }, []);

  useEffect(() => {
    void load();
    // 轻量轮询:任务状态/阻塞原因由后台写入,页面保持近乎实时且无需事件总线
    const timer = window.setInterval(() => {
      // 页面不可见时跳过,避免后台空转 IPC
      if (!document.hidden) void load();
    }, 15000);
    return () => window.clearInterval(timer);
  }, [load]);

  const patch = async (id: string, p: ipc.TaskPatch) => {
    setBusy(id);
    try {
      await ipc.taskUpdate(id, p);
      await load();
    } catch (e) {
      setError(`更新失败:${e instanceof Error ? e.message : String(e)}`);
    } finally {
      setBusy(null);
    }
  };

  /** 各筛选档计数:基于全量任务,切筛选时数字不跳动。 */
  const totals = useMemo(() => {
    const c: Record<TaskFilter, number> = { all: 0, doing: 0, hold: 0, done: 0 };
    for (const t of data?.tasks ?? []) {
      c.all += 1;
      c[bucketOf(t)] += 1;
    }
    return c;
  }, [data]);

  /** 先按筛选/搜索过滤,再按对话归集并排序。 */
  const groups = useMemo(() => {
    const q = query.trim().toLowerCase();
    const map = new Map<string, TaskGroup>();
    for (const t of data?.tasks ?? []) {
      if (filter !== 'all' && bucketOf(t) !== filter) continue;
      if (q) {
        const hay = `${t.title}\n${t.goal}\n${t.session_title}\n${t.project_name ?? ''}`.toLowerCase();
        if (!hay.includes(q)) continue;
      }
      let g = map.get(t.session_id);
      if (!g) {
        g = {
          sessionId: t.session_id,
          sessionTitle: t.session_title.trim() || '未命名对话',
          projectName: t.project_name,
          latest: Date.parse(t.updated) || 0,
          tasks: [],
          counts: { doing: 0, hold: 0, done: 0 },
        };
        map.set(t.session_id, g);
      }
      g.tasks.push(t);
      g.counts[bucketOf(t)] += 1;
      const ts = Date.parse(t.updated) || 0;
      if (ts > g.latest) g.latest = ts;
    }
    const out = [...map.values()];
    for (const g of out) {
      g.tasks.sort((a, b) => rankOf(a) - rankOf(b) || compareUpdatedDesc(a, b));
    }
    // 有待处理任务的对话排前面,其余按最近更新
    return out.sort(
      (a, b) => (a.counts.hold > 0 ? 0 : 1) - (b.counts.hold > 0 ? 0 : 1) || b.latest - a.latest,
    );
  }, [data, filter, query]);

  return (
    <div className="tasks-page">
      <header className="tc-head">
        <div className="tc-title">
          <h1>任务中心</h1>
          <p>按对话归集目标级任务;阶段开关直接决定该会话可用的工具。</p>
        </div>
        <div className="tc-kpis">
          <span className="tc-kpi">
            <IconArchive size={13} /> 待审批 <b>{data?.pending_approvals ?? 0}</b>
          </span>
          <span className="tc-kpi">
            <IconClock size={13} /> 待决策 <b>{data?.pending_decisions ?? 0}</b>
          </span>
          <button
            type="button"
            className="tc-refresh"
            onClick={() => setCreating(true)}
            title="为既有对话补建一条目标级任务"
          >
            <IconPlus size={13} />
            新建任务
          </button>
          <button
            type="button"
            className="tc-refresh"
            onClick={() => nav('/settings?tab=automation')}
            title="本地自动化计划与运行历史"
          >
            自动化
          </button>
          <button type="button" className="tc-refresh" onClick={() => void load()} title="重新拉取任务中心">
            <IconRefresh size={13} />
            刷新
          </button>
        </div>
      </header>

      <div className="tc-toolbar">
        <div className="tc-tabs" role="tablist" aria-label="按状态筛选任务">
          {FILTERS.map((f) => (
            <button
              key={f.key}
              type="button"
              role="tab"
              aria-selected={filter === f.key}
              className={`tc-tab${filter === f.key ? ' active' : ''}`}
              onClick={() => setFilter(f.key)}
            >
              {f.label}
              <em>{totals[f.key]}</em>
            </button>
          ))}
        </div>
        <div className="tc-search">
          <IconSearch size={13} />
          <input
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="搜索任务 / 对话 / 项目"
            aria-label="搜索任务、对话或项目"
          />
          {query && (
            <button
              type="button"
              className="tc-search-clear"
              onClick={() => setQuery('')}
              aria-label="清空搜索"
            >
              <IconX size={12} />
            </button>
          )}
        </div>
      </div>

      {creating && (
        <TaskCreateForm
          onCancel={() => setCreating(false)}
          onCreated={async () => {
            setCreating(false);
            await load();
          }}
        />
      )}

      {error && (
        <div className="tc-error" role="alert">
          {error}
        </div>
      )}
      {data && data.total > data.tasks.length && filter === 'all' && !query && (
        <div className="tc-trunc" role="status">
          仅显示最近更新的 {data.tasks.length} 条任务(共 {data.total} 条),可用筛选或搜索缩小范围。
        </div>
      )}
      {!data && !error && <div className="tc-empty">加载中…</div>}
      {data && groups.length === 0 && (
        <div className="tc-empty">
          <p>
            {data.tasks.length === 0
              ? '还没有任务。在 Task 模式对话里让助手建立任务后,这里会自动按对话归集。'
              : '没有符合当前筛选的任务。'}
          </p>
          {data.tasks.length > 0 && (
            <button
              type="button"
              className="tc-reset"
              onClick={() => {
                setFilter('all');
                setQuery('');
              }}
            >
              清除筛选
            </button>
          )}
        </div>
      )}
      <div className="tc-groups">
        {groups.map((g) => (
          <section className="tc-group" key={g.sessionId} aria-label={`对话:${g.sessionTitle}`}>
            <div className="tc-group-head">
              <button
                type="button"
                className="tc-group-title"
                title="打开该对话"
                onClick={() => nav(sessionPath(g.sessionId))}
              >
                <IconChat size={13} />
                <span className="tc-group-name">{g.sessionTitle}</span>
                {g.projectName && (
                  <span className="tc-group-project" title={g.projectName}>
                    {g.projectName}
                  </span>
                )}
              </button>
              <div className="tc-group-meta">
                {g.counts.hold > 0 && <span className="tc-pill warn">待处理 {g.counts.hold}</span>}
                {g.counts.doing > 0 && <span className="tc-pill">进行中 {g.counts.doing}</span>}
                {g.counts.done > 0 && <span className="tc-pill done">已完成 {g.counts.done}</span>}
                <button type="button" className="tc-group-open" onClick={() => nav(sessionPath(g.sessionId))}>
                  打开对话
                  <IconChevronRight size={12} />
                </button>
              </div>
            </div>
            <div className="tc-cards">
              {g.tasks.map((t) => (
                <TaskCard
                  key={t.id}
                  task={t}
                  busy={busy === t.id}
                  highlighted={highlightId === t.id}
                  onOpen={() => nav(sessionPath(t.session_id))}
                  onPatch={(p) => void patch(t.id, p)}
                />
              ))}
            </div>
          </section>
        ))}
      </div>
    </div>
  );
}
