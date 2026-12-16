//! 检查器面板:工具流水 / 终端 / 运行 / 计划 / 场景 / 性能 / 评审 / Git 页签。
//! 只作为工作区分屏面板使用(不再有侧边栏形态),宽度与开合由分割树负责。

import { useEffect, useMemo, useState } from 'react';
import { useWorkspacePath } from '../../lib/useWorkspacePath';
import { useWorkbenchData } from './useWorkbenchData';
import { ToolStreamTab } from './ToolStreamTab';
import { TerminalPanel } from '../terminal/TerminalPanel';
import { DevServerPanel } from '../terminal/DevServerPanel';
import { PerfBudgetPanel } from '../perf/PerfBudgetPanel';
import { PlanPanel } from '../plan/PlanPanel';
import { VerifyCard } from './VerifyCard';
import { DeliveryCard } from './DeliveryCard';
import { RuntimeIssuesCard } from './RuntimeIssuesCard';
import { ScenarioPresets } from '../scenario/ScenarioPresets';
import { OutlineCard } from '../scenario/OutlineCard';
import { EvidenceCard } from '../scenario/EvidenceCard';
import { MilestoneCard } from '../scenario/MilestoneCard';
import { ReviewCard } from './ReviewCard';
import { GitPanel } from './GitPanel';

type InspTab = 'tools' | 'terminal' | 'run' | 'plan' | 'scenario' | 'perf' | 'review' | 'git';

const TAB_KEY = 'wbinspector.tab';

export function Inspector({ sessionId }: { sessionId: string }) {
  const data = useWorkbenchData(sessionId);
  const workspacePath = useWorkspacePath(sessionId);
  const [tab, setTab] = useState<InspTab>(() => {
    const saved = localStorage.getItem(TAB_KEY);
    if (
      saved === 'terminal' ||
      saved === 'run' ||
      saved === 'plan' ||
      saved === 'scenario' ||
      saved === 'perf' ||
      saved === 'review' ||
      saved === 'git'
    ) {
      return saved;
    }
    return 'tools';
  });
  const [enteringTab, setEnteringTab] = useState<InspTab | null>(null);

  // R2/R3:场景页需要最新回复正文与其消息 id(只读聚合,不复制消息)
  const latestReply = useMemo(() => {
    if (data.streaming.trim()) return data.streaming;
    for (let i = data.messages.length - 1; i >= 0; i--) {
      const m = data.messages[i];
      if (m.role === 'assistant' && m.content.trim()) return m.content;
    }
    return '';
  }, [data.streaming, data.messages]);
  const lastAssistantId = useMemo(() => {
    for (let i = data.messages.length - 1; i >= 0; i--) {
      if (data.messages[i].role === 'assistant' && data.messages[i].content.trim()) {
        return data.messages[i].id;
      }
    }
    return null;
  }, [data.messages]);
  const artifactPaths = useMemo(
    () => [...new Set(data.artifacts.map((a) => a.path))].slice(0, 50),
    [data.artifacts],
  );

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
        <span className="wb-inspector-count">{tab === 'tools' ? data.traces.length : ''}</span>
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
          aria-selected={tab === 'scenario'}
          className={`wb-inspector-tab${tab === 'scenario' ? ' active' : ''}`}
          onClick={() => selectTab('scenario')}
        >
          场景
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
        <button
          type="button"
          role="tab"
          aria-selected={tab === 'review'}
          className={`wb-inspector-tab${tab === 'review' ? ' active' : ''}`}
          onClick={() => selectTab('review')}
        >
          评审
        </button>
        <button
          type="button"
          role="tab"
          aria-selected={tab === 'git'}
          className={`wb-inspector-tab${tab === 'git' ? ' active' : ''}`}
          onClick={() => selectTab('git')}
        >
          Git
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
          <VerifyCard root={workspacePath ?? null} sessionId={sessionId} />
          <DeliveryCard sessionId={sessionId} />
          <RuntimeIssuesCard />
        </div>
      </div>
      <div
        className={`wb-inspector-body${enteringTab === 'plan' ? ' tab-enter' : ''}`}
        style={tab === 'plan' ? undefined : { display: 'none' }}
      >
        <PlanPanel root={workspacePath ?? null} data={data} sessionId={sessionId} />
      </div>
      <div
        className={`wb-inspector-body${enteringTab === 'scenario' ? ' tab-enter' : ''}`}
        style={tab === 'scenario' ? undefined : { display: 'none' }}
      >
        <div className="dwb-stack">
          <ScenarioPresets sessionId={sessionId} />
          <OutlineCard sessionId={sessionId} lastMessageId={lastAssistantId} artifactPaths={artifactPaths} />
          <EvidenceCard sessionId={sessionId} latestReply={latestReply} />
          <MilestoneCard sessionId={sessionId} />
        </div>
      </div>
      <div
        className={`wb-inspector-body wb-inspector-body-perf${enteringTab === 'perf' ? ' tab-enter' : ''}`}
        style={tab === 'perf' ? undefined : { display: 'none' }}
      >
        <PerfBudgetPanel />
      </div>
      <div
        className={`wb-inspector-body${enteringTab === 'review' ? ' tab-enter' : ''}`}
        style={tab === 'review' ? undefined : { display: 'none' }}
      >
        {/* N4:变更 / 风险 / 证据(检查点 + 静态扫描 + 工具日志) */}
        <ReviewCard sessionId={sessionId} />
      </div>
      <div
        className={`wb-inspector-body${enteringTab === 'git' ? ' tab-enter' : ''}`}
        style={tab === 'git' ? undefined : { display: 'none' }}
      >
        {/* D-03:本地 Git 状态 / 差异 / 暂存 / 提交 / 分支 / stash / blame */}
        <GitPanel sessionId={sessionId} visible={tab === 'git'} />
      </div>
    </aside>
  );
}
