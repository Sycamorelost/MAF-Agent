import { useEffect, useState } from 'react';
import { useToolActivityStore, type CommandStatus, type ToolActivity } from '../stores/toolActivity';

const STATUS_LABELS: Record<CommandStatus, string> = {
  preparing: '准备中',
  running: '执行中',
  success: '已完成',
  failed: '失败',
  cancelled: '已取消',
  background: '已转后台',
};
const ARG_KEYS = ['command', 'path', 'query', 'pattern', 'url', 'task'] as const;

/** 从工具参数里取一行最能说明命令内容的文本。 */
function summarize(args: string | null, max = 96): string {
  if (!args) return '';
  let text = args;
  try {
    const value = JSON.parse(args) as Record<string, unknown>;
    for (const key of ARG_KEYS) {
      const selected = value[key];
      if (typeof selected !== 'string' || !selected.trim()) continue;
      let picked = selected.trim();
      if (key === 'command' && Array.isArray(value.args)) {
        const extra = value.args.filter((x): x is string => typeof x === 'string').join(' ');
        if (extra) picked += ` ${extra}`;
      }
      text = picked;
      break;
    }
  } catch {
    // 非 JSON 参数按原文展示。
  }
  text = text.replace(/\s+/g, ' ');
  return text.length > max ? `${text.slice(0, max)}…` : text;
}

/** 只取当前仍在执行的最新一条命令:已结束的命令不进入状态岛。 */
function selectLatestActive(sessionId: string): ToolActivity | null {
  const map = useToolActivityStore.getState().activities[sessionId] ?? {};
  let latest: ToolActivity | null = null;
  for (const item of Object.values(map)) {
    if (item.status !== 'running' && item.status !== 'preparing') continue;
    if (!latest || item.startedAt >= latest.startedAt) latest = item;
  }
  return latest;
}

function CommandStatusIndicator({ status }: { status: CommandStatus }) {
  return (
    <span className={`command-status command-status-${status}`} aria-live="polite">
      <span className="command-status-dot" aria-hidden="true" />
      {STATUS_LABELS[status]}
    </span>
  );
}

/**
 * 状态岛:整个会话只保留一个,始终只显示最新一条正在执行的命令。
 * 命令结束即从岛内移除;新的命令开始后原位刷新,不累积历史卡片。
 */
export default function CommandProgressGroup({ sessionId }: { sessionId: string }) {
  const [current, setCurrent] = useState<ToolActivity | null>(() => selectLatestActive(sessionId));
  useEffect(() => {
    let latest = selectLatestActive(sessionId);
    let timer: number | null = null;
    let lastMap = useToolActivityStore.getState().activities[sessionId];
    setCurrent(latest);
    // 事件高频到达时合并刷新,避免每个工具事件都触发一次重渲染。
    const publish = () => {
      timer = null;
      setCurrent(latest);
    };
    const unsubscribe = useToolActivityStore.subscribe((state) => {
      const nextMap = state.activities[sessionId];
      if (nextMap === lastMap) return;
      lastMap = nextMap;
      latest = selectLatestActive(sessionId);
      if (timer === null) timer = window.setTimeout(publish, 100);
    });
    return () => {
      unsubscribe();
      if (timer !== null) window.clearTimeout(timer);
    };
  }, [sessionId]);

  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    if (!current) return;
    const timer = window.setInterval(() => setNow(Date.now()), 1000);
    return () => window.clearInterval(timer);
  }, [current]);

  if (!current) return null;

  const elapsed = current.elapsedMs ?? now - current.startedAt;
  const line = current.lastLine ?? summarize(current.args);

  return (
    <section className="command-progress-group" aria-label="命令执行进度">
      <div className="tool-island is-active">
        <div className="tool-island-row">
          <CommandStatusIndicator status={current.status} />
          <span className="tool-island-tool">{current.tool}</span>
          {line && <span className="tool-island-now">{line}</span>}
          <span className="tool-island-sp" />
          <span className="command-elapsed">{Math.floor(Math.max(elapsed, 0) / 1000)}s</span>
        </div>
        <div className="command-progress-track" role="progressbar" aria-label="命令正在执行">
          <span />
        </div>
      </div>
    </section>
  );
}
