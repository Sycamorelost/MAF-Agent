/** W2.6 崩溃日志与诊断包卡片:本地生成、自动脱敏,不联网。 */

import { useState } from 'react';
import { createDiagnosticsBundle, type DiagnosticsBundle } from '../../lib/ipc/diagnostics';

function formatSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / 1024 / 1024).toFixed(1)} MB`;
}

function errText(err: unknown): string {
  return err instanceof Error ? err.message : String(err);
}

export interface DiagnosticsCardViewProps {
  creating?: boolean;
  result?: DiagnosticsBundle | null;
  error?: string | null;
  onCreate?: () => void;
}

/** 纯展示部分(便于静态渲染测试)。 */
export function DiagnosticsCardView({
  creating = false,
  result = null,
  error = null,
  onCreate,
}: DiagnosticsCardViewProps) {
  return (
    <div className="set-card">
      <div className="set-card-h">崩溃日志与诊断包</div>
      <div className="set-card-b">
        <p className="set-desc">
          生成 zip 诊断包反馈问题:只含版本/系统信息、白名单设置与日志尾部,发送前自动脱敏,
          不含密钥、附件与会话正文。
        </p>
        {error && <div className="set-hint">生成失败:{error}</div>}
        {result && (
          <div className="set-hint">
            {`已生成 ${result.name}(${formatSize(result.bytes)} · ${result.files} 个文件 · 脱敏 ${result.redactions} 处)`}
          </div>
        )}
        <div className="mcp-foot" style={{ marginTop: 10 }}>
          <button className="btn" disabled={creating} onClick={onCreate}>
            {creating ? '正在生成…' : '生成诊断包'}
          </button>
        </div>
      </div>
    </div>
  );
}

/** 设置页入口:全部本地完成,无后台任务。 */
export function DiagnosticsCard() {
  const [creating, setCreating] = useState(false);
  const [result, setResult] = useState<DiagnosticsBundle | null>(null);
  const [error, setError] = useState<string | null>(null);

  async function create() {
    setCreating(true);
    setError(null);
    try {
      setResult(await createDiagnosticsBundle());
    } catch (err) {
      setError(errText(err));
    } finally {
      setCreating(false);
    }
  }

  return (
    <DiagnosticsCardView creating={creating} result={result} error={error} onCreate={() => void create()} />
  );
}
