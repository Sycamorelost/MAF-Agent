/**
 * 应用内确认对话框 —— 替代 window.confirm(Tauri/WebView 环境下原生确认框的
 * 显示时机与调用返回值可能不同步,导致"先执行后确认")。
 * 复用 .dialog-mask / .dialog 样式,不新增色值。
 */
import { useEffect, useState } from 'react';

export function ConfirmDialog({
  title,
  message,
  confirmText = '确认',
  cancelText = '取消',
  extraText,
  danger = false,
  busy = false,
  rememberLabel,
  onConfirm,
  onExtra,
  onCancel,
}: {
  title: string;
  message: string;
  confirmText?: string;
  cancelText?: string;
  /** 第三个动作(如「插入对话框」),不传则只显示两个按钮 */
  extraText?: string;
  danger?: boolean;
  busy?: boolean;
  /** 复选框文案,不传则不渲染「记住我的选择」 */
  rememberLabel?: string;
  onConfirm: (remember: boolean) => void;
  onExtra?: (remember: boolean) => void;
  onCancel: () => void;
}) {
  const [remember, setRemember] = useState(false);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onCancel();
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [onCancel]);

  return (
    <div className="dialog-mask" onClick={onCancel}>
      <div
        className="dialog"
        style={{ width: 'min(420px, 92vw)' }}
        onClick={(e) => e.stopPropagation()}
      >
        <div className="dialog-head">
          {title}
        </div>
        <div className="dialog-body" style={{ padding: 'var(--space-3) var(--pad-x)' }}>
          <div
            style={{
              fontSize: 'var(--font-body)',
              color: 'var(--text-2)',
              lineHeight: 1.6,
              whiteSpace: 'pre-wrap',
            }}
          >
            {message}
          </div>
          {rememberLabel && (
            <label className="dialog-remember">
              <input
                type="checkbox"
                checked={remember}
                onChange={(e) => setRemember(e.target.checked)}
              />
              <span>{rememberLabel}</span>
            </label>
          )}
        </div>
        <div className="dialog-foot" style={{ justifyContent: 'flex-end' }}>
          <button className="btn btn-ghost" disabled={busy} onClick={onCancel}>
            {cancelText}
          </button>
          {extraText && (
            <button className="btn" disabled={busy} onClick={() => onExtra?.(remember)}>
              {extraText}
            </button>
          )}
          <button
            className="btn btn-primary"
            disabled={busy}
            onClick={() => onConfirm(remember)}
            style={danger ? { background: 'var(--warn)', borderColor: 'var(--warn)' } : undefined}
          >
            {busy ? '处理中…' : confirmText}
          </button>
        </div>
      </div>
    </div>
  );
}
