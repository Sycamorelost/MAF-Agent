import { useEffect, useState } from 'react';
import { useToolActivityStore } from '../stores/toolActivity';

const ARG_KEYS = ['command', 'path', 'query', 'pattern', 'url', 'task'] as const;
const MAX_ARG = 60;

/** 从工具参数 JSON 中提取一行摘要(command 可拼上 args 数组),失败则原样截断。 */
function summarizeArgs(args: string | null): string | null {
  if (!args) return null;
  let text = args.trim();
  try {
    const v = JSON.parse(args) as Record<string, unknown>;
    for (const key of ARG_KEYS) {
      const val = v[key];
      if (typeof val !== 'string' || !val.trim()) continue;
      text = val.trim();
      if (key === 'command' && Array.isArray(v.args)) {
        const extra = v.args.filter((x): x is string => typeof x === 'string' && !!x.trim()).join(' ');
        if (extra) text = `${text} ${extra}`;
      }
      break;
    }
  } catch {
    /* 非 JSON:保留原文,走截断 */
  }
  const oneLine = text.replace(/\s+/g, ' ');
  return oneLine.length > MAX_ARG ? `${oneLine.slice(0, MAX_ARG)}…` : oneLine;
}

/** 工具执行活动条:工具名 + 参数摘要 + 实时输出最后一行 + 已耗时。
 *  数据来自会话级 toolActivity store,工具结束(tool_call_result)后自动消失。 */
export default function ToolActivityBar({ sessionId }: { sessionId: string }) {
  const activity = useToolActivityStore((s) => s.bySession[sessionId]);
  const [now, setNow] = useState(() => Date.now());
  const active = !!activity;

  useEffect(() => {
    if (!active) return;
    const t = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(t);
  }, [active]);

  if (!activity) return null;

  const ms = activity.elapsedMs ?? now - activity.startedAt;
  const elapsed = Math.max(0, Math.floor(ms / 1000));
  const argText = summarizeArgs(activity.args);
  const warn = elapsed >= 120 ? '疑似卡死,建议点停止' : elapsed >= 20 ? '仍在执行,可点停止' : null;

  return (
    <>
      <div className="tool-activity" aria-live="polite">
        <span className="ta-dot" />
        <span className="ta-name">正在执行 {activity.tool}</span>
        {warn && <span className={elapsed >= 120 ? 'ta-warn ta-warn-err' : 'ta-warn'}>{warn}</span>}
        {argText && <span className="ta-arg">{argText}</span>}
        <span className="ta-sp" />
        <span className="ta-time">{elapsed}s</span>
      </div>
      {activity.lastLine && <pre className="ta-out">{activity.lastLine}</pre>}
    </>
  );
}
