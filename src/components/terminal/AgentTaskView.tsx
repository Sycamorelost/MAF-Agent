//! Agent 任务只读视图(§7.1 双通道信任模型)。
//!
//! 与用户 PTY 终端的区别:
//! - 数据源是已发生的工具轨迹(shell_exec / test_run),不是交互式 PTY
//! - 不接收键盘输入,不调用 terminal_input,也不会抢焦点
//! - 输出有界(每条命令只保留尾部),避免把超长日志塞进 DOM

import { useMemo, useState } from 'react';
import { IconChevronRight } from '../icons';
import type { SessionTrace } from '../../lib/toolTrace';
import { actionLabel } from '../../lib/toolTrace';

/** 参与只读展示的工具:都是 Agent 侧的命令执行通道。 */
const CMD_TOOLS = new Set(['shell_exec', 'test_run', 'shell_whitelist_exec', 'terminal_command']);
/** 每条命令保留的输出字符上限 */
const OUTPUT_CAP = 4000;
/** 最多展示的最近命令数 */
const MAX_ROWS = 20;

interface Row {
  key: string;
  title: string;
  command: string;
  ok: boolean;
  output: string;
}

/** 本会话是否已有 Agent 命令记录(决定是否显示只读标签)。 */
export function hasAgentCommands(traces: SessionTrace[]): boolean {
  return traces.some((t) => CMD_TOOLS.has(t.trace.tool));
}

export function AgentTaskView({ traces }: { traces: SessionTrace[] }) {
  const [expanded, setExpanded] = useState<ReadonlySet<string>>(() => new Set());
  const rows = useMemo<Row[]>(() => {
    const picked: Row[] = [];
    for (const t of traces) {
      if (!CMD_TOOLS.has(t.trace.tool)) continue;
      const command = (t.trace.args ?? '').trim();
      const content = t.trace.content ?? '';
      picked.push({
        key: `${t.messageId}-${picked.length}`,
        title: actionLabel(t.trace.tool),
        command: command || '(未提供参数)',
        ok: t.trace.ok,
        output:
          content.length > OUTPUT_CAP ? `…(已截断)\n${content.slice(-OUTPUT_CAP)}` : content,
      });
    }
    return picked.slice(-MAX_ROWS);
  }, [traces]);

  if (rows.length === 0) {
    return (
      <div className="term-empty">
        Agent 尚未在本会话执行命令。Agent 的命令会以只读记录出现在这里,不能在此输入。
      </div>
    );
  }

  return (
    <div className="term-agent">
      <div className="term-agent-note">
        只读 · 来自 Agent 工具记录(不是交互终端,此处不能输入命令)
      </div>
      {rows.map((r) => {
        const open = expanded.has(r.key);
        return (
          <div key={r.key} className={`term-agent-row${r.ok ? '' : ' err'}`}>
            <button
              type="button"
              className="term-agent-head"
              aria-expanded={open}
              aria-label={`${open ? '收起' : '展开'}命令：${r.command}`}
              onClick={() => {
                setExpanded((prev) => {
                  const next = new Set(prev);
                  if (next.has(r.key)) next.delete(r.key);
                  else next.add(r.key);
                  return next;
                });
              }}
            >
              <IconChevronRight size={12} className={`term-agent-caret${open ? ' open' : ''}`} />
              <span className="term-agent-tool">{r.title}</span>
              <span className="term-agent-cmd" title={r.command}>
                $ {r.command}
              </span>
              <span className={`term-agent-state${r.ok ? ' ok' : ' err'}`}>
                {r.ok ? '成功' : '失败'}
              </span>
            </button>
            {open && r.output ? <pre className="term-agent-out">{r.output}</pre> : null}
          </div>
        );
      })}
    </div>
  );
}
