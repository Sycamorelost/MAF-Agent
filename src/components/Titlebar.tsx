import { useEffect, useState } from 'react';
import { useNavigate } from 'react-router-dom';
import { getCurrentWindow } from '@tauri-apps/api/window';
import { toggleMainMaximize } from '../lib/ipc/window';
import { leavesOf } from '../lib/workspace/tree';
import { useProvidersStore } from '../stores/providers';
import { useSessionsStore } from '../stores/sessions';
import { useUiStore } from '../stores/ui';
import { useWorkspaceStore } from '../stores/workspace';
import { sessionPath } from '../lib/workbench';
import AgentPickerDialog from './agent/AgentPickerDialog';
import { IconColumns, IconSearch } from './icons';

/**
 * 自定义标题栏(简洁模式):
 * 左侧 ⋮ 导航菜单 + 玻璃组件组(会话抽屉/全局搜索/新建对话),
 * 右侧置顶/最小化/最大化/关闭;整条可拖拽移动窗口。
 */
export default function Titlebar() {
  // 非 Tauri 环境(纯浏览器/测试)没有 __TAURI_INTERNALS__,守卫避免 getCurrentWindow 崩溃。
  const tauriWin =
    typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window
      ? getCurrentWindow()
      : null;
  const [pinned, setPinned] = useState(false);

  const nav = useNavigate();
  const current = useProvidersStore((s) => s.current);
  const create = useSessionsStore((s) => s.create);
  const pruneEmpty = useSessionsStore((s) => s.pruneEmpty);

  const [pickerOpen, setPickerOpen] = useState(false);
  const sidebarOpen = useUiStore((s) => s.sidebarOpen);
  const setSearchPaletteOpen = useUiStore((s) => s.setSearchPaletteOpen);

  // Ctrl/Cmd + K 打开搜索面板(和侧栏、快捷键统一入口)
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
        e.preventDefault();
        setSearchPaletteOpen(true);
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [setSearchPaletteOpen]);

  useEffect(() => {
    if (tauriWin) void tauriWin.isAlwaysOnTop().then(setPinned).catch(() => {});
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const onMinimize = () => {
    // 普通最小化:窗口留在任务栏;只有「关闭」才按设置隐藏到托盘
    if (tauriWin) void tauriWin.minimize();
  };

  const onTogglePin = () => {
    if (!tauriWin) return;
    const next = !pinned;
    setPinned(next);
    void tauriWin.setAlwaysOnTop(next).catch(() => setPinned(!next));
  };

  /** 新建分屏工作区:不足 2 个面板时先扩成双栏,避免触发单面板自动回会话页 */
  const onOpenSplit = () => {
    const st = useWorkspaceStore.getState();
    if (leavesOf(st.tree).length < 2) st.setPreset('split');
    void nav('/workspace');
  };

  // 新建对话:先选智能体再建会话(原 Topbar 逻辑迁入)
  const onSelectAgent = async (agentId: string | null) => {
    setPickerOpen(false);
    // 空对话默认不保留:新建前先清掉遗留的空会话
    void pruneEmpty(60);
    const title = `新会话 ${new Date().toLocaleTimeString('zh-CN', { hour: '2-digit', minute: '2-digit' })}`;
    // 统一为 provider/model 格式,便于按会话回填模型
    const modelId = current ? `${current.providerId}/${current.model}` : '';
    const id = await create(title, modelId, agentId);
    void nav(sessionPath(id));
  };

  return (
    <div className="titlebar" data-tauri-drag-region>
      {/* 玻璃组件组:侧栏折叠 + 全局搜索(统一走 store 里的搜索面板) */}
      <div className="tb-pill">
        <button
          className={`tb-pill-btn${sidebarOpen ? ' on' : ''}`}
          title={sidebarOpen ? '折叠侧栏' : '展开侧栏'}
          aria-label={sidebarOpen ? '折叠侧栏' : '展开侧栏'}
          aria-pressed={sidebarOpen}
          onClick={() => useUiStore.getState().setSidebarOpen(!sidebarOpen)}
        >
          <svg width="15" height="15" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.3">
            <rect x="1.8" y="2.5" width="12.4" height="11" rx="2" />
            <path d="M6 2.5v11" />
          </svg>
        </button>
        <button
          className="tb-pill-btn"
          title="搜索会话 (Ctrl+K)"
          aria-label="搜索会话 (Ctrl+K)"
          onClick={() => setSearchPaletteOpen(true)}
        >
          <IconSearch size={15} />
        </button>
      </div>

      <span className="spacer" data-tauri-drag-region />

      <button
        className="win-btn"
        title="新建分屏工作区"
        aria-label="新建分屏工作区"
        onClick={onOpenSplit}
      >
        <IconColumns size={11} strokeWidth={2.4} />
      </button>
      <button
        className={`win-btn${pinned ? ' pinned' : ''}`}
        title={pinned ? '取消置顶' : '置顶'}
        aria-label={pinned ? '取消置顶' : '置顶'}
        onClick={onTogglePin}
      >
        <svg width="11" height="11" viewBox="0 0 12 12" fill="none" stroke="currentColor" strokeWidth="1.2">
          <path d="M7 1.5l3.5 3.5-2 .5L6 8l-.5 2.5L3 8 1.5 6.5 4 6l2.5-2.5.5-2z" />
        </svg>
      </button>
      <button className="win-btn" title="最小化" aria-label="最小化" onClick={onMinimize}>
        <svg width="11" height="11" viewBox="0 0 12 12" fill="none" stroke="currentColor" strokeWidth="1.2">
          <path d="M2 6h8" />
        </svg>
      </button>
      <button
        className="win-btn"
        title="最大化/还原"
        aria-label="最大化/还原"
        onClick={() => void toggleMainMaximize().catch(() => {})}
      >
        <svg width="11" height="11" viewBox="0 0 12 12" fill="none" stroke="currentColor" strokeWidth="1.2">
          <rect x="2.5" y="2.5" width="7" height="7" rx="1" />
        </svg>
      </button>
      <button className="win-btn close" title="关闭" aria-label="关闭" onClick={() => { if (tauriWin) void tauriWin.close(); }}>
        <svg width="11" height="11" viewBox="0 0 12 12" fill="none" stroke="currentColor" strokeWidth="1.2">
          <path d="M3 3l6 6M9 3l-6 6" />
        </svg>
      </button>

      {/* 全局搜索浮层已移除,搜索统一走侧栏 Ctrl+K */}
      {pickerOpen && (
        <AgentPickerDialog
          currentAgentId={null}
          onSelect={(id) => void onSelectAgent(id)}
          onClose={() => setPickerOpen(false)}
        />
      )}
    </div>
  );
}
