/**
 * P4 设置改版：尚未接入实现的主题分区占位卡。
 *
 * 只列出已规划的能力清单与当前可用的替代入口，避免出现"点了没反应"的空控件。
 * 纯展示：不读 store、不调 ipc。
 */

import { useNavigate } from 'react-router-dom';

export interface PlannedFeaturesCardProps {
  title: string;
  desc: string;
  items: string[];
  /** 可用的替代入口（可选） */
  shortcut?: { label: string; to: string };
}

export function PlannedFeaturesCard({ title, desc, items, shortcut }: PlannedFeaturesCardProps) {
  const nav = useNavigate();
  return (
    <div className="set-card">
      <div className="set-card-h">
        {title}
        <span className="st">规划中</span>
      </div>
      <div className="set-card-b">
        <p className="set-desc">{desc}</p>
        <ul className="set-desc planned-list">
          {items.map((it) => (
            <li key={it}>{it}</li>
          ))}
        </ul>
        {shortcut && (
          <div className="set-actions backup-actions">
            <span className="sp" />
            <button className="btn-ghost" onClick={() => nav(shortcut.to)}>
              {shortcut.label}
            </button>
          </div>
        )}
      </div>
    </div>
  );
}
