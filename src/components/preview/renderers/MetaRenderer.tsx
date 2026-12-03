import type { PreviewDescriptor } from '../../../lib/preview/types';
import { formatBytes } from '../../../lib/format';

interface Props {
  descriptor: PreviewDescriptor;
  reason?: string;
}

/** meta —— 不可读/不支持格式,展示元数据 + 降级原因。 */
export function MetaRenderer({ descriptor, reason }: Props) {
  return (
    <div className="pv-meta">
      <div className="pv-meta-name">{descriptor.name}</div>
      <div className="pv-meta-grid">
        <Row label="类型" value={descriptor.mime} />
        <Row label="大小" value={formatBytes(descriptor.size)} />
        <Row label="来源" value={descriptor.kind} />
        <Row label="Renderer" value={descriptor.renderer} />
      </div>
      {(reason || descriptor.warnings.length > 0) && (
        <div className="pv-meta-reasons">
          {reason && <div className="pv-meta-reason">{reason}</div>}
          {descriptor.warnings.map((w: string, i: number) => (
            <div key={i} className="pv-meta-warn">⚠ {w}</div>
          ))}
        </div>
      )}
      <div className="pv-meta-actions">
        可用操作: {descriptor.available_actions.join(', ') || '(无)'}
      </div>
    </div>
  );
}

function Row({ label, value }: { label: string; value: string }) {
  return (
    <div className="pv-meta-row">
      <span className="pv-meta-label">{label}</span>
      <span className="pv-meta-value">{value}</span>
    </div>
  );
}
