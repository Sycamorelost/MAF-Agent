/** W2.5 可选数据加密卡片:默认关闭,只覆盖记忆条目正文,开关可逆。 */

import { useEffect, useState } from 'react';
import {
  encryptionSettingsGet,
  encryptionSettingsSave,
  type EncryptionStatus,
} from '../../lib/ipc/encryption';

function errText(err: unknown): string {
  return err instanceof Error ? err.message : String(err);
}

export interface EncryptionCardViewProps {
  status: EncryptionStatus | null;
  enabled: boolean;
  saving?: boolean;
  message?: string | null;
  error?: string | null;
  onToggle?: (enabled: boolean) => void;
  onSave?: () => void;
}

/** 纯展示部分(便于静态渲染测试)。 */
export function EncryptionCardView({
  status,
  enabled,
  saving = false,
  message = null,
  error = null,
  onToggle,
  onSave,
}: EncryptionCardViewProps) {
  return (
    <div className="set-card">
      <div className="set-card-h">
        数据加密
        <span className="st">{enabled ? '已开启' : '已关闭'}</span>
      </div>
      <div className="set-card-b">
        <p className="set-desc">
          开启后,记忆条目的正文以密文落盘(Windows 由系统按当前用户托管密钥,其他平台用
          AES-256-GCM)。关闭后恢复明文;已有密文在关闭后仍可正常读取。
        </p>
        <div className="set-row">
          <div className="lbl">记忆正文加密</div>
          <div>
            <label>
              <input
                type="checkbox"
                checked={enabled}
                disabled={saving}
                onChange={(e) => onToggle?.(e.target.checked)}
              />{' '}
              启用
            </label>
            <span className="set-desc" style={{ marginLeft: 8 }}>
              {status ? `已加密 ${status.encrypted} / ${status.total} 条记忆` : '正在读取状态…'}
            </span>
          </div>
        </div>
        <p className="set-desc">
          注意:渲染副本 memory.md、导出的文件与附件不在加密范围内;密钥由系统托管, 更换 Windows
          用户后旧密文无法解密。
        </p>
        {error && <div className="set-hint">操作失败:{error}</div>}
        {message && <div className="set-hint">{message}</div>}
        <div className="mcp-foot" style={{ marginTop: 10 }}>
          <button className="btn" disabled={saving || !status} onClick={onSave}>
            {saving ? '正在处理…' : '保存设置'}
          </button>
        </div>
      </div>
    </div>
  );
}

/** 设置页入口:默认关闭,切换时由后端同步既有记忆字段。 */
export function EncryptionCard() {
  const [status, setStatus] = useState<EncryptionStatus | null>(null);
  const [enabled, setEnabled] = useState(false);
  const [saving, setSaving] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    void encryptionSettingsGet()
      .then((next) => {
        if (cancelled) return;
        setStatus(next);
        setEnabled(next.enabled);
      })
      .catch((err: unknown) => {
        if (!cancelled) setError(errText(err));
      });
    return () => {
      cancelled = true;
    };
  }, []);

  async function save() {
    setSaving(true);
    setError(null);
    setMessage(null);
    try {
      const next = await encryptionSettingsSave({ enabled });
      setStatus(next);
      setEnabled(next.enabled);
      setMessage(next.enabled ? '已开启加密,既有记忆正文已加密' : '已关闭加密,记忆正文已还原为明文');
    } catch (err) {
      setError(errText(err));
    } finally {
      setSaving(false);
    }
  }

  return (
    <EncryptionCardView
      status={status}
      enabled={enabled}
      saving={saving}
      message={message}
      error={error}
      onToggle={setEnabled}
      onSave={() => void save()}
    />
  );
}
