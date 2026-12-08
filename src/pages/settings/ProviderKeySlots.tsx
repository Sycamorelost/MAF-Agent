import * as ipc from '../../lib/ipc';
import { IconTrash } from '../../components/icons';

/** 多 Key 槽位与轮换配置(从 ProviderSettingsCard 拆出)。 */
export function ProviderKeySlots({
  slots,
  rot,
  onPatchSlot,
  onDeleteSlot,
  onPatchRotation,
}: {
  slots: ipc.KeySlotView[];
  rot: ipc.RotationConfig;
  onPatchSlot: (
    slot: number,
    patch: { label?: string; enabled?: boolean; weight?: number; priority?: number },
  ) => void;
  onDeleteSlot: (slot: number) => void;
  onPatchRotation: (patch: {
    enabled?: boolean;
    cooldown_secs?: number;
    supports_stream_options?: boolean;
  }) => void;
}) {
  if (slots.length === 0) return null;
  return (
    <div className="key-slots">
      <div className="key-slots-h">
        多 Key 轮换
        <button
          className={`mcard-toggle${rot.enabled ? ' on' : ''}`}
          onClick={() => onPatchRotation({ enabled: !rot.enabled })}
        >
          <span className="dot" />
          {rot.enabled ? '已启用' : '已停用'}
        </button>
        <label className="cool-num">
          限流冷却
          <input
            className="pg-field num"
            type="number"
            min={1}
            max={3600}
            defaultValue={rot.cooldown_secs}
            onBlur={(e) => {
              const v = parseInt(e.target.value, 10);
              if (Number.isFinite(v)) {
                onPatchRotation({ cooldown_secs: Math.min(3600, Math.max(1, v)) });
              }
            }}
          />
          秒
        </label>
        <span className="sp" />
        <button
          className={`mcard-toggle${rot.supports_stream_options ? ' on' : ''}`}
          title="中转站不认 stream_options 时关闭(关闭后无法采集精确 Token 用量)"
          onClick={() =>
            onPatchRotation({ supports_stream_options: !rot.supports_stream_options })
          }
        >
          <span className="dot" />
          兼容 stream_options
        </button>
      </div>
      {slots.map((s) => (
        <div className="key-slot" key={s.slot}>
          <span className="idx">#{s.slot}</span>
          <input
            className="pg-field"
            defaultValue={s.label}
            placeholder="备注"
            spellCheck={false}
            onBlur={(e) => {
              const v = e.target.value.trim();
              if (v !== s.label) onPatchSlot(s.slot, { label: v });
            }}
          />
          <label className="slot-num" title="权重:相对流量份额,越大承担越多请求">
            权重
            <input
              className="pg-field num"
              type="number"
              min={1}
              max={50}
              defaultValue={s.weight}
              onBlur={(e) => {
                const v = parseInt(e.target.value, 10);
                if (Number.isFinite(v) && v !== s.weight) {
                  onPatchSlot(s.slot, { weight: Math.min(50, Math.max(1, v)) });
                }
              }}
            />
          </label>
          <label className="slot-num" title="优先级:越大越先使用,高优先级全冷却时才降级">
            优先级
            <input
              className="pg-field num"
              type="number"
              min={0}
              max={99}
              defaultValue={s.priority}
              onBlur={(e) => {
                const v = parseInt(e.target.value, 10);
                if (Number.isFinite(v) && v !== s.priority) {
                  onPatchSlot(s.slot, { priority: Math.min(99, Math.max(0, v)) });
                }
              }}
            />
          </label>
          <code className="key-mask">{s.masked ?? '—'}</code>
          {s.cooldown_remaining > 0 && <span className="cool">冷却 {s.cooldown_remaining}s</span>}
          <button
            className={`mcard-toggle${s.enabled ? ' on' : ''}`}
            onClick={() => onPatchSlot(s.slot, { enabled: !s.enabled })}
          >
            <span className="dot" />
            {s.enabled ? '启用' : '停用'}
          </button>
          <button className="prov-del" title="删除该 Key" onClick={() => onDeleteSlot(s.slot)}>
            <IconTrash size={13} />
          </button>
        </div>
      ))}
      <div className="set-hint" style={{ marginTop: 'var(--space-2)' }}>
        仅在初始请求被限流/报错且尚未输出内容时切换到下一把 Key;已开始输出则保持当前 Key。
        权重影响流量份额,优先级高的 Key 优先使用。
        若另一个 Provider 的 base_url 与本服务商一致、且同样启用了轮换,其 Key 会自动并入同一编组共享轮换。
      </div>
    </div>
  );
}
