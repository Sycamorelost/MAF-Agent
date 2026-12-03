import { useEffect, useMemo, useRef, useState } from 'react';
import * as ipc from '../../lib/ipc';
import type { AttachmentEntry, AttachmentMeta } from '../../lib/ipc';
import { uiConfirm, type ConfirmOptions } from '../confirmService';
import { IconCheck } from '../icons';
import { Dropdown } from '../Dropdown';
import { KIND_FILTERS, KIND_LABEL, KindIcon, fmtDate, fmtSize } from '../../pages/attachments/shared';
import { filterEntries, sessionOptions } from '../../lib/attachments/filter';
import AttachmentPreviewPane from './AttachmentPreviewPane';

interface Props {
  /** 目标会话(当前对话) */
  sessionId: string;
  onClose: () => void;
  onImported: (metas: AttachmentMeta[]) => void;
  onError: (msg: string) => void;
  /** import(默认)= 导入当前会话;doc = 直接打开到工作区阅读面板 */
  mode?: 'import' | 'doc';
  onOpenDoc?: (entry: AttachmentEntry) => void;
}

/** 可作为文件阅读器打开的类型(md / txt) */
const DOC_EXT = /\.(md|markdown|txt|text|log)$/i;

/** 未解析且非图片的附件不能复用解析结果,勾选前直接禁用 */
function unavailable(e: AttachmentEntry): boolean {
  return (
    !e.available || (e.meta.kind !== 'image' && (e.meta.chunk_count ?? 0) === 0 && !!e.meta.extract_note)
  );
}

export type AttachmentImportMode = 'reference' | 'copy';

export function attachmentImportConfirmation(
  chosen: AttachmentEntry[],
  mode: AttachmentImportMode,
): ConfirmOptions {
  const names = chosen.map((e) => `· ${e.meta.name}`).join('\n');
  if (mode === 'copy') {
    return {
      title: '确认复制为独立附件',
      message: `将为以下 ${chosen.length} 个附件创建独立副本：\n${names}\n\n将额外创建 ${chosen.length} 份独立物理副本，原资产保持不变；副本分别占用本会话附件数量与容量配额。已解析的文档会复用现有解析结果，不重新提取。`,
      confirmText: '创建独立副本',
    };
  }
  return {
    title: '确认导入附件',
    message: `将把以下 ${chosen.length} 个附件导入当前会话：\n${names}\n\n只添加资产引用，不复制文件；已解析的文档会复用现有解析结果。`,
    confirmText: '导入',
  };
}

interface ActionsProps {
  count: number;
  busy: boolean;
  onClose: () => void;
  onImport: () => void;
  onCopy: () => void;
}

export function AttachmentPickerActions({ count, busy, onClose, onImport, onCopy }: ActionsProps) {
  return (
    <div className="dialog-foot" style={{ justifyContent: 'flex-end' }}>
      <button type="button" className="btn" onClick={onClose} disabled={busy}>
        取消
      </button>
      <button type="button" className="btn" onClick={onCopy} disabled={busy || count === 0}>
        {busy ? '处理中…' : `复制为独立附件(${count})`}
      </button>
      <button type="button" className="btn primary" onClick={onImport} disabled={busy || count === 0}>
        {busy ? '处理中…' : `导入选中(${count})`}
      </button>
    </div>
  );
}

