import type { OfficeDoc } from '../../../lib/preview/office';

/** docx —— 段落与表格的结构化渲染,不还原字体/版式。 */
export function DocxRenderer({ doc }: { doc: Extract<OfficeDoc, { kind: 'docx' }> }) {
  if (doc.blocks.length === 0) {
    return <div className="pv-empty">文档中没有可读取的正文</div>;
  }
  return (
    <div className="pv-docx">
      {doc.blocks.map((block, i) =>
        block.type === 'paragraph' ? (
          <p key={i} className="pv-docx-p">{block.text}</p>
        ) : (
          <table key={i} className="pv-docx-table">
            <tbody>
              {block.rows.map((row, r) => (
                <tr key={r}>
                  {row.map((cell, c) => (
                    <td key={c}>{cell}</td>
                  ))}
                </tr>
              ))}
            </tbody>
          </table>
        ),
      )}
      {doc.truncated && <div className="pv-truncated">内容过长,已截断显示</div>}
    </div>
  );
}
