import {
  Fragment,
  useCallback,
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
  type CSSProperties,
  type ReactNode,
} from 'react';
import { createPortal } from 'react-dom';

import { usePinMenu } from './composer/usePinMenu';
import { IconCheck, IconChevronDown } from './icons';

export interface DropdownItem {
  key: string;
  label: string;
  /** 次要说明(灰色,行尾或换行) */
  hint?: string;
  /** 选中态(单选场景) */
  checked?: boolean;
  disabled?: boolean;
  icon?: ReactNode;
  /** 分组标签:与上一项分组不同时插入一行分组标题(不参与键盘索引) */
  group?: string;
}

interface Props {
  /** 触发按钮内容(文字或图标) */
  label: ReactNode;
  items: DropdownItem[];
  onSelect: (key: string) => void;
  title?: string;
  ariaLabel?: string;
  align?: 'left' | 'right';
  className?: string;
  triggerClassName?: string;
  /** 面板最小宽度(px,按 ui-scale 缩放) */
  minWidth?: number;
  emptyText?: string;
  /** 是否显示右侧箭头;图标触发按钮应关闭 */
  showChevron?: boolean;
}

/**
 * 主题化下拉菜单:替代原生 `<select>`。
 *
 * - 深/浅色主题共用 token,无原生控件外观;
 * - 面板 Portal 到 body 并用 fixed 定位(见 usePinMenu),窗口边缘自动翻转/限高,不被容器裁切;
 * - 键盘可达:Enter/Space/↑↓ 打开并移动,Enter 选中,Esc 关闭;
 * - 点击外部或选择后关闭;面板超高时内部滚动。
 */
export function Dropdown({
  label,
  items,
  onSelect,
  title,
  ariaLabel,
  align = 'left',
  className = '',
  triggerClassName = '',
  minWidth = 160,
  emptyText = '没有可选项',
  showChevron = true,
}: Props) {
  const [open, setOpen] = useState(false);
  const [active, setActive] = useState(0);
  const rootRef = useRef<HTMLDivElement>(null);
  const panelRef = useRef<HTMLDivElement>(null);
  const listId = useId();
  const { pos } = usePinMenu(open, rootRef, panelRef, {
    minHeight: 120,
    fallbackWidth: minWidth,
    align,
  });
  /** 首帧定位完成前隐藏面板,避免先在默认坐标闪现 */
  const [positioned, setPositioned] = useState(false);
  useLayoutEffect(() => {
    setPositioned(open);
  }, [open]);

  const close = useCallback(() => setOpen(false), []);

  useEffect(() => {
    if (!open) return;
    const onDocDown = (e: PointerEvent) => {
      const t = e.target as Node;
      // Portal 后面板不再是触发按钮的子节点,两处都要判断
      if (rootRef.current?.contains(t) || panelRef.current?.contains(t)) return;
      close();
    };
    document.addEventListener('pointerdown', onDocDown);
    return () => document.removeEventListener('pointerdown', onDocDown);
  }, [open, close]);

  useEffect(() => {
    if (!open) return;
    const idx = items.findIndex((i) => i.checked && !i.disabled);
    setActive(idx >= 0 ? idx : Math.max(0, items.findIndex((i) => !i.disabled)));
    // 打开时把焦点移入面板,便于键盘操作
    const t = window.setTimeout(() => panelRef.current?.focus(), 0);
    return () => window.clearTimeout(t);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open]);

  const choose = (item: DropdownItem) => {
    if (item.disabled) return;
    setOpen(false);
    onSelect(item.key);
  };

  const move = (dir: 1 | -1) => {
    if (items.length === 0) return;
    let i = active;
    for (let n = 0; n < items.length; n += 1) {
      i = (i + dir + items.length) % items.length;
      if (!items[i].disabled) {
        setActive(i);
        return;
      }
    }
  };

  const onTriggerKey = (e: React.KeyboardEvent) => {
    if (e.key === 'ArrowDown' || e.key === 'Enter' || e.key === ' ') {
      e.preventDefault();
      setOpen(true);
    }
  };

  const onPanelKey = (e: React.KeyboardEvent) => {
    if (e.key === 'Escape') {
      e.preventDefault();
      close();
      return;
    }
    if (e.key === 'ArrowDown') {
      e.preventDefault();
      move(1);
      return;
    }
    if (e.key === 'ArrowUp') {
      e.preventDefault();
      move(-1);
      return;
    }
    if (e.key === 'Enter') {
      e.preventDefault();
      const item = items[active];
      if (item) choose(item);
    }
  };

  const popStyle: CSSProperties = {
    minWidth: `calc(${minWidth}px * var(--ui-scale))`,
    top: pos.top,
    bottom: pos.bottom,
    left: pos.left,
    maxHeight: pos.maxHeight,
    visibility: positioned ? undefined : 'hidden',
  };

  return (
    <div className={`dd ${className}`} ref={rootRef}>
      <button
        type="button"
        className={`dd-trigger${showChevron ? '' : ' is-icon'} ${triggerClassName}`}
        title={title}
        aria-label={ariaLabel}
        aria-haspopup="menu"
        aria-expanded={open}
        aria-controls={open ? listId : undefined}
        onClick={() => setOpen((v) => !v)}
        onKeyDown={onTriggerKey}
      >
        <span className="dd-label">{label}</span>
        {showChevron && <IconChevronDown size={12} />}
      </button>
      {open &&
        createPortal(
          <div
            id={listId}
            ref={panelRef}
            className="dd-pop is-fixed"
            style={popStyle}
            role="menu"
            tabIndex={-1}
            onKeyDown={onPanelKey}
          >
            {items.length === 0 ? (
              <div className="dd-empty">{emptyText}</div>
            ) : (
              items.map((item, i) => (
                <Fragment key={item.key}>
                  {item.group && item.group !== items[i - 1]?.group && (
                    <div className="dd-group" role="presentation">{item.group}</div>
                  )}
                  <button
                    type="button"
                    role="menuitemradio"
                    aria-checked={!!item.checked}
                    disabled={item.disabled}
                    className={`dd-item${i === active ? ' is-active' : ''}${item.checked ? ' is-checked' : ''}`}
                    onMouseEnter={() => !item.disabled && setActive(i)}
                    onClick={() => choose(item)}
                  >
                    {item.icon && <span className="dd-icon">{item.icon}</span>}
                    <span className="dd-text">
                      <span className="dd-main">{item.label}</span>
                      {item.hint && <span className="dd-hint">{item.hint}</span>}
                    </span>
                    {item.checked && <IconCheck size={12} />}
                  </button>
                </Fragment>
              ))
            )}
          </div>,
          document.body,
        )}
    </div>
  );
}
