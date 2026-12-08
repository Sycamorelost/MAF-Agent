import { useMemo } from 'react';
import { diffLines } from '../../lib/diffLines';

interface Props {
  /** 旧版本正文(左) */
  oldText: string;
  /** 当前正文(右) */
  newText: string;
  oldLabel: string;
  newLabel: string;
}

/** 版本对比:左侧旧版本、右侧当前内容,灰阶区分删除/新增。 */
export function VersionDiff({ oldText, newText, oldLabel, newLabel }: Props) {
  const rows = useMemo(() => diffLines(oldText, newText), [oldText, newText]);

  return (
    <div className="mc-diff">
      <div className="mc-diff-head">
        <span>{oldLabel}</span>
        <span>{newLabel}</span>
      </div>
      <div className="mc-diff-body">
        {rows.slice(0, 400).map((row, i) => (
          <div className="mc-diff-row" key={i}>
            <div className={`mc-diff-cell${row.left?.type === 'del' ? ' del' : ''}`}>
              {row.left?.text ?? ''}
            </div>
            <div className={`mc-diff-cell${row.right?.type === 'add' ? ' add' : ''}`}>
              {row.right?.text ?? ''}
            </div>
          </div>
        ))}
      </div>
      {rows.length > 400 && <div className="mc-diff-note">内容较长,仅显示前 400 行对齐结果。</div>}
    </div>
  );
}
