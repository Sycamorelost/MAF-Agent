import type { ReactNode } from 'react';

export interface ChipProps {
  children: ReactNode;
  /** 选中态（追加 `.on`，与按钮视觉一致） */
  active?: boolean;
  title?: string;
  onClick?: () => void;
}

/** 轻量标签：复用 `.chip` 度量（styles/_tokens/components.css），可点可选。 */
export function Chip({ children, active = false, title, onClick }: ChipProps) {
  const className = `chip${active ? ' on' : ''}`;
  if (!onClick) {
    return <span className={className}>{children}</span>;
  }
  return (
    <button
      type="button"
      className={className}
      title={title}
      aria-pressed={active}
      onClick={onClick}
    >
      {children}
    </button>
  );
}
