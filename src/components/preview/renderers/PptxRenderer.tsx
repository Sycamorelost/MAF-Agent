import { useState } from 'react';

import type { OfficeDoc } from '../../../lib/preview/office';

/** pptx —— 每页文本与备注,带简单翻页;不还原版式与动画。 */
export function PptxRenderer({ doc }: { doc: Extract<OfficeDoc, { kind: 'pptx' }> }) {
  const [index, setIndex] = useState(0);
  if (doc.slides.length === 0) {
    return <div className="pv-empty">演示文稿中没有可读取的幻灯片</div>;
  }
  const slide = doc.slides[Math.min(index, doc.slides.length - 1)];

  return (
    <div className="pv-pptx">
      <div className="pv-slide-nav">
        <button
          type="button"
          className="pv-slide-btn"
          disabled={index <= 0}
          onClick={() => setIndex((i) => Math.max(0, i - 1))}
        >
          上一页
        </button>
        <span className="pv-slide-num">
          第 {index + 1} / {doc.slides.length} 页
        </span>
        <button
          type="button"
          className="pv-slide-btn"
          disabled={index >= doc.slides.length - 1}
          onClick={() => setIndex((i) => Math.min(doc.slides.length - 1, i + 1))}
        >
          下一页
        </button>
      </div>
      <div className="pv-slide-body">
        {slide.texts.length === 0 ? (
          <div className="pv-empty">本页没有可提取的文本</div>
        ) : (
          slide.texts.map((t, i) => (
            <p key={i} className="pv-slide-text">{t}</p>
          ))
        )}
        {slide.notes.length > 0 && (
          <div className="pv-slide-notes">
            <span className="pv-slide-notes-label">备注</span>
            {slide.notes.map((n, i) => (
              <p key={i}>{n}</p>
            ))}
          </div>
        )}
      </div>
      {doc.truncated && <div className="pv-truncated">页数超过预览上限,仅显示前 200 页</div>}
    </div>
  );
}
