import { Fragment } from 'react';

import type { ScopeGroups, SessionOption } from '../../lib/attachments/filter';

interface Props {
  groups: ScopeGroups;
  total: number;
  value: string;
  onChange: (sessionId: string) => void;
}

/** 附件中心左侧「会话范围」:全部 / 项目分组 / 普通会话(带文件数)。 */
export function SessionScope({ groups, total, value, onChange }: Props) {
  const item = (o: SessionOption, sub: boolean) => (
    <button
      key={o.id}
      type="button"
      className={`ac-scope-item${sub ? ' is-sub' : ''}${value === o.id ? ' is-on' : ''}`}
      title={o.title}
      onClick={() => onChange(o.id)}
    >
      <span className="ac-scope-title">{o.title}</span>
      <span className="ac-scope-count">{o.count}</span>
    </button>
  );

  return (
    <aside className="ac-scope" aria-label="按会话筛选">
      <button
        type="button"
        className={`ac-scope-item${value === 'all' ? ' is-on' : ''}`}
        onClick={() => onChange('all')}
      >
        <span className="ac-scope-title">全部文件</span>
        <span className="ac-scope-count">{total}</span>
      </button>
      {groups.projectGroups.length > 0 && (
        <>
          <div className="ac-scope-sec">项目</div>
          {groups.projectGroups.map((g) => (
            <Fragment key={g.id}>
              <div className="ac-scope-group" title={g.name}>
                {g.name}
              </div>
              {g.items.map((o) => item(o, true))}
            </Fragment>
          ))}
        </>
      )}
      {groups.loose.length > 0 && (
        <>
          <div className="ac-scope-sec">会话</div>
          {groups.loose.map((o) => item(o, false))}
        </>
      )}
    </aside>
  );
}
