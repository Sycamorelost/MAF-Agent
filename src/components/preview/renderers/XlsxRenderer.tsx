import { useState } from 'react';

import type { OfficeDoc } from '../../../lib/preview/office';

/** xlsx —— 工作表切换 + 行列表格;行列超限时明确标注。 */
export function XlsxRenderer({ doc }: { doc: Extract<OfficeDoc, { kind: 'xlsx' }> }) {
  const [active, setActive] = useState(0);
  if (doc.sheets.length === 0) {
    return <div className="pv-empty">表格中没有可读取的工作表</div>;
  }
  const sheet = doc.sheets[Math.min(active, doc.sheets.length - 1)];

  return (
    <div className="pv-xlsx">
      {doc.sheets.length > 1 && (
        <div className="pv-sheet-tabs" role="tablist" aria-label="工作表">
          {doc.sheets.map((s, i) => (
            <button
              key={s.name}
              type="button"
              role="tab"
              aria-selected={i === active}
              className={`pv-sheet-tab${i === active ? ' is-active' : ''}`}
              onClick={() => setActive(i)}
            >
              {s.name}
            </button>
          ))}
        </div>
      )}
      <div className="pv-sheet-meta">
        {sheet.name} · {sheet.total_rows} 行 × {sheet.total_cols} 列
        {sheet.truncated && ' · 仅显示前 500 行/50 列'}
      </div>
      <div className="pv-sheet-scroll">
        <table className="pv-xlsx-table">
          <tbody>
            {sheet.rows.map((row, r) => (
              <tr key={r}>
                {row.map((cell, c) => (
                  <td key={c}>{cell}</td>
                ))}
              </tr>
            ))}
          </tbody>
        </table>
      </div>
      {doc.truncated && <div className="pv-truncated">部分工作表超出预览上限</div>}
    </div>
  );
}
