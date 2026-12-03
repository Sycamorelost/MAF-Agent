/**
 * 附件管理中心(/attachments,迭代 F7 / F7.1)。
 * 数据源:list_all_attachments 聚合全部历史消息附件(联表会话标题),按会话分组展示。
 * 操作:预览、插入当前会话、定位来源消息、删除、失败重试、批量清理;
 *       按会话展示配额用量;拒绝原因落盘后可在此查看与清空。
 */

import { useEffect, useMemo, useState } from 'react';
import { useNavigate } from 'react-router-dom';
import {
  deleteAttachment,
  importAttachmentFromCenter,
  listProjects,
  retryAttachmentExtract,
  type AttachmentEntry,
  type ProjectRow,
} from '../lib/ipc';
import { uiConfirm } from '../components/confirmService';
import { useSessionsStore } from '../stores/sessions';
import { useAttachmentInsertStore } from '../stores/attachmentInsert';
import { sessionPath } from '../lib/workbench';
import { sessionOpenPath } from '../lib/workspace/openSession';
import { IconAttach, IconSearch } from '../components/icons';
import { AttachmentsHeader } from './attachments/AttachmentsHeader';
import { AttachmentGroups } from './attachments/AttachmentGroups';
import { SessionScope } from './attachments/SessionScope';
import { FileTable } from './attachments/FileTable';
import { MetadataPanel } from './attachments/MetadataPanel';
import { filterEntries, scopeGroups, sessionOptions, sortEntries, type SortDir, type SortKey } from '../lib/attachments/filter';
import { RejectLogModal } from './attachments/RejectLogModal';
import { ConfirmBatchModal, AttachmentPreviewModal } from './attachments/AttachmentModals';
import { useAttachmentsData } from './attachments/useAttachmentsData';
import { useAttachmentBatch } from './attachments/useAttachmentBatch';
import { delKey, type Kind } from './attachments/shared';
import type { PreviewTarget } from '../lib/preview/types';

