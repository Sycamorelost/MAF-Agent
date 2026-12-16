/**
 * Popout 小窗(独立于主界面的迷你对话窗)。
 *
 * 复用 ChatPage 的消息区 + Composer,由 popout.css 隐藏 Sidebar / Titlebar / Inspector。
 *
 * 两个与窗口本身强相关的细节:
 * - 标题栏拖动不用 data-tauri-drag-region / -webkit-app-region: drag(Tauri 的双击会走
 *   internal_toggle_maximize),而是 pointerdown 时调原生 startDragging:窗口跟手、零延迟,
 *   拖到屏幕边缘的 Snap 由后端 snap_guard 在「拖动中」拦掉。
 * - 双击标题栏是无操作(不最大化、不关窗):忽略 detail>1 的 click,并在 cap 上拦掉 dblclick。
 */
import { lazy, Suspense, useEffect, useMemo, useRef, useState } from 'react';
import { Route, Routes, useLocation, useNavigate, useParams } from 'react-router-dom';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import * as ipc from '../../lib/ipc';
import { popoutOpenState, setPopoutAlpha, togglePopout } from '../../lib/ipc/window';
import { useSessionsStore } from '../../stores/sessions';
import { toErrorMessage } from '../../pages/chat/streamErrors';
import { IconPlus, IconX } from '../icons';
import '../../styles/popout.css';

const ChatPage = lazy(() => import('../../pages/ChatPage'));

/** Popout 小窗简化内容:无 Sidebar / Titlebar / Inspector,只留消息区 + Composer。
 *  标题栏用自定义下拉按钮 + 浮层(不用原生 select,避免主题/截断/HashRouter 问题)。 */
