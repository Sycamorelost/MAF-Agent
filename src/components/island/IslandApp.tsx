/** 桌面状态岛:44px 悬浮横条(中转 / 快捷 / 待办三个入口)。
 *
 * 三个面板都是**独立浮窗**(`island-popup`),与横条同宽,互不影响尺寸。
 * 右侧齿轮开启右缘拖柄调整宽度;横条仍可自由拖动,贴左右屏边自动竖排。
 * 关闭 / 开启只走系统托盘。
 */
import { useCallback, useEffect, useRef, useState } from 'react';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWebview } from '@tauri-apps/api/webview';
import { getCurrentWindow } from '@tauri-apps/api/window';

import {
  islandActions,
  islandCapture,
  islandDock,
  islandDropPaths,
  islandPopupHide,
  islandPopupHold,
  islandPopupShow,
  islandPopupToggle,
  islandStats,
  type IslandDock,
  type IslandStats,
} from '../../lib/ipc/island';
import { ArchiveIcon, BellIcon, GearIcon, PinIcon } from './IslandGlyphs';
import { useIslandTheme } from './useIslandTheme';
import './island.css';

const emptyStats: IslandStats = {
  running_tasks: 0,
  pending_tasks: 0,
  stash_count: 0,
  pins_count: 0,
  pending_decisions: 0,
};

