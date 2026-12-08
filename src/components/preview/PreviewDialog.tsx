import { useEffect, useRef, type ReactNode } from 'react';
import { createPortal } from 'react-dom';
import { IconX } from '../icons';

/**
 * 统一预览弹窗外壳(纯模态层,不关心预览内容)。
 *
 * 关键点:必须 Portal 到 document.body。
 * 会话消息列表使用虚拟滚动,虚拟项自带 `contain: layout style`,
 * 会让内部 `position: fixed` 以消息项为包含块,导致弹层被定位到消息中间。
 * 挂到 body 后,弹层始终相对窗口居中,与消息长度/滚动位置无关。
 */
export function PreviewDialog({
  label,
  title,
  onClose,
  children,
}: {
  /** 无障碍名称(aria-label),不显示在界面上 */
  label: string;
  /** 可选标题条;不传则由内容自己展示文件名 */
  title?: string;
  onClose: () => void;
  children: ReactNode;
}) {
  const panelRef = useRef<HTMLDivElement | null>(null);
  // 用 ref 持有最新回调,避免父组件每次 render 重建函数导致副作用反复重跑
  const closeRef = useRef(onClose);
  closeRef.current = onClose;

  const canPortal = typeof document !== 'undefined' && !!document.body;

  useEffect(() => {
    if (typeof document === 'undefined' || !document.body) return;
    const prevOverflow = document.body.style.overflow;
    const prevFocus = document.activeElement as HTMLElement | null;
    // 模态期间锁背景滚动,避免滚轮穿透到消息列表
    document.body.style.overflow = 'hidden';
    panelRef.current?.focus();

    const onKeyDown = (ev: KeyboardEvent) => {
      if (ev.key !== 'Escape') return;
      // 捕获阶段拦下 Esc:模态打开时只关闭弹窗,不再触发侧栏折叠等全局快捷键
      ev.stopImmediatePropagation();
      closeRef.current();
    };
    // 必须用 capture:侧栏/App 的 Esc 监听是气泡阶段,晚于本监听执行会误折叠侧栏
    window.addEventListener('keydown', onKeyDown, true);

    return () => {
      window.removeEventListener('keydown', onKeyDown, true);
      document.body.style.overflow = prevOverflow;
      // 关闭后焦点回到触发卡片,键盘操作不会掉到 body
      prevFocus?.focus?.();
    };
  }, []);

  const node = (
    <div
      className="pv-dialog-backdrop"
      onMouseDown={(ev) => {
        if (ev.target === ev.currentTarget) onClose();
      }}
    >
      <div
        ref={panelRef}
        className={`pv-dialog${title ? ' has-head' : ''}`}
        role="dialog"
        aria-modal="true"
        aria-label={label}
        tabIndex={-1}
      >
        {title && (
          <div className="pv-dialog-head">
            <span className="pv-dialog-title" title={title}>
              {title}
            </span>
          </div>
        )}
        <button
          type="button"
          className="pv-dialog-x"
          aria-label="关闭预览"
          title="关闭预览"
          onClick={onClose}
        >
          <IconX size={14} />
        </button>
        <div className="pv-dialog-body">{children}</div>
      </div>
    </div>
  );

  // node 环境(如 renderToStaticMarkup 测试)没有 document,退回内联渲染
  return canPortal ? createPortal(node, document.body) : node;
}
