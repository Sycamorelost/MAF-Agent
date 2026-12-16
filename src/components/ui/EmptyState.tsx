import type { ReactNode } from 'react';

export interface EmptyStateProps {
  title: string;
  desc?: string;
  icon?: ReactNode;
  action?: ReactNode;
}

/** 空态：图标 + 标题 + 说明 + 可选操作。纯展示，不读 store、不调 ipc。 */
export function EmptyState({ title, desc, icon, action }: EmptyStateProps) {
  return (
    <div className="ui-empty" role="status">
      {icon ? <div className="ui-empty-icon">{icon}</div> : null}
      <div className="ui-empty-title">{title}</div>
      {desc ? <p className="ui-empty-desc">{desc}</p> : null}
      {action ? <div className="ui-empty-action">{action}</div> : null}
    </div>
  );
}
