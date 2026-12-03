import { useCallback, useDeferredValue, useEffect, useMemo, useRef, useState } from 'react';
import type { KeyboardEvent } from 'react';

import { fsOpen, fsWriteText } from '../../lib/ipc/fs';
import { docReadText } from '../../lib/ipc/window';
import { buildDescriptor, inferRenderer } from '../../lib/preview/descriptor';
import type { PreviewContent } from '../../lib/preview/content';
import type { PreviewDescriptor } from '../../lib/preview/types';
import { registerDocGuard } from '../../lib/workspace/docGuard';
import { MarkdownRenderer } from '../preview/renderers/MarkdownRenderer';
import { TextRenderer } from '../preview/renderers/TextRenderer';

type Mode = 'preview' | 'edit' | 'split';

interface Props {
  path: string;
  name: string;
  sessionId: string | null;
  /** 面板 id:用于注册「未保存修改」关闭守卫 */
  paneId?: string;
  /** 关闭该分栏(工作区由面板标题栏统一关闭,通常不传) */
  onClose?: () => void;
}

/**
 * 文件阅读器面板:md / txt 的预览 · 编辑 · 分栏。
 * txt 预览与编辑一体(textarea 直接用预览排版);md 可切预览 / 编辑 / 分栏。
 * 读取走 doc_read_text(不设字符上限),编辑即时反映到预览(useDeferredValue 保输入流畅)。
 */
export function DocPane({ path, name, sessionId, paneId, onClose }: Props) {
  const renderer = inferRenderer(name);
  const isText = renderer === 'text';
  const canSplit = renderer === 'markdown';

  const [text, setText] = useState('');
  const [saved, setSaved] = useState('');
  // txt 所见即所得:进入面板即为编辑态,不再提供模式切换
  const [mode, setMode] = useState<Mode>(isText ? 'edit' : 'preview');
  const [loading, setLoading] = useState(true);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState('');
  const noticeTimer = useRef<number | null>(null);

  const showNotice = useCallback((msg: string) => {
    setNotice(msg);
    if (noticeTimer.current) window.clearTimeout(noticeTimer.current);
    noticeTimer.current = window.setTimeout(() => setNotice(''), 2400);
  }, []);

  const load = useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const page = await docReadText(path, sessionId);
      setText(page.text);
      setSaved(page.text);
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setLoading(false);
    }
  }, [path, sessionId]);

  useEffect(() => {
    void load();
  }, [load]);

  useEffect(() => () => {
    if (noticeTimer.current) window.clearTimeout(noticeTimer.current);
  }, []);

  const dirty = text !== saved;

  const save = useCallback(async (): Promise<boolean> => {
    if (!dirty) return true;
    if (saving) return false;
    setSaving(true);
    setError(null);
    try {
      const r = await fsWriteText(path, text, sessionId);
      setSaved(text);
      showNotice(`已保存 ${r.bytes} 字节`);
      return true;
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
      return false;
    } finally {
      setSaving(false);
    }
  }, [saving, dirty, path, text, sessionId, showNotice]);

  // 关闭守卫:用 ref 取最新的脏状态与 save,避免每次输入都重新注册
  const dirtyRef = useRef(dirty);
  const saveRef = useRef(save);
  useEffect(() => { dirtyRef.current = dirty; }, [dirty]);
  useEffect(() => { saveRef.current = save; }, [save]);
  useEffect(() => {
    if (!paneId) return;
    return registerDocGuard(paneId, {
      dirty: () => dirtyRef.current,
      save: () => saveRef.current(),
    });
  }, [paneId]);

  // Ctrl+S 只在该面板聚焦时生效,避免多面板互相抢保存
  const onKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 's') {
      e.preventDefault();
      void save();
    }
  };

  const previewText = useDeferredValue(text);
  const content: PreviewContent = useMemo(
    () => ({ kind: 'text', text: previewText, truncated: false }),
    [previewText],
  );

  const descriptor: PreviewDescriptor = useMemo(
    () =>
      buildDescriptor(
        {
          source: 'deliverable',
          deliverable_path: path,
          display_name: name,
          session_id: sessionId ?? undefined,
          requested_mode: 'auto',
        },
        { mime: '', size: text.length },
      ).descriptor,
    [path, name, sessionId, text.length],
  );

  const showPreview = mode === 'preview' || mode === 'split';
  const showEditor = mode === 'edit' || (mode === 'split' && canSplit);

  return (
    <div className="docw" onKeyDown={onKeyDown}>
      <header className="docw-bar">
        <span className="docw-name" title={path}>{name}</span>
        {dirty && <span className="docw-dirty">未保存</span>}
        {!isText && (
          <div className="docw-modes">
            <button
              type="button"
              className={`docw-mode${mode === 'preview' ? ' is-on' : ''}`}
              onClick={() => setMode('preview')}
            >预览</button>
            <button
              type="button"
              className={`docw-mode${mode === 'edit' ? ' is-on' : ''}`}
              onClick={() => setMode('edit')}
            >编辑</button>
            {canSplit && (
              <button
                type="button"
                className={`docw-mode${mode === 'split' ? ' is-on' : ''}`}
                onClick={() => setMode('split')}
              >分栏</button>
            )}
          </div>
        )}
        <span className="docw-spacer" />
        {notice && <span className="docw-notice">{notice}</span>}
        <button
          type="button"
          className="docw-btn docw-btn-primary"
          disabled={!dirty || saving}
          onClick={() => void save()}
        >{saving ? '保存中…' : '保存'}</button>
        <button type="button" className="docw-btn" onClick={() => void load()}>刷新</button>
        <button
          type="button"
          className="docw-btn"
          onClick={() => void fsOpen(path, sessionId)}
        >外部打开</button>
        {onClose && (
          <button type="button" className="docw-btn" onClick={onClose}>关闭</button>
        )}
      </header>

      {loading ? (
        <div className="docw-loading">加载中…</div>
      ) : (
        <div className={`docw-body docw-mode-${showPreview && showEditor ? 'split' : 'single'}`}>
          {isText ? (
            // txt:看到的就是编辑排版,输入即生效
            <textarea
              className="docw-editor is-wysiwyg"
              value={text}
              spellCheck={false}
              onChange={(e) => setText(e.target.value)}
            />
          ) : (
            <>
              {showPreview && (
                <div className="docw-pane docw-preview">
                  {renderer === 'markdown' ? (
                    <MarkdownRenderer content={content} />
                  ) : (
                    <TextRenderer content={content} descriptor={descriptor} />
                  )}
                </div>
              )}
              {showEditor && (
                <div className="docw-pane docw-edit">
                  <textarea
                    className="docw-editor"
                    value={text}
                    spellCheck={false}
                    onChange={(e) => setText(e.target.value)}
                  />
                </div>
              )}
            </>
          )}
        </div>
      )}

      {error && <div className="docw-error">{error}</div>}
    </div>
  );
}
