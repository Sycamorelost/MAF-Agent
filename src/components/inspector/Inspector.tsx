//! 检查器面板:工具流水 / 终端 / 运行 / 计划 / 性能 五个页签。
//! 只作为工作区分屏面板使用(不再有侧边栏形态),宽度与开合由分割树负责。

import { useEffect, useState } from 'react';
import { useWorkspacePath } from '../../lib/useWorkspacePath';
import { useWorkbenchData } from './useWorkbenchData';
import { ToolStreamTab } from './ToolStreamTab';
import { TerminalPanel } from '../terminal/TerminalPanel';
import { DevServerPanel } from '../terminal/DevServerPanel';
import { PerfBudgetPanel } from '../perf/PerfBudgetPanel';
import { PlanPanel } from '../plan/PlanPanel';
import { VerifyCard } from './VerifyCard';
import { RuntimeIssuesCard } from './RuntimeIssuesCard';

type InspTab = 'tools' | 'terminal' | 'run' | 'plan' | 'perf';

const TAB_KEY = 'wbinspector.tab';

export function Inspector({ sessionId }: { sessionId: string }) {
  const data = useWorkbenchData(sessionId);
  const workspacePath = useWorkspacePath(sessionId);
  const [tab, setTab] = useState<InspTab>(() => {
    const saved = localStorage.getItem(TAB_KEY);
    if (saved === 'terminal' || saved === 'run' || saved === 'plan' || saved === 'perf') return saved;
    return 'tools';
  });
  const [enteringTab, setEnteringTab] = useState<InspTab | null>(null);

  useEffect(() => {
    localStorage.setItem(TAB_KEY, tab);
  }, [tab]);

  // 入场动画结束后清标记,下次切到同一页签仍能重播
  useEffect(() => {
    if (!enteringTab) return;
    const timer = setTimeout(() => setEnteringTab(null), 320);
    return () => clearTimeout(timer);
  }, [enteringTab]);

  const selectTab = (next: InspTab) => {
    setEnteringTab(next);
    setTab(next);
  };

  return (
    <aside className="wb-inspector is-embedded" aria-label="检查器">
      <div className="wb-inspector-head">
        <span className="wb-inspector-title">检查器</span>
        <span className="wb-inspector-count">
          {tab === 'tools' ? data.traces.length : ''}
        </span>
      </div>

      <div className="wb-inspector-tabs" role="tablist">
        <button
          type="button"
          role="tab"
          aria-selected={tab === 'tools'}
          className={`wb-inspector-tab${tab === 'tools' ? ' active' : ''}`}
          onClick={() => selectTab('tools')}
        >
          工具流水
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={tab === 'terminal'}
          className={`wb-inspector-tab${tab === 'terminal' ? ' active' : ''}`}
          onClick={() => selectTab('terminal')}
        >
          终端
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={tab === 'run'}
          className={`wb-inspector-tab${tab === 'run' ? ' active' : ''}`}
          onClick={() => selectTab('run')}
        >
          运行
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={tab === 'plan'}
          className={`wb-inspector-tab${tab === 'plan' ? ' active' : ''}`}
          onClick={() => selectTab('plan')}
        >
          计划
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={tab === 'perf'}
          className={`wb-inspector-tab${tab === 'perf' ? ' active' : ''}`}
          onClick={() => selectTab('perf')}
        >
          性能
        </button>
      </div>

      {/* 页签面板保持挂载,切页签只切可见性。
          终端一旦卸载就会销毁 xterm 并重建(要重新回放、重新抢焦点),
          实测在"切页签回来立刻输入"时会出现偶发丢键。 */}
      <div
        className={`wb-inspector-body${enteringTab === 'tools' ? ' tab-enter' : ''}`}
        style={tab === 'tools' ? undefined : { display: 'none' }}
      >
        <ToolStreamTab data={data} />
      </div>
      <div
        className={`wb-inspector-body-term${enteringTab === 'terminal' ? ' tab-enter' : ''}`}
        style={tab === 'terminal' ? undefined : { display: 'none' }}
      >
        <TerminalPanel
          cwd={workspacePath ?? null}
          sessionId={sessionId}
          visible={tab === 'terminal'}
          agentTraces={data.traces}
        />
      </div>
      <div
        className={`wb-inspector-body-term${enteringTab === 'run' ? ' tab-enter' : ''}`}
        style={tab === 'run' ? undefined : { display: 'none' }}
      >
        {/* 运行页 = 开发服务器 + 验证结论:同一页签内上下排列,避免再开一个页签 */}
        <div className="dwb-stack">
          <DevServerPanel cwd={workspacePath ?? null} />
          <VerifyCard root={workspacePath ?? null} />
          <RuntimeIssuesCard />
        </div>
      </div>
      <div
        className={`wb-inspector-body${enteringTab === 'plan' ? ' tab-enter' : ''}`}
        style={tab === 'plan' ? undefined : { display: 'none' }}
      >
        <PlanPanel root={workspacePath ?? null} data={data} />
      </div>
      <div
        className={`wb-inspector-body wb-inspector-body-perf${enteringTab === 'perf' ? ' tab-enter' : ''}`}
        style={tab === 'perf' ? undefined : { display: 'none' }}
      >
        <PerfBudgetPanel />
      </div>
    </aside>
  );
}
