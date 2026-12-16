/** W6 D-01 版本历史设置:自动快照默认关闭,保留份数与最短间隔可配置。 */

import { useEffect, useState } from 'react';
import { docVersionSettingsGet, docVersionSettingsSave, type VersionConfig } from '../../lib/ipc/docVersions';

function errText(err: unknown): string {
  return err instanceof Error ? err.message : String(err);
}

export function VersionHistoryCard() {
  const [cfg, setCfg] = useState<VersionConfig | null>(null);
  const [saving, setSaving] = useState(false);
  const [message, setMessage] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    docVersionSettingsGet()
      .then((next) => {
        if (!cancelled) setCfg(next);
      })
      .catch((err: unknown) => {
        if (!cancelled) setError(errText(err));
      });
    return () => {
      cancelled = true;
    };
  }, []);

  async function save() {
    if (!cfg) return;
    setSaving(true);
    setError(null);
    setMessage(null);
    try {
      setCfg(await docVersionSettingsSave(cfg));
      setMessage('版本设置已保存');
    } catch (err) {
      setError(errText(err));
    } finally {
      setSaving(false);
    }
  }

  return (
    <>
      <p className="set-desc">
        为笔记与文本产物(md/txt/html 等)保留本地版本快照。快照只存本机 data/versions/,
        不联网;恢复前会先自动保存当前内容,校验失败不会覆盖原文件。默认关闭自动快照,
        关闭时仍可在笔记/产物页手动「保存当前版本」。
      </p>
      {error && <p className="set-desc">操作失败:{error}</p>}
      {message && <p className="set-hint">{message}</p>}
      {cfg && (
        <div className="set-card">
          <div className="set-card-h">版本历史</div>
          <div className="set-card-b">
            <div className="set-row">
              <div className="lbl">自动快照</div>
              <div>
                <label>
                  <input
                    type="checkbox"
                    checked={cfg.auto_snapshot}
                    onChange={(e) => setCfg({ ...cfg, auto_snapshot: e.target.checked })}
                  />{' '}
                  保存笔记时自动生成版本
                </label>
                <span className="set-desc backup-inline">
                  默认关闭;开启后按时间与体积节流,避免频繁快照
                </span>
              </div>
            </div>
            <div className="set-row">
              <div className="lbl">保留份数</div>
              <div>
                <input
                  className="pg-field num"
                  type="number"
                  min={1}
                  max={200}
                  value={cfg.keep}
                  onChange={(e) => setCfg({ ...cfg, keep: Number(e.target.value) || 1 })}
                />
                <span className="set-desc backup-inline">
                  每个文档保留的版本数,超出后删除最旧快照
                </span>
              </div>
            </div>
            <div className="set-row">
              <div className="lbl">最短间隔</div>
              <div>
                <input
                  className="pg-field num"
                  type="number"
                  min={1}
                  max={1440}
                  value={cfg.min_interval_minutes}
                  onChange={(e) =>
                    setCfg({
                      ...cfg,
                      min_interval_minutes: Number(e.target.value) || 1,
                    })
                  }
                />
                <span className="set-desc backup-inline">
                  分钟;间隔内的改动仅在体积变化超过 8KB 时补快照
                </span>
              </div>
            </div>
            <div className="set-actions backup-actions">
              <span className="sp" />
              <button className="btn-primary" disabled={saving} onClick={() => void save()}>
                {saving ? '正在保存…' : '保存设置'}
              </button>
            </div>
          </div>
        </div>
      )}
    </>
  );
}
