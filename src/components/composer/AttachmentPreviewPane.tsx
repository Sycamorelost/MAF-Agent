import { KIND_LABEL, KindIcon, fmtDate, fmtSize } from '../../pages/attachments/shared';
import { PreviewHost } from '../preview/PreviewHost';
import type { PreviewTarget } from '../../lib/preview/types';
import type { AttachmentEntry } from '../../lib/ipc';

interface Props {
  entry: AttachmentEntry;
}

/**
 * 附件中心导入选择器的右侧预览栏(M2)。
 *
 * 有 asset_id 时走 PreviewHost 统一入口预览;
 * 无 asset_id 时降级显示 extract_note / summary / extracted_text。
 * 摘要/说明区始终展示,供用户快速判断是否要导入。
 */
export default function AttachmentPreviewPane({ entry }: Props) {
  const m = entry.meta;
  const chunks = m.chunk_count ?? 0;
  const reusable = m.kind === 'image' || chunks > 0;

  const target: PreviewTarget | null = m.asset_id
    ? {
        source: 'attachment',
        asset_id: m.asset_id,
        display_name: m.name,
        requested_mode: 'auto',
      }
    : null;

  return (
    <aside className="att-pick-preview" aria-label="附件预览">
      <div className="att-prev-head">
        <span className="att-prev-icon">
          <KindIcon kind={m.kind} />
        </span>
        <div className="att-prev-title" title={m.name}>
          <div className="att-prev-name">{m.name}</div>
          <div className="att-prev-sub">
            {KIND_LABEL[m.kind]} · {fmtSize(m.size)}
            {m.extracted_text && ` · ${m.extracted_text.length} 字`}
          </div>
        </div>
      </div>

      {target ? (
        <div className="att-prev-host-wrap">
          <PreviewHost target={target} level="docked" />
        </div>
      ) : (
        <div className="att-prev-section">
          <div className="att-prev-label">说明</div>
          <p className="att-prev-summary">
            该附件缺少 asset_id,无法统一预览。
            {m.extract_note && `(${m.extract_note})`}
          </p>
        </div>
      )}

      {/* 摘要 / 正文 / 解析说明 —— 无论 PreviewHost 或降级都保留 */}
      {m.summary && (
        <div className="att-prev-section">
          <div className="att-prev-label">摘要</div>
          <p className="att-prev-summary">{m.summary}</p>
        </div>
      )}

      {!m.summary && m.extracted_text && (
        <div className="att-prev-section">
          <div className="att-prev-label">内容预览</div>
          <pre className="att-prev-text">{m.extracted_text.slice(0, 1200)}</pre>
        </div>
      )}

      {!m.summary && !m.extracted_text && m.extract_note && (
        <div className="att-prev-section">
          <div className="att-prev-label">解析说明</div>
          <p className="att-prev-summary">{m.extract_note}</p>
        </div>
      )}

      <dl className="att-prev-fields">
        <dt>来源</dt>
        <dd title={entry.session_title}>{entry.session_title || '未知会话'}</dd>
        <dt>解析</dt>
        <dd>
          {chunks > 0 ? `已入库 ${chunks} 块` : reusable ? '无需解析' : '未解析'}
          {!reusable && <span className="att-prev-warn"> · 无法复用</span>}
        </dd>
        {entry.parse_lang && (
          <>
            <dt>语言</dt>
            <dd>{entry.parse_lang}</dd>
          </>
        )}
        {entry.chunk_target != null && (
          <>
            <dt>分块</dt>
            <dd>{entry.chunk_target} 字符 · 重叠 {entry.chunk_overlap ?? 0}</dd>
          </>
        )}
        {entry.doc_chars != null && (
          <>
            <dt>规模</dt>
            <dd>
              {entry.doc_chars} 字符
              {entry.page_count != null && ` · ${entry.page_count} 页`}
              {entry.section_count != null && ` · ${entry.section_count} 节`}
            </dd>
          </>
        )}
        {entry.parsed_at && (
          <>
            <dt>解析时间</dt>
            <dd>{fmtDate(entry.parsed_at)}</dd>
          </>
        )}
        {entry.retrieval_signal && (
          <>
            <dt>检索信号</dt>
            <dd>{entry.retrieval_signal}</dd>
          </>
        )}
        <dt>入库</dt>
        <dd>{fmtDate(entry.created)}</dd>
      </dl>
    </aside>
  );
}
