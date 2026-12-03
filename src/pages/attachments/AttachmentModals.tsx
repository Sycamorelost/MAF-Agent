//! 附件中心浮层:统一预览、批量清理确认弹窗。
//!
//! 预览不再按图片/文本/媒体各写一套:一律交给 PreviewHost(与消息内卡片、
//! 附件中心导入预览共用同一入口),只有缺少 asset_id 时才退回已解析文本。

import { IconX } from '../../components/icons';
import { PreviewHost } from '../../components/preview/PreviewHost';
import type { PreviewTarget } from '../../lib/preview/types';

/** 统一预览弹层:有 asset_id 走 PreviewHost,否则展示已解析文本。 */
export function AttachmentPreviewModal({
  name,
  target,
  fallbackText,
  onClose,
}: {
  name: string;
  target: PreviewTarget | null;
  fallbackText?: string | null;
  onClose: () => void;
}) {
  return (
    <div className="att-modal-mask" onClick={onClose}>
      <div
        className="att-modal att-preview"
        onClick={(ev) => ev.stopPropagation()}
        style={{ width: 'min(760px, 94vw)', maxHeight: '82vh' }}
      >
        <div className="att-modal-head">
          <span className="t" title={name}>
            {name}
          </span>
          <button onClick={onClose} title="关闭">
            <IconX size={14} />
          </button>
        </div>
        <div className="att-modal-body att-preview-body">
          {target ? (
            <PreviewHost target={target} level="docked" />
          ) : fallbackText ? (
            <pre style={{ margin: 0, whiteSpace: 'pre-wrap', wordBreak: 'break-word' }}>{fallbackText}</pre>
          ) : (
            <div className="att-prev-empty">该附件没有可预览的内容(可能已丢失或格式不支持)。</div>
          )}
        </div>
      </div>
    </div>
  );
}

/** 批量清理确认:清理期间禁止关闭,避免误操作后无法看到结果。 */
export function ConfirmBatchModal({
  count,
  deleting,
  onCancel,
  onConfirm,
}: {
  count: number;
  deleting: boolean;
  onCancel: () => void;
  onConfirm: () => void;
}) {
  return (
    <div
      className="att-modal-mask"
      onClick={() => {
        if (!deleting) onCancel();
      }}
    >
      <div className="att-modal att-confirm" onClick={(ev) => ev.stopPropagation()}>
        <div className="att-modal-head">
          <span className="t">批量清理确认</span>
          <button onClick={onCancel} disabled={deleting} title="关闭">
            <IconX size={14} />
          </button>
        </div>
        <div className="att-confirm-body">
          <p>
            将删除 <b>{count}</b> 个附件引用;磁盘文件在无其他引用时一并清理。
          </p>
          <p className="hint">删除后不可恢复,可分批操作,失败的条目会保留在列表中。</p>
        </div>
        <div className="att-modal-foot">
          <span className="sp" />
          <button className="att-btn" onClick={onCancel} disabled={deleting}>
            取消
          </button>
          <button className="att-btn danger" onClick={onConfirm} disabled={deleting}>
            {deleting ? '清理中…' : `确认删除 ${count} 个`}
          </button>
        </div>
      </div>
    </div>
  );
}