function PopoutApp() {
  const nav = useNavigate();
  const loc = useLocation();
  const sessions = useSessionsStore((s) => s.sessions);
  const refreshSessions = useSessionsStore((s) => s.refresh);
  const [err, setErr] = useState<string | null>(null);
  const [opened, setOpened] = useState(false);
  const [booted, setBooted] = useState(false);
  const [showDropdown, setShowDropdown] = useState(false);
  const [showOpacity, setShowOpacity] = useState(false);
  const [opacity, setOpacity] = useState<number>(() => {
    const v = Number(localStorage.getItem('popout_opacity') ?? '100');
    return Number.isFinite(v) && v >= 10 ? v : 100;
  });
  const capRef = useRef<HTMLDivElement | null>(null);
  const triggerRef = useRef<HTMLButtonElement | null>(null);
  const menuRef = useRef<HTMLDivElement | null>(null);
  const [menuStyle, setMenuStyle] = useState<React.CSSProperties>({});

  // 浮层只显示普通会话(project_id == null),项目会话不在小窗中切换
  const chatSessions = useMemo(
    () => sessions.filter((s) => s.project_id == null && (s.title || '').trim() !== '').slice(0, 30),
    [sessions],
  );
  const currentId = (() => {
    const m = loc.pathname.match(/^\/chat\/([^/]+)/);
    return m?.[1];
  })();
  const currentTitle = sessions.find((s) => s.id === currentId)?.title || '未命名对话';

  // 启动:监听 popout_shown + 补状态查询 + 提前拉会话列表
  useEffect(() => {
    let alive = true;
    const un = listen('popout_shown', () => {
      if (alive) setOpened(true);
    });
    popoutOpenState()
      .then((v) => { if (alive && v) setOpened(true); })
      .catch(() => {});
    void refreshSessions().catch(() => {});
    return () => { alive = false; void un.then((f) => f()); };
  }, [refreshSessions]);

  // 第一次打开时 boot 一次会话(新建),之后不再自动创建,让用户自由切换
  useEffect(() => {
    if (!opened || booted) return;
    let alive = true;
    void (async () => {
      try {
        const { id } = await ipc.createSession('', '');
        if (!alive) return;
        // 小窗锁死 chat 模式:显式落库,防止被推断为 task
        await useSessionsStore.getState().setMode(id, 'chat').catch(() => {});
        await useSessionsStore.getState().refresh();
        if (!alive) return;
        void nav(`/chat/${id}`, { replace: true });
        localStorage.setItem('popout_last_session', id);
      } catch (e) {
        if (alive) setErr(toErrorMessage(e) || '新建会话失败');
      } finally {
        if (alive) setBooted(true);
      }
    })();
    return () => { alive = false; };
  }, [opened, booted, nav]);

  // 浮层打开时测量位置——左对齐标题栏左边缘 + 2px,宽度自适应(最小 200)
  useEffect(() => {
    if (!showDropdown) return;
    const update = () => {
      const root = capRef.current?.parentElement;
      const cap = capRef.current;
      if (!root || !cap) return;
      const capR = cap.getBoundingClientRect();
      const rootR = root.getBoundingClientRect();
      const below = rootR.bottom - capR.bottom;
      const fitsBelow = below >= 160;
      // 宽度按比例硬约束:窗口宽度的 94%,再夹到「左侧起点 → 距离右边 8px」之间。
      // 必须显式给像素宽度(不是 left/right 拉伸):行内容再长也只会内部省略,
      // 不会把浮层撑出窗口右边缘被裁成直角。
      const left = Math.max(2, capR.left - rootR.left + 2);
      const room = Math.max(120, rootR.width - left - 8);
      const width = Math.round(Math.min(rootR.width * 0.94, room));
      const style: React.CSSProperties = {
        position: 'absolute',
        left: `${left}px`,
        width: `${width}px`,
        top: fitsBelow
          ? `${capR.bottom - rootR.top + 2}px`
          : undefined,
        bottom: !fitsBelow
          ? `${rootR.bottom - capR.top + 2}px`
          : undefined,
        maxHeight: fitsBelow ? `${Math.min(below - 8, 260)}px` : undefined,
      };
      setMenuStyle(style);
    };
    update();
    const onResize = () => update();
    window.addEventListener('resize', onResize);
    window.addEventListener('scroll', onResize, true);
    return () => {
      window.removeEventListener('resize', onResize);
      window.removeEventListener('scroll', onResize, true);
    };
  }, [showDropdown]);

  // 关闭浮层:点击外部 / Esc (浮层已从 cap 移出,需要两个 ref 一起判断)
  useEffect(() => {
    if (!showDropdown) return;
    const handler = (e: MouseEvent) => {
      const t = e.target as Node;
      const inCap = capRef.current?.contains(t);
      const inMenu = menuRef.current?.contains(t);
      if (!inCap && !inMenu) setShowDropdown(false);
    };
    const key = (e: KeyboardEvent) => { if (e.key === 'Escape') setShowDropdown(false); };
    window.addEventListener('mousedown', handler);
    window.addEventListener('keydown', key);
    return () => {
      window.removeEventListener('mousedown', handler);
      window.removeEventListener('keydown', key);
    };
  }, [showDropdown]);

  // 透明度 → Rust 分层窗口
  useEffect(() => {
    localStorage.setItem('popout_opacity', String(opacity));
    void setPopoutAlpha(opacity).catch(() => {});
  }, [opacity]);

  const pick = async (targetId: string) => {
    setShowDropdown(false);
    // 先刷新,确保目标会话确实在 store 里
    await refreshSessions().catch(() => {});
    localStorage.setItem('popout_last_session', targetId);
    void nav(`/chat/${targetId}`, { replace: true });
  };

  const handleNew = async () => {
    setShowDropdown(false);
    try {
      const { id } = await ipc.createSession('', '');
      await useSessionsStore.getState().setMode(id, 'chat').catch(() => {});
      await useSessionsStore.getState().refresh();
      localStorage.setItem('popout_last_session', id);
      void nav(`/chat/${id}`, { replace: true });
    } catch (e) {
      setErr(toErrorMessage(e) || '新建会话失败');
    }
  };

  // 标题栏拖动交给系统原生拖动:窗口与光标严格同步、零延迟。
  // 早前用 pointermove + setPosition 自己搬窗口会抖——窗口跟着光标走时
  // clientX 相对窗口几乎不变,位移在「该到的点」和「原点」之间来回跳。
  // 拖到屏幕边缘的 Snap 由后端 snap_guard 在「拖动中」拦掉,拖边缩放不受影响。
  const onCapPointerDown = (e: React.PointerEvent<HTMLDivElement>) => {
    if (e.button !== 0 || e.detail > 1) return;
    const t = e.target as HTMLElement;
    // 标题栏上的按钮/滑杆自己处理事件,不当作拖动把手
    if (t.closest('button, input, select, textarea, [role="menu"]')) return;
    void getCurrentWindow().startDragging().catch(() => {});
  };

  return (
    <div className="popout-root">
      {/* 自定义标题栏:下拉按钮 + 透明度 + 关闭 */}
      <div
        ref={capRef}
        className="popout-cap"
        onPointerDown={onCapPointerDown}
        // 双击不做任何系统动作(不最大化、不关窗、不缩放)
        onDoubleClick={(e) => { e.preventDefault(); e.stopPropagation(); }}
      >
        <button
          ref={triggerRef}
          className="popout-dropdown-trigger"
          onClick={(e) => {
            e.stopPropagation();
            // 双击的第二下 detail=2:忽略,否则「刚打开又被自己关掉」
            if (e.detail > 1) return;
            setShowDropdown((v) => !v);
          }}
          onMouseDown={(e) => e.stopPropagation()}
        >
          <span className="popout-dropdown-text">{currentTitle}</span>
          <span className="popout-dropdown-arrow" aria-hidden>
            <svg width="10" height="10" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round"><polyline points="6 9 12 15 18 9" /></svg>
          </span>
        </button>
        <div className="popout-cap-actions">
          <button
            className="popout-pop"
            title="窗口透明度"
            onClick={(e) => { e.stopPropagation(); setShowOpacity((v) => !v); }}
            onMouseDown={(e) => e.stopPropagation()}
          >
            {/* 半透明圆环图标(线性) */}
            <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round">
              <circle cx="12" cy="12" r="9" strokeDasharray="14 18" />
              <circle cx="12" cy="12" r="3" />
            </svg>
          </button>
          {showOpacity && (
            <input
              type="range"
              min={10}
              max={100}
              value={opacity}
              className="popout-opacity"
              onClick={(e) => e.stopPropagation()}
              onMouseDown={(e) => e.stopPropagation()}
              onChange={(e) => setOpacity(Number(e.target.value))}
            />
          )}
          <button
            className="popout-x"
            title="关闭小窗(Esc)"
            onClick={() => void togglePopout().catch(() => {})}
          >
            <IconX size={14} />
          </button>
        </div>
      </div>
      {/* 下拉浮层挂在 popout-root 上,避免被 cap 的 overflow 裁切 */}
      {showDropdown && (
        <div ref={menuRef} className="popout-dropdown-menu" style={menuStyle} role="menu">
          <button className="popout-dropdown-row popout-dropdown-row--new" onClick={handleNew}>
            <IconPlus size={12} /> 新建会话
          </button>
          <div className="popout-dropdown-sep" />
          {chatSessions.length === 0 && (
            <div className="popout-dropdown-empty">暂无历史会话</div>
          )}
          {chatSessions.map((s) => (
            <button
              key={s.id}
              className={`popout-dropdown-row${s.id === currentId ? ' popout-dropdown-row--active' : ''}`}
              onClick={() => void pick(s.id)}
              title={s.title || '未命名对话'}
            >
              {s.title || '未命名对话'}
            </button>
          ))}
        </div>
      )}
      {/* 内容区:复用 ChatPage,但通过 CSS 隐藏 Sidebar/Titlebar/Inspector */}
      <div className="popout-body">
        {err ? (
          <div className="popout-center">{err}</div>
        ) : (
          <Suspense fallback={<div className="popout-center">加载中…</div>}>
            <Routes>
              <Route path="/chat/:id" element={<PopoutSessionGate />} />
              <Route path="*" element={<div className="popout-center">{booted ? '会话切换中…' : '正在准备…'}</div>} />
            </Routes>
          </Suspense>
        )}
      </div>
    </div>
  );
}

/** Popout 专用会话门:不 Navigate 回根(会落入白屏),直接渲染 ChatPage;
 *  sessions 未就绪时 ChatPage 内部有自己的空状态处理。 */
function PopoutSessionGate() {
  const { id } = useParams<{ id: string }>();
  if (!id) return <ChatPage compactTools />;
  return <ChatPage key={id} compactTools />;
}

export default PopoutApp;
