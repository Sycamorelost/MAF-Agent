/** 状态岛浮窗:中转 / 快捷 / 待办共用一个独立透明小窗,内容由后端事件切换。
 *
 * 与横条是两个窗口:横条尺寸恒定,浮窗自己决定大小,互不影响;
 * 鼠标在两边任一窗口内都会 hold 一次,取消对方的延时收起。
 */
import { useEffect, useRef, useState } from 'react';
import { listen } from '@tauri-apps/api/event';
import { getCurrentWebview } from '@tauri-apps/api/webview';

import {
  islandActions,
  islandDropPaths,
  islandPinsAdd,
  islandPinsList,
  islandPopupFit,
  islandPopupHide,
  islandPopupHold,
  islandStashList,
  type IslandActions,
  type PinItem,
  type StashItem,
} from '../../lib/ipc/island';
import IslandActionsPanel from './IslandActionsPanel';
import IslandPins from './IslandPins';
import IslandStash from './IslandStash';
import { useIslandTheme } from './useIslandTheme';
import './island.css';

export type IslandPopupKind = 'stash' | 'pins' | 'tasks';

/** 从路径取文件名(拖入加为快捷方式时用作标签)。 */
const baseName = (p: string) => p.split(/[\\/]/).pop() || p;

export default function IslandPopup() {
  const [kind, setKind] = useState<IslandPopupKind | null>(null);
  const [stash, setStash] = useState<StashItem[]>([]);
  const [pins, setPins] = useState<PinItem[]>([]);
  const [actions, setActions] = useState<IslandActions>({
    decisions: [],
    approvals: [],
    tasks: [],
  });
  const closeTimer = useRef<number | null>(null);
  const kindRef = useRef<IslandPopupKind | null>(null);
  const rootRef = useRef<HTMLDivElement>(null);
  const [closing, setClosing] = useState(false);

  /** 量真实内容高度回报后端:窗口跟着内容收缩,不留空白高度。
   *  用子节点的 scrollHeight 而不是布局高度,避免被拉伸后的网格误导。 */
  const fitSoon = () => {
    window.setTimeout(() => {
      const el = rootRef.current;
      if (!el || !el.children.length) return;
      const content = [...el.children].reduce((sum, c) => sum + c.scrollHeight, 0);
      const gaps = 8 * (el.children.length - 1);
      // +24:浮窗自身 2px 边框 + 窗口四边各 2px 透明余量,扣除后刚好不内滚
      void islandPopupFit(content + gaps + 24).catch(() => {});
    }, 30);
  };

  const refresh = async (k: IslandPopupKind | null = kindRef.current) => {
    if (!k) return;
    try {
      if (k === 'stash') setStash(await islandStashList());
      else if (k === 'pins') setPins(await islandPinsList());
      else setActions(await islandActions());
    } catch {
      /* 后端短暂不可用时保留旧数据 */
    }
    fitSoon();
  };

  // 后端切换内容 + 数据变更推送
  useEffect(() => {
    const onKind = listen<{ kind: IslandPopupKind }>('island://popup', (e) => {
      kindRef.current = e.payload.kind;
      setClosing(false);
      setKind(e.payload.kind);
      void refresh(e.payload.kind);
    });
    const onUpdate = listen('island://update', () => void refresh());
    const onClose = listen('island://popup-close', () => setClosing(true));
    const onHold = listen('island://hold', () => {
      if (closeTimer.current) window.clearTimeout(closeTimer.current);
    });
    return () => {
      void onKind.then((f) => f());
      void onUpdate.then((f) => f());
      void onClose.then((f) => f());
      void onHold.then((f) => f());
    };
  }, []);

  // 主题跟随主窗
  useIslandTheme();

  // 拖入:快捷浮窗里加磁贴,其它一律进中转站(副本)
  useEffect(() => {
    const un = getCurrentWebview().onDragDropEvent((e) => {
      const p = e.payload;
      if (p.type !== 'drop' || !p.paths.length) return;
      if (kindRef.current === 'pins') {
        void Promise.all(
          p.paths.map((path) => islandPinsAdd(baseName(path), path, 'path').catch(() => 0)),
        ).finally(() => void refresh());
        return;
      }
      void islandDropPaths(p.paths)
        .then(() => void refresh())
        .catch(() => {});
    });
    return () => {
      void un.then((f) => f());
    };
  }, []);

  /** 离开浮窗后延时收起;移回横条时对方会 hold 取消。 */
  const leaveLater = () => {
    if (closeTimer.current) window.clearTimeout(closeTimer.current);
    closeTimer.current = window.setTimeout(() => void islandPopupHide().catch(() => {}), 200);
  };

  if (!kind) return null;

  return (
    <div
      ref={rootRef}
      className={`island-popup${closing ? ' is-closing' : ''}`}
      onMouseEnter={() => {
        if (closeTimer.current) window.clearTimeout(closeTimer.current);
        void islandPopupHold().catch(() => {});
      }}
      onMouseLeave={leaveLater}
    >
      {kind === 'stash' && <IslandStash items={stash} onChanged={() => void refresh()} />}
      {kind === 'pins' && <IslandPins pins={pins} onChanged={() => void refresh()} />}
      {kind === 'tasks' && (
        <IslandActionsPanel actions={actions} onChanged={() => void refresh()} />
      )}
    </div>
  );
}