export default function IslandApp() {
  const [stats, setStats] = useState<IslandStats>(emptyStats);
  const [todo, setTodo] = useState(0);
  const [dock, setDock] = useState<IslandDock>({ side: 'below', vertical: false });
  const [adjusting, setAdjusting] = useState(false);

  /** 横条拖动:位移 ≥4px 才算拖动,否则当作点击。 */
  const press = useRef<{ x: number; y: number; on: boolean } | null>(null);
  /** 是否处于用户拖动中(程序化改位置也会触发 onMoved,必须排除)。 */
  const dragging = useRef(false);
  const watchdog = useRef<number | null>(null);
  const hoverTimer = useRef<number | null>(null);
  const closeTimer = useRef<number | null>(null);
  const moveTimer = useRef<number | null>(null);

  const refresh = useCallback(async () => {
    try {
      const [s, ac] = await Promise.all([islandStats(), islandActions()]);
      setStats(s);
      setTodo(ac.decisions.length + ac.approvals.length + ac.tasks.length);
    } catch {
      /* 后端未就绪时静默,等事件推送 */
    }
  }, []);

  const clearClose = () => {
    if (closeTimer.current) window.clearTimeout(closeTimer.current);
  };

  /** 收起浮窗:离开横条后留一点缓冲,浮窗自己会 hold 取消。 */
  const leaveLater = () => {
    if (hoverTimer.current) window.clearTimeout(hoverTimer.current);
    clearClose();
    closeTimer.current = window.setTimeout(() => void islandPopupHide().catch(() => {}), 240);
  };

  useEffect(() => {
    let alive = true;
    void refresh();
    // 同步一次方位:重启后可能停在竖排(侧边栏),需要后端告知
    void islandDock()
      .then((d) => {
        if (alive) setDock(d);
      })
      .catch(() => {});
    const un = listen<IslandStats>('island://update', () => {
      if (alive) void refresh();
    });
    // 浮窗/横条任一侧报告「鼠标还在岛内」→ 取消本窗口的延时收起
    const hold = listen('island://hold', clearClose);
    return () => {
      alive = false;
      void un.then((f) => f());
      void hold.then((f) => f());
    };
  }, [refresh]);

  // 主题跟随主窗
  useIslandTheme();

  // 原生缩放结束:交给后端收敛宽度并持久化(拖动过程不写盘)
  useEffect(() => {
    let timer: number | undefined;
    const un = getCurrentWindow().onResized(() => {
      window.clearTimeout(timer);
      timer = window.setTimeout(() => void islandCapture().then(setDock).catch(() => {}), 260);
    });
    return () => {
      window.clearTimeout(timer);
      void un.then((f) => f());
    };
  }, []);

  // 拖动结束:交给后端记录位置 + 判断是否贴边竖排,再按返回的方位重排
  useEffect(() => {
    const un = getCurrentWindow().onMoved(() => {
      if (!dragging.current) return;
      if (moveTimer.current) window.clearTimeout(moveTimer.current);
      moveTimer.current = window.setTimeout(() => {
        void islandCapture()
          .then((d) => {
            dragging.current = false;
            setDock(d);
          })
          .catch(() => {
            dragging.current = false;
          });
      }, 320);
    });
    return () => {
      if (moveTimer.current) window.clearTimeout(moveTimer.current);
      if (watchdog.current) window.clearTimeout(watchdog.current);
      void un.then((f) => f());
    };
  }, []);

  // 拖入文件:一律进中转站(副本),落盘后把中转浮窗叫出来
  useEffect(() => {
    const un = getCurrentWebview().onDragDropEvent((e) => {
      const p = e.payload;
      if (p.type !== 'drop' || !p.paths.length) return;
      void islandDropPaths(p.paths)
        .then((n) => {
          if (n > 0) void islandPopupShow('stash').catch(() => {});
          else void refresh();
        })
        .catch(() => {});
    });
    return () => {
      void un.then((f) => f());
    };
  }, [refresh]);

  /** 点击收起后短暂抑制悬停打开,避免鼠标还停在按钮上又立刻弹回来。 */
  const suppress = useRef(0);
  /** 悬停打开:留很短缓冲,避免鼠标划过就弹窗又立刻消失。 */
  const hoverOpen = (kind: string) => {
    if (Date.now() < suppress.current) return;
    clearClose();
    if (hoverTimer.current) window.clearTimeout(hoverTimer.current);
    hoverTimer.current = window.setTimeout(() => void islandPopupShow(kind).catch(() => {}), 70);
  };
  const hoverCancel = () => {
    if (hoverTimer.current) window.clearTimeout(hoverTimer.current);
  };

  const startDrag = () => {
    dragging.current = true;
    // 兜底:按下不动就松手时不会触发 onMoved,8s 后清掉标记
    if (watchdog.current) window.clearTimeout(watchdog.current);
    watchdog.current = window.setTimeout(() => {
      dragging.current = false;
    }, 8000);
    void getCurrentWindow().startDragging().catch(() => {
      dragging.current = false;
    });
  };
  const onBarDown = (e: React.PointerEvent) => {
    if (e.button !== 0) return;
    const t = e.target as HTMLElement;
    if (t.closest('button, input, select, textarea')) return;
    press.current = { x: e.clientX, y: e.clientY, on: false };
  };
  const onBarMove = (e: React.PointerEvent) => {
    const d = press.current;
    if (!d || d.on) return;
    if (Math.hypot(e.clientX - d.x, e.clientY - d.y) < 4) return;
    d.on = true;
    hoverCancel();
    // 拖动前收起浮窗:浮窗依附横条位置,拖完再点开
    void islandPopupHide().then(startDrag);
  };
  const onBarUp = () => {
    press.current = null;
  };

  const toggleCat = (kind: string) => {
    hoverCancel();
    suppress.current = Date.now() + 600;
    void islandPopupToggle(kind).catch(() => {});
  };

  /** 按下拖柄交给系统缩放;结束后由 onResized 统一收敛并持久化。 */
  const onResizeDown = (e: React.PointerEvent<HTMLElement>) => {
    if (e.button !== 0) return;
    hoverCancel();
    void islandPopupHide()
      .then(() => getCurrentWindow().startResizeDragging('East'))
      .catch(() => {});
  };

  const cats = [
    { kind: 'stash', title: '文件中转', Icon: ArchiveIcon, count: stats.stash_count },
    { kind: 'pins', title: '快捷方式', Icon: PinIcon, count: stats.pins_count },
    { kind: 'tasks', title: '待你处理', Icon: BellIcon, count: todo },
  ];

  return (
    <div
      className={`island-root${dock.vertical ? ' is-vertical' : ''}${
        adjusting ? ' is-adjusting' : ''
      }`}
      onMouseEnter={() => {
        clearClose();
        void islandPopupHold().catch(() => {});
      }}
      onMouseLeave={leaveLater}
      onClick={(e) => {
        if (e.target === e.currentTarget) void islandPopupHide().catch(() => {});
      }}
    >
      <div
        className="island-bar"
        onPointerDown={onBarDown}
        onPointerMove={onBarMove}
        onPointerUp={onBarUp}
        onPointerCancel={onBarUp}
      >
        {cats.map(({ kind, title, Icon, count }) => (
          <button
            key={kind}
            className={`island-cat${kind === 'tasks' && count > 0 ? ' is-due' : ''}`}
            title={title}
            onClick={() => toggleCat(kind)}
            onMouseEnter={() => hoverOpen(kind)}
            onMouseLeave={hoverCancel}
          >
            <Icon />
            <b>{count}</b>
          </button>
        ))}
        <span className="island-spacer" />
        <button
          className={`island-ico-btn island-settings${adjusting ? ' is-on' : ''}`}
          aria-label={adjusting ? '完成宽度调整' : '调整状态岛宽度'}
          onClick={() => {
            setAdjusting((v) => !v);
            void islandPopupHide().catch(() => {});
          }}
        >
          <GearIcon />
        </button>
        {adjusting && !dock.vertical && (
          <button
            className="island-resize-handle"
            aria-label="拖动调整状态岛宽度"
            onPointerDown={onResizeDown}
          />
        )}
      </div>
    </div>
  );
}