export default function AttachmentsPage() {
  const nav = useNavigate();
  const sessions = useSessionsStore((s) => s.sessions);
  const archived = useSessionsStore((s) => s.archived);
  const setActiveBranch = useSessionsStore((s) => s.setActiveBranch);
  const enqueue = useAttachmentInsertStore((s) => s.enqueue);

  const [q, setQ] = useState('');
  const [kind, setKind] = useState<'all' | Kind>('all');
  const [sessionId, setSessionId] = useState<string>('all');
  const [view, setView] = useState<'table' | 'card'>(() => {
    try {
      return localStorage.getItem('att-view') === 'card' ? 'card' : 'table';
    } catch {
      return 'table';
    }
  });
  const [sort, setSort] = useState<{ key: SortKey; dir: SortDir }>({ key: 'time', dir: 'desc' });
  /** 表格中单击选中的文件(右侧展示解析元数据,不打开完整预览) */
  const [selectedKey, setSelectedKey] = useState<string | null>(null);
  const [preview, setPreview] = useState<{
    name: string;
    target: PreviewTarget | null;
    text: string | null;
  } | null>(null);
  const [confirmDel, setConfirmDel] = useState<string | null>(null);
  const [status, setStatus] = useState('');
  const [retrying, setRetrying] = useState<Set<string>>(new Set());
  /** 正在插入的附件 key(防重复提交) */
  const [inserting, setInserting] = useState<string | null>(null);
  const [rejectsOpen, setRejectsOpen] = useState(false);

  const flash = (text: string) => {
    setStatus(text);
    window.setTimeout(() => setStatus((s) => (s === text ? '' : s)), text.length > 40 ? 5000 : 2000);
  };

  const {
    entries,
    setEntries,
    quota,
    imgUrls,
    usageMap,
    rejects,
    rejectsLoading,
    clearingRejects,
    refreshRejects,
    clearRejects,
    refreshEntries,
  } = useAttachmentsData(flash);
  const batch = useAttachmentBatch(entries, flash, refreshEntries);
  const { setConfirmBatch } = batch;

  /** Esc 关闭所有浮层(预览 / 批量确认 / 拒绝记录) */
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== 'Escape') return;
      setPreview(null);
      setRejectsOpen(false);
      setConfirmBatch(false);
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [setConfirmBatch]);

  // 删除两态确认 3 秒自动复位
  useEffect(() => {
    if (!confirmDel) return;
    const t = window.setTimeout(() => setConfirmDel(null), 3000);
    return () => window.clearTimeout(t);
  }, [confirmDel]);

  /** 左侧会话范围的项目列表(失败静默降级为空,不影响会话筛选)。 */
  const [projects, setProjects] = useState<ProjectRow[]>([]);
  useEffect(() => {
    let alive = true;
    listProjects().then((list) => alive && setProjects(list)).catch(() => alive && setProjects([]));
    return () => { alive = false; };
  }, []);

  /** sessionId → project_id(含已归档会话,附件仍会聚合展示)。 */
  const projectOf = useMemo(() => {
    const map = new Map<string, string | null>();
    for (const s of [...sessions, ...archived]) map.set(s.id, s.project_id ?? null);
    return (sessionId: string) => map.get(sessionId) ?? null;
  }, [sessions, archived]);

  const sessionOpts = useMemo(() => sessionOptions(entries ?? [], projectOf), [entries, projectOf]);
  const scope = useMemo(() => scopeGroups(sessionOpts, projects), [sessionOpts, projects]);

  /** 会话 + 类型 + 关键字 → 排序后的可见列表。 */
  const shown = useMemo(
    () => sortEntries(filterEntries(entries ?? [], { q, sessionId, kind }), sort.key, sort.dir),
    [entries, q, sessionId, kind, sort],
  );

  const selected = useMemo(
    () => shown.find((e) => delKey(e) === selectedKey) ?? null,
    [shown, selectedKey],
  );

  const onSort = (key: SortKey) => {
    setSort((prev) =>
      prev.key === key ? { key, dir: prev.dir === 'asc' ? 'desc' : 'asc' } : { key, dir: 'desc' },
    );
  };

  const onView = (v: 'table' | 'card') => {
    setView(v);
    try {
      localStorage.setItem('att-view', v);
    } catch {
      /* 隐私模式忽略 */
    }
  };

  /** 按会话分组(保持条目倒序,组序跟随首条出现顺序 = 最新组在前)。 */
  const groups = useMemo(() => {
    const map = new Map<string, { sessionId: string; title: string; items: AttachmentEntry[] }>();
    for (const e of shown) {
      let g = map.get(e.session_id);
      if (!g) {
        g = { sessionId: e.session_id, title: e.session_title || e.session_id, items: [] };
        map.set(e.session_id, g);
      }
      g.items.push(e);
    }
    return [...map.values()];
  }, [shown]);

  /** 预览统一走 PreviewHost;没有 asset_id 的老数据才退回已解析文本。 */
  const onPreview = (e: AttachmentEntry) => {
    const target: PreviewTarget | null = e.asset_id
      ? {
          source: 'attachment',
          asset_id: e.asset_id,
          session_id: e.session_id,
          display_name: e.meta.name,
          requested_mode: 'auto',
        }
      : null;
    setPreview({ name: e.meta.name, target, text: e.meta.extracted_text ?? null });
  };

  /** 插入「当前会话」= 最近更新的会话;经队列交给 ChatPage 输入框。
   *  硬约束:先确认再执行,执行中禁用按钮防止重复提交。 */
  const onInsert = async (e: AttachmentEntry) => {
    if (inserting) return;
    const target = [...sessions].sort((a, b) => b.updated.localeCompare(a.updated))[0];
    if (!target) {
      flash('没有可用会话,请先新建会话');
      return;
    }
    const ok = await uiConfirm({
      title: '插入附件',
      message: `将把《${e.meta.name}》插入会话「${target.title || target.id}」。\n只添加资产引用，不复制文件；已解析的文档会复用现有解析结果。\n\n是否继续？`,
      confirmText: '插入',
    });
    if (!ok) return;
    const key = delKey(e);
    setInserting(key);
    try {
      const meta = await importAttachmentFromCenter(target.id, e.message_id, e.asset_id);
      enqueue(target.id, [meta]);
      void nav(sessionPath(target.id));
    } catch (err) {
      flash('插入失败: ' + String(err));
    } finally {
      setInserting(null);
    }
  };

  const onLocate = (e: AttachmentEntry) => {
    // 已归档会话不在 sessions 里,但附件仍会聚合展示,需一并查找
    const sess =
      sessions.find((s) => s.id === e.session_id) ??
      useSessionsStore.getState().archived.find((s) => s.id === e.session_id);
    if (sess && sess.active_branch !== e.branch_id) {
      void setActiveBranch(e.session_id, e.branch_id).catch(() => {});
    }
    void nav(`${sessionPath(e.session_id)}?msg=${e.message_id}`);
  };

  const onDelete = async (e: AttachmentEntry) => {
    const key = delKey(e);
    if (confirmDel !== key) {
      setConfirmDel(key);
      return;
    }
    setConfirmDel(null);
    try {
      await deleteAttachment(e.message_id, e.meta.path);
      await refreshEntries();
      batch.dropKey(key);
      flash(
        e.reference_count > 1
          ? `已删除一条引用，其他 ${e.reference_count - 1} 条仍保留`
          : '已删除最后引用和资产文件',
      );
    } catch (err) {
      flash('删除失败: ' + String(err));
    }
  };

  /** 重试文本提取:成功后原地刷新卡片(失败时保留旧元数据并提示原因)。 */
  const onRetry = async (e: AttachmentEntry) => {
    const key = delKey(e);
    if (retrying.has(key)) return;
    setRetrying((prev) => new Set(prev).add(key));
    try {
      const meta = await retryAttachmentExtract(e.message_id, e.meta.path);
      setEntries(
        (prev) =>
          prev?.map((x) =>
            x.message_id === e.message_id && x.meta.path === e.meta.path ? { ...x, meta } : x,
          ) ?? null,
      );
      flash(meta.extract_note ? `重试后仍失败: ${meta.extract_note}` : '文本提取已重试成功');
    } catch (err) {
      flash('重试失败: ' + String(err));
    } finally {
      setRetrying((prev) => {
        const next = new Set(prev);
        next.delete(key);
        return next;
      });
    }
  };

  return (
    <div className="att-page">
      <AttachmentsHeader
        q={q}
        onQuery={setQ}
        kind={kind}
        onKind={setKind}
        sessionId={sessionId}
        onSession={setSessionId}
        sessions={sessionOpts}
        view={view}
        onView={onView}
        batchMode={batch.batchMode}
        selectedCount={batch.selected.size}
        shownCount={shown.length}
        rejectTotal={rejects?.total ?? 0}
        deleting={batch.deleting}
        onToggleBatch={batch.toggleBatch}
        onSelectAll={() => batch.selectAllShown(shown)}
        onClearSelect={() => batch.setSelected(new Set())}
        onDeleteSelected={() => batch.setConfirmBatch(true)}
        onOpenRejects={() => {
          setRejectsOpen(true);
          void refreshRejects();
        }}
      />

      <div className="att-center">
        <SessionScope
          groups={scope}
          total={entries?.length ?? 0}
          value={sessionId}
          onChange={setSessionId}
        />
        <div className="att-main">
        {entries === null && <div className="att-empty">加载中…</div>}
        {entries !== null && entries.length === 0 && (
          <div className="att-empty">
            <IconAttach size={36} strokeWidth={1.1} />
            <span>还没有附件,在会话中发送文件后会出现在这里</span>
          </div>
        )}
        {entries !== null && entries.length > 0 && shown.length === 0 && (
          <div className="att-empty">
            <IconSearch size={30} strokeWidth={1.1} />
            <span>没有匹配的附件</span>
          </div>
        )}
        {view === 'table' ? (
          <FileTable
            entries={shown}
            selectedKey={selectedKey}
            batchMode={batch.batchMode}
            selectedKeys={batch.selected}
            sort={sort}
            onSort={onSort}
            onSelect={(e) => setSelectedKey(delKey(e))}
            onPreview={onPreview}
            onToggleSelect={batch.toggleSelect}
          />
        ) : (
          <AttachmentGroups
            groups={groups}
            batchMode={batch.batchMode}
            selected={batch.selected}
            imgUrls={imgUrls}
            quota={quota}
            usageMap={usageMap}
            confirmDel={confirmDel}
            retrying={retrying}
            inserting={inserting}
            groupAllSelected={batch.groupAllSelected}
            onToggleGroup={batch.toggleGroup}
            onToggleSelect={batch.toggleSelect}
            onPreview={onPreview}
            onInsert={onInsert}
            onLocate={onLocate}
            onDelete={onDelete}
            onRetry={(x) => void onRetry(x)}
            onOpenSession={(sid) => nav(sessionOpenPath(sid))}
          />
        )}
        </div>
        {selected && (
          <MetadataPanel
            entry={selected}
            inserting={inserting === delKey(selected)}
            retrying={retrying.has(delKey(selected))}
            onPreview={onPreview}
            onInsert={onInsert}
            onLocate={onLocate}
            onRetry={(x) => void onRetry(x)}
          />
        )}
      </div>

      {preview && (
        <AttachmentPreviewModal
          name={preview.name}
          target={preview.target}
          fallbackText={preview.text}
          onClose={() => setPreview(null)}
        />
      )}

      {batch.confirmBatch && (
        <ConfirmBatchModal
          count={batch.selected.size}
          deleting={batch.deleting}
          onCancel={() => batch.setConfirmBatch(false)}
          onConfirm={() => void batch.runBatchDelete()}
        />
      )}

      {rejectsOpen && (
        <RejectLogModal
          data={rejects}
          loading={rejectsLoading}
          clearing={clearingRejects}
          onClose={() => setRejectsOpen(false)}
          onRefresh={() => void refreshRejects()}
          onClear={() => void clearRejects()}
        />
      )}

      {status && <div className="att-toast">{status}</div>}
    </div>
  );
}
