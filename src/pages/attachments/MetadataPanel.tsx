import type { AttachmentEntry } from '../../lib/ipc';
import { IconEye, IconExternalLink, IconPlus, IconRefresh } from '../../components/icons';
import { KIND_LABEL, KindIcon, canRetryExtract, fmtDate, fmtSize } from './shared';

interface Props {
  entry: AttachmentEntry;
  inserting: boolean;
  retrying: boolean;
  onPreview: (e: AttachmentEntry) => void;
  onInsert: (e: AttachmentEntry) => void;
  onLocate: (e: AttachmentEntry) => void;
  onRetry: (e: AttachmentEntry) => void;
}

function Row({ label, value, mono = false, warn = false }: {
  label: string;
  value: string | number | null | undefined;
  mono?: boolean;
  warn?: boolean;
}) {
  return (
    <>
      <dt>{label}</dt>
      <dd className={`${mono ? 'is-mono' : ''}${warn ? ' is-warn' : ''}`} title={String(value ?? '')}>
        {value === null || value === undefined || value === '' ? '—' : value}
      </dd>
    </>
  );
}

/** 右侧解析元数据面板:单击文件后展示,不触发完整预览。 */
export function MetadataPanel({ entry, inserting, retrying, onPreview, onInsert, onLocate, onRetry }: Props) {
  const m = entry.meta;
  const parsed = entry.doc_chars != null;
  const chunks = m.chunk_count ?? 0;
  return (
    <aside className="ac-meta" aria-label="解析元数据">
      <div className="ac-meta-head">
        <span className="ac-meta-icon"><KindIcon kind={m.kind} size={18} /></span>
        <div className="ac-meta-title">
          <div className="ac-meta-name" title={m.name}>{m.name}</div>
          <div className="ac-meta-sub">{KIND_LABEL[m.kind]} · {fmtSize(m.size)}</div>
        </div>
      </div>

      <div className="ac-meta-ops">
        <button type="button" className="ac-op" onClick={() => onPreview(entry)} title="完整预览(也可双击行)">
          <IconEye size={13} /> 完整预览
        </button>
        <button type="button" className="ac-op" disabled={inserting} onClick={() => onInsert(entry)}>
          <IconPlus size={13} /> {inserting ? '插入中…' : '插入当前会话'}
        </button>
        <button type="button" className="ac-op" onClick={() => onLocate(entry)}>
          <IconExternalLink size={13} /> 定位来源
        </button>
        {canRetryExtract(entry) && (
          <button type="button" className="ac-op" disabled={retrying} onClick={() => onRetry(entry)}>
            <IconRefresh size={13} /> {retrying ? '重试中…' : '重试提取'}
          </button>
        )}
      </div>

      <div className="ac-meta-scroll">
        <div className="ac-meta-section">
          <div className="ac-meta-label">基础</div>
          <dl className="ac-kv">
            <Row label="来源会话" value={entry.session_title} />
            <Row label="添加时间" value={fmtDate(entry.created)} />
            <Row label="引用条数" value={entry.reference_count} />
            <Row label="可用" value={entry.available ? '是' : '否(文件丢失)'} warn={!entry.available} />
            <Row label="物理路径" value={m.path} mono />
          </dl>
        </div>

        <div className="ac-meta-section">
          <div className="ac-meta-label">解析</div>
          <dl className="ac-kv">
            <Row label="状态" value={parsed ? '已解析' : chunks > 0 ? `已入库 ${chunks} 块` : '未解析'} />
            <Row label="语言" value={entry.parse_lang} />
            <Row label="分块目标" value={entry.chunk_target == null ? null : `${entry.chunk_target} 字符`} />
            <Row label="分块重叠" value={entry.chunk_overlap == null ? null : `${entry.chunk_overlap} 字符`} />
            <Row label="块数" value={m.chunk_count} />
            <Row label="正文字符" value={entry.doc_chars} />
            <Row label="页数" value={entry.page_count} />
            <Row label="章节数" value={entry.section_count} />
            <Row label="解析时间" value={entry.parsed_at ? fmtDate(entry.parsed_at) : null} />
            <Row label="检索信号" value={entry.retrieval_signal} />
            <Row label="文档 ID" value={m.doc_id} mono />
          </dl>
        </div>

        {m.summary && (
          <div className="ac-meta-section">
            <div className="ac-meta-label">摘要</div>
            <p className="ac-meta-text">{m.summary}</p>
          </div>
        )}

        {m.extract_note && (
          <div className="ac-meta-section">
            <div className="ac-meta-label">解析说明</div>
            <p className="ac-meta-text is-warn">{m.extract_note}</p>
          </div>
        )}
      </div>
    </aside>
  );
}
