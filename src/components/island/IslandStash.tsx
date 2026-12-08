/** 文件中转:纯图标网格 + 拖入落点 + 右键菜单 + 拖出即系统拖放。
 *
 * 交互约定:
 * - 拖到状态岛任意位置 → 复制一份进中转站(源文件不动),落到快捷浮层里则加为快捷方式;
 * - 站内图标按住拖动 → 交给系统拖放,可放到任意目标(不弹任何确认框);
 *   平台不支持时回退成移到桌面;
 * - 右键 → 打开 / 定位副本 / 定位源文件 / 移除;双击直接打开。
 */
import { useRef, useState } from 'react';

import { ContextMenu, type MenuItem } from '../ContextMenu';
import {
  islandStashDrag,
  islandStashOpen,
  islandStashReveal,
  islandStashRevealSource,
  islandStashRemove,
  islandPickFiles,
  islandOpenStashDir,
  islandStashClear,
  type StashItem,
} from '../../lib/ipc/island';
import { ArchiveIcon, FolderIcon, KindIcon, PlusIcon, TrashIcon } from './IslandGlyphs';

interface Props {
  items: StashItem[];
  /** 站内数据变化后回调父组件刷新。 */
  onChanged: () => void;
}

export default function IslandStash({ items, onChanged }: Props) {
  const [menu, setMenu] = useState<{ x: number; y: number; item: StashItem } | null>(null);
  /** 按下的起点,位移 ≥6px 才算开始拖动。 */
  const press = useRef<{ id: number; x: number; y: number } | null>(null);

  /** 拖出即系统拖放:落点由用户决定。 */
  const startDrag = (id: number) => {
    press.current = null;
    void islandStashDrag(id).catch(() => {});
  };

  const run = (p: Promise<unknown>) => {
    void p.catch(() => {}).finally(onChanged);
  };

  const menuItems = (it: StashItem): MenuItem[] => {
    const items: MenuItem[] = [
      {
        key: 'open',
        label: '打开',
        icon: <KindIcon kind={it.kind} />,
        onClick: () => run(islandStashOpen(it.id)),
      },
      { key: 'd1', divider: true },
      {
        key: 'reveal',
        label: '定位副本',
        onClick: () => run(islandStashReveal(it.id)),
      },
    ];
    if (it.source_path) {
      items.push({
        key: 'reveal-source',
        label: '定位源文件',
        onClick: () => run(islandStashRevealSource(it.id)),
      });
    }
    items.push({
      key: 'remove',
      label: '从站内移除',
      danger: true,
      onClick: () => run(islandStashRemove(it.id)),
    });
    return items;
  };

  const onPointerDown = (e: React.PointerEvent, it: StashItem) => {
    if (e.button !== 0) return;
    press.current = { id: it.id, x: e.clientX, y: e.clientY };
  };

  const onPointerMove = (e: React.PointerEvent) => {
    const p = press.current;
    if (!p) return;
    if (Math.hypot(e.clientX - p.x, e.clientY - p.y) < 6) return;
    startDrag(p.id);
  };

  const add = async () => {
    await islandPickFiles().catch(() => 0);
    onChanged();
  };

  return (
    <>
      <div className="island-head">
        <span className="island-head-title">中转</span>
        <span className="island-count">{items.length}</span>
        <span className="island-spacer" />
        <button className="island-ico-btn" title="加入文件" onClick={() => void add()}>
          <PlusIcon />
        </button>
        <button
          className="island-ico-btn"
          title="中转文件夹"
          onClick={() => void islandOpenStashDir().catch(() => {})}
        >
          <FolderIcon />
        </button>
        <button
          className="island-ico-btn is-danger"
          title="清空中转"
          disabled={!items.length}
          onClick={() => run(islandStashClear())}
        >
          <TrashIcon />
        </button>
      </div>

      <ul className="island-grid">
        {items.map((it) => (
          <li
            key={it.id}
            className="island-tile"
            title={`${it.name}\n来源:${it.source_path || '未知'}`}
            onPointerDown={(e) => onPointerDown(e, it)}
            onPointerMove={onPointerMove}
            onPointerUp={() => {
              press.current = null;
            }}
            onPointerCancel={() => {
              press.current = null;
            }}
            onContextMenu={(e) => {
              e.preventDefault();
              e.stopPropagation();
              setMenu({ x: e.clientX, y: e.clientY, item: it });
            }}
            onDoubleClick={() => run(islandStashOpen(it.id))}
          >
            <KindIcon kind={it.kind} size={28} />
            <span className="island-tile-name">{it.name}</span>
          </li>
        ))}
        {items.length === 0 && (
          <li className="island-empty">
            <ArchiveIcon />
          </li>
        )}
      </ul>

      {menu && (
        <ContextMenu x={menu.x} y={menu.y} items={menuItems(menu.item)} onClose={() => setMenu(null)} />
      )}
    </>
  );
}
