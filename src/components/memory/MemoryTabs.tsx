import { useRef } from 'react';
import { IconPlus, IconRefresh } from '../icons';

export type MemoryTab = 'global' | 'project' | 'session' | 'graph';

export const TAB_LABEL: Record<MemoryTab, string> = {
  global: '全局',
  project: '项目',
  session: '会话',
  graph: '知识图谱',
};

interface Props {
  tab: MemoryTab;
  onTab: (t: MemoryTab) => void;
  total: number;
  candidates: number;
  canLoad: boolean;
  onRefresh: () => void;
  onExport: () => void;
  onImportFile: (file: File) => void;
  onNew: () => void;
}

/** 记忆中心顶栏:四视图切换 + 统计 + 刷新/导入/导出/新建。 */
export function MemoryTabs({
  tab, onTab, total, candidates, canLoad, onRefresh, onExport, onImportFile, onNew,
}: Props) {
  const importRef = useRef<HTMLInputElement | null>(null);
  return (
    <div className="mc-tabs">
      {(Object.keys(TAB_LABEL) as MemoryTab[]).map((t) => (
        <button
          key={t}
          type="button"
          className={`mc-tab${tab === t ? ' on' : ''}`}
          onClick={() => onTab(t)}
        >
          {TAB_LABEL[t]}
        </button>
      ))}
      <span className="sp" />
      <span className="mc-stats">{total} 条 · 候选 {candidates}</span>
      <button type="button" className="btn ghost" onClick={onRefresh} title="刷新">
        <IconRefresh size={14} />
      </button>
      <input
        ref={importRef}
        type="file"
        accept="application/json,.json"
        hidden
        onChange={(e) => {
          const f = e.target.files?.[0];
          e.target.value = '';
          if (f) onImportFile(f);
        }}
      />
      <button type="button" className="btn ghost" disabled={!canLoad} onClick={onExport}>导出</button>
      <button
        type="button"
        className="btn ghost"
        disabled={!canLoad}
        onClick={() => importRef.current?.click()}
      >
        导入
      </button>
      <button type="button" className="btn ghost" onClick={onNew} disabled={!canLoad}>
        <IconPlus size={14} /> 新建
      </button>
    </div>
  );
}