/** 附件中心选择器:文件对话框式列表 + 会话/类型筛选;单击行预览,勾选才导入。 */
export default function AttachmentCenterPicker({
  sessionId,
  onClose,
  onImported,
  onError,
  mode = 'import',
  onOpenDoc,
}: Props) {
  const docMode = mode === 'doc';
  const [entries, setEntries] = useState<AttachmentEntry[] | null>(null);
  const [query, setQuery] = useState('');
  const [sessionFilter, setSessionFilter] = useState<string>('all');
  const [kindFilter, setKindFilter] = useState<'all' | (typeof KIND_FILTERS)[number]['key']>('all');
  const [picked, setPicked] = useState<Set<string>>(new Set());
  /** 预览栏当前条目(按资产);单击行切换,缺省显示第一条 */
  const [active, setActive] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  // onError 由父组件传入,放进依赖会导致重复拉取,这里用 ref 固定引用
  const onErrorRef = useRef(onError);
  onErrorRef.current = onError;

  useEffect(() => {
    let alive = true;
    ipc
      .listAllAttachments()
      .then((list) => {
        if (alive) setEntries(list);
      })
      .catch((e) => {
        if (!alive) return;
        setEntries([]);
        onErrorRef.current(`加载附件中心失败:${e instanceof Error ? e.message : String(e)}`);
      });
    return () => {
      alive = false;
    };
  }, []);

  /** 后端已按内容资产聚合;这里只过滤不支持导入的类型。 */
  const assets = useMemo(
    () =>
      (entries ?? []).filter(
        (e) => e.meta.kind !== 'other' && (!docMode || DOC_EXT.test(e.meta.name)),
      ),
    [entries, docMode],
  );
  const sessionOpts = useMemo(() => sessionOptions(assets), [assets]);
  const list = useMemo(
    () => filterEntries(assets, { q: query, sessionId: sessionFilter, kind: kindFilter }),
    [assets, query, sessionFilter, kindFilter],
  );

  /** 预览条目:优先保留最近操作项,不在当前列表(筛选后)时回落到第一条 */
  const previewEntry = useMemo(() => {
    if (list.length === 0) return null;
    return list.find((e) => e.asset_id === active) ?? list[0];
  }, [list, active]);

  const toggle = (e: AttachmentEntry) => {
    if (busy || unavailable(e)) return;
    setPicked((prev) => {
      const next = new Set(prev);
      if (next.has(e.asset_id)) next.delete(e.asset_id);
      else next.add(e.asset_id);
      return next;
    });
  };

  /** doc 模式:把文件交给工作区阅读面板(文件已丢失时不可打开) */
  const openEntry = (e: AttachmentEntry) => {
    if (busy || !e.available || !onOpenDoc) return;
    onOpenDoc(e);
  };

  const onImport = async (mode: AttachmentImportMode) => {
    if (busy || picked.size === 0) return;
    // 从完整资产列表取选中项,避免用户勾选后切换筛选导致漏项
    const chosen = assets.filter((e) => picked.has(e.asset_id));
    if (chosen.length === 0) return;
    // 两种操作都必须先确认;独立副本额外说明物理文件和配额成本。
    const ok = await uiConfirm(attachmentImportConfirmation(chosen, mode));
    if (!ok) return;
    setBusy(true);
    const metas: AttachmentMeta[] = [];
    const fails: string[] = [];
    for (const e of chosen) {
      try {
        metas.push(
          await (mode === 'copy'
            ? ipc.copyAttachmentFromCenter(sessionId, e.message_id, e.asset_id)
            : ipc.importAttachmentFromCenter(sessionId, e.message_id, e.asset_id)),
        );
      } catch (err) {
        fails.push(`${e.meta.name}:${err instanceof Error ? err.message : String(err)}`);
      }
    }
    setBusy(false);
    if (fails.length > 0) {
      onError(`部分附件${mode === 'copy' ? '复制' : '导入'}失败：\n${fails.join('\n')}`);
    }
    if (metas.length > 0) {
      onImported(metas);
      onClose();
    }
  };

  const sessionLabel = sessionFilter === 'all'
    ? '全部会话'
    : (sessionOpts.find((s) => s.id === sessionFilter)?.title ?? '全部会话');
  const kindLabel = KIND_FILTERS.find((k) => k.key === kindFilter)?.label ?? '全部';

  return (
    <div className="dialog-mask" onClick={() => !busy && onClose()}>
      <div
        className="dialog att-pick-dialog"
        onClick={(e) => e.stopPropagation()}
        style={{
          width: 'min(calc(1040px * var(--ui-scale)), 94vw)',
          maxHeight: '80vh',
          display: 'flex',
          flexDirection: 'column',
        }}
      >
        <div className="dialog-head">{docMode ? '从附件中心打开' : '从附件中心导入'}</div>
        <div className="att-pick-filters">
          <input
            className="input"
            placeholder="搜索文件名…"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
          />
          <Dropdown
            label={`会话：${sessionLabel}`}
            ariaLabel="按会话筛选"
            minWidth={200}
            items={[
              { key: 'all', label: '全部会话', checked: sessionFilter === 'all' },
              ...sessionOpts.map((s) => ({
                key: s.id,
                label: s.title,
                hint: `${s.count} 个文件`,
                checked: sessionFilter === s.id,
              })),
            ]}
            onSelect={setSessionFilter}
          />
          <Dropdown
            label={`类型：${kindLabel}`}
            ariaLabel="按文件类型筛选"
            minWidth={140}
            items={KIND_FILTERS.filter((k) => k.key !== 'other').map((k) => ({
              key: k.key,
              label: k.label,
              checked: kindFilter === k.key,
            }))}
            onSelect={(key) => setKindFilter(key as typeof kindFilter)}
          />
        </div>
        <div className="dialog-body att-pick-body">
          <div className="att-pick-left">
            {entries === null ? (
              <div className="att-pick-empty">加载中…</div>
            ) : list.length === 0 ? (
              <div className="att-pick-empty">
                {docMode ? '当前筛选下没有可打开的 md / txt 文件' : '当前筛选下没有可导入的文件'}
              </div>
            ) : (
              <div className="att-pick-list" role="table" aria-label={docMode ? '可打开文件' : '可导入文件'}>
                <div className={`att-pick-row is-head${docMode ? ' is-doc' : ''}`} role="row">
                  {!docMode && <span className="att-pick-box" />}
                  <span>名称</span>
                  <span>会话</span>
                  <span>类型</span>
                  <span className="is-num">大小</span>
                  <span>时间</span>
                </div>
                {list.map((e) => {
                  const checked = picked.has(e.asset_id);
                  const disabled = busy || (docMode ? !e.available : unavailable(e));
                  return (
                    <div
                      key={e.asset_id}
                      role="row"
                      tabIndex={0}
                      className={`att-pick-row${docMode ? ' is-doc' : ''} ${checked ? 'on' : ''} ${disabled ? 'off' : ''} ${previewEntry?.asset_id === e.asset_id ? 'is-active' : ''}`}
                      onClick={() => setActive(e.asset_id)}
                      onDoubleClick={() => {
                        if (docMode) openEntry(e);
                      }}
                      onKeyDown={(ev) => {
                        if (ev.key === 'Enter' || ev.key === ' ') {
                          ev.preventDefault();
                          if (docMode && previewEntry) openEntry(previewEntry);
                          else setActive(e.asset_id);
                        }
                      }}
                      aria-disabled={disabled}
                      title={e.meta.summary ?? e.meta.name}
                    >
                      {!docMode && (
                        <button
                          type="button"
                          role="checkbox"
                          aria-checked={checked}
                          aria-label={checked ? '取消选择' : '选择'}
                          className={`att-pick-box ${checked ? 'on' : ''}`}
                          disabled={disabled}
                          onClick={(ev) => {
                            ev.stopPropagation();
                            toggle(e);
                          }}
                        >
                          {checked && <IconCheck size={11} />}
                        </button>
                      )}
                      <span className="att-pick-name">
                        <KindIcon kind={e.meta.kind} size={13} />
                        <span className="t">{e.meta.name}</span>
                        {disabled && <span className="att-pick-bad">{docMode ? '文件丢失' : '不可用'}</span>}
                      </span>
                      <span className="att-pick-session" title={e.session_title}>{e.session_title}</span>
                      <span>{KIND_LABEL[e.meta.kind]}</span>
                      <span className="is-num">{fmtSize(e.meta.size)}</span>
                      <span className="att-pick-time">{fmtDate(e.created)}</span>
                    </div>
                  );
                })}
              </div>
            )}
          </div>
          {previewEntry && <AttachmentPreviewPane entry={previewEntry} />}
        </div>
        {docMode ? (
          <div className="dialog-foot" style={{ justifyContent: 'flex-end' }}>
            <button type="button" className="btn" onClick={onClose}>
              取消
            </button>
            <button
              type="button"
              className="btn primary"
              disabled={!previewEntry || !previewEntry.available}
              onClick={() => previewEntry && openEntry(previewEntry)}
            >
              打开
            </button>
          </div>
        ) : (
          <AttachmentPickerActions
            count={picked.size}
            busy={busy}
            onClose={onClose}
            onImport={() => void onImport('reference')}
            onCopy={() => void onImport('copy')}
          />
        )}
      </div>
    </div>
  );
}
