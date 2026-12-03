//! DesignContract 只读卡(计划页)—— 展示页面任务的可验收设计契约。
//!
//! 不在这里编辑契约:契约由 Agent 产出,用户要改就直接对 Agent 说,
//! 避免出现"界面改一份、模型手里一份"的双真源。

import type { DesignContract } from '../../lib/devworkbench/designContract';

const SECTIONS: Array<{ key: keyof Omit<DesignContract, 'goal'>; label: string }> = [
  { key: 'core_actions', label: '核心操作' },
  { key: 'hierarchy', label: '信息层级' },
  { key: 'structure', label: '结构 / 组件' },
  { key: 'states', label: '状态' },
  { key: 'tokens', label: '令牌' },
  { key: 'viewports', label: '视口' },
  { key: 'a11y', label: '可访问性' },
  { key: 'acceptance', label: '验收' },
];

export function DesignContractCard({ contract }: { contract: DesignContract | null }) {
  if (!contract) return null;
  return (
    <div className="dwb-card">
      <div className="dwb-card-head">
        <span className="dwb-card-title">设计契约</span>
        <span className="sp" />
      </div>
      <div className="dwb-contract-body">{contract.goal}</div>
      {SECTIONS.map(({ key, label }) => {
        const items = contract[key];
        if (!items || items.length === 0) return null;
        return (
          <div key={key} className="dwb-contract-section">
            <span className="dwb-contract-label">{label}</span>
            <span className="dwb-contract-body">{items.join(' · ')}</span>
          </div>
        );
      })}
    </div>
  );
}
