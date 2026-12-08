import { useCallback, useEffect, useState } from 'react';
import * as ipc from '../../lib/ipc';
import type { ComposeResult, MemoryStrategy } from '../../lib/ipc';
import { IconCopy } from '../icons';

interface Props {
  sessionId: string;
  strategy?: MemoryStrategy;
}

const STRATEGY_LABEL: Record<MemoryStrategy, string> = {
  full: '完整',
  summary: '仅摘要',
  hybrid: '混合(默认)',
  none: '不注入',
};

/** 注入预览:实际 tokens / 每层用量 / 被裁剪条目 / 复制注入块。与发送前同一后端实现。 */
export function InjectPreview({ sessionId, strategy = 'hybrid' }: Props) {
  const [mode, setMode] = useState<MemoryStrategy>(strategy);
  const [data, setData] = useState<ComposeResult | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [copied, setCopied] = useState(false);
  const [open, setOpen] = useState(
    () => (typeof localStorage === 'undefined' ? true : localStorage.getItem('mc.preview.open') !== '0'),
  );

  const toggleOpen = () => {
    setOpen((prev) => {
      if (typeof localStorage !== 'undefined') {
        localStorage.setItem('mc.preview.open', prev ? '0' : '1');
      }
      return !prev;
    });
  };

  const load = useCallback(async () => {
    setError(null);
    try {
      setData(await ipc.memoryCompose(sessionId, mode));
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    }
  }, [sessionId, mode]);

  useEffect(() => {
    void load();
  }, [load]);

  useEffect(() => {
    let un: (() => void) | null = null;
    void ipc.onMemoryEntriesChanged(() => void load()).then((f) => (un = f));
    return () => un?.();
  }, [load]);

  const copy = async () => {
    if (!data?.text) return;
    try {
      await navigator.clipboard.writeText(data.text);
      setCopied(true);
      setTimeout(() => setCopied(false), 1500);
    } catch {
      setError('复制失败,请手动选择文本复制');
    }
  };

  return (
    <div className={`mc-preview${open ? '' : ' collapsed'}`}>
      <div className="mc-preview-head">
        <button
          type="button"
          className="mc-preview-toggle"
          aria-expanded={open}
          onClick={toggleOpen}
        >
          {open ? '收起' : '展开'}
        </button>
        <span className="mc-preview-title">注入预览</span>
        <select value={mode} onChange={(e) => setMode(e.target.value as MemoryStrategy)}>
          {(Object.keys(STRATEGY_LABEL) as MemoryStrategy[]).map((k) => (
            <option key={k} value={k}>{STRATEGY_LABEL[k]}</option>
          ))}
        </select>
        <span className="mc-preview-stat">
          {data ? `${data.tokens} / ${data.budget} tokens` : '…'}
        </span>
        <span className="sp" />
        <button type="button" className="btn ghost" onClick={() => void copy()} disabled={!data?.text}>
          <IconCopy size={13} /> {copied ? '已复制' : '复制'}
        </button>
      </div>
      {error && <div className="mc-error">{error}</div>}
      {open && data && (
        <>
          <div className="mc-layers">
            {data.layers.map((l) => (
              <span key={l.scope} className="mc-layer">
                {l.scope === 'project' ? '项目' : l.scope === 'session' ? '会话' : '全局'}
                {' '}
                {l.count} 条 · {l.tokens}/{l.budget}
                {l.dropped > 0 ? ` · 裁剪 ${l.dropped}` : ''}
              </span>
            ))}
          </div>
          {data.dropped.length > 0 && (
            <div className="mc-dropped">
              已裁剪:
              {data.dropped
                .slice(0, 8)
                .map((d) => `${d.title || `#${d.id}`}(${d.reason === 'strategy' ? '策略' : '预算'})`)
                .join('、')}
              {data.dropped.length > 8 ? ` 等 ${data.dropped.length} 条` : ''}
            </div>
          )}
          <pre className="mc-preview-text" aria-label="实际注入内容">{data.text || '(当前策略不注入任何记忆)'}</pre>
        </>
      )}
    </div>
  );
}
