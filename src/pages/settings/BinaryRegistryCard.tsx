/** W2.3 本地 MCP 二进制登记卡片:展示路径/版本/哈希与 npx 版本锁定。 */

import { useEffect, useState } from 'react';
import {
  mcpBinaryRegistry,
  mcpPinNpx,
  mcpScanBinaries,
  type BinaryEntry,
  type BinaryRegistryView,
} from '../../lib/ipc/mcp';

const STATUS_TEXT: Record<BinaryEntry['status'], string> = {
  ok: '正常',
  missing: '未找到命令',
  unreadable: '无法读取',
  hash_changed: '哈希已变化',
};

function shortHash(hash: string): string {
  return hash ? hash.slice(0, 12) : '-';
}

export interface BinaryRegistryListProps {
  view: BinaryRegistryView;
  scanning?: boolean;
  busyServer?: string | null;
  onScan?: () => void;
  onPin?: (server: string) => void;
}

export function BinaryRegistryList({
  view,
  scanning = false,
  busyServer = null,
  onScan,
  onPin,
}: BinaryRegistryListProps) {
  const abnormal = view.servers.filter((s) => s.status !== 'ok').length;
  return (
    <div className="set-card">
      <div className="set-card-h">
        本地二进制登记
        <span className="st">
          {view.servers.length} 台 / {abnormal} 台异常
        </span>
      </div>
      <div className="set-card-b">
        {view.servers.length === 0 ? (
          <p className="set-desc">
            还没有登记:点击「重新检测」读取本机命令路径、版本与哈希。不会下载或安装任何东西。
          </p>
        ) : (
          view.servers.map((entry) => (
            <div key={entry.server} className="set-row">
              <div className="lbl">
                {entry.server}
                <span className="st" style={{ marginLeft: 8 }}>
                  {STATUS_TEXT[entry.status]}
                </span>
              </div>
              <div>
                <div>
                  {entry.command} → {entry.path || '未找到'}
                </div>
                <div className="set-desc">
                  版本:{entry.version || '未知'}
                  {entry.version_error ? `(${entry.version_error})` : ''}
                </div>
                <div className="set-desc">
                  哈希:{shortHash(entry.sha256)}
                  {entry.hash_changed ? `(上次 ${shortHash(entry.previous_sha256)})` : ''}
                </div>
                {entry.package && (
                  <div className="set-desc">
                    npx 包:{entry.package_spec}
                    {entry.package_version ? ` · 缓存版本 ${entry.package_version}` : ''}
                    {entry.pinned ? ' · 已锁定' : ' · 未锁定'}
                    {!entry.pinned && onPin && (
                      <button
                        className="btn"
                        style={{ marginLeft: 8 }}
                        disabled={busyServer === entry.server}
                        onClick={() => onPin(entry.server)}
                      >
                        {busyServer === entry.server ? '正在锁定…' : '锁定版本'}
                      </button>
                    )}
                  </div>
                )}
                {entry.message && <div className="set-desc">{entry.message}</div>}
                {entry.updated_at && <div className="set-desc">检测:{entry.updated_at}</div>}
              </div>
            </div>
          ))
        )}
        <div className="mcp-foot" style={{ marginTop: 10 }}>
          <button className="btn" disabled={scanning} onClick={onScan}>
            {scanning ? '正在检测…' : '重新检测'}
          </button>
        </div>
      </div>
    </div>
  );
}

/** 设置页入口:先展示已落盘登记,检测与锁定都由用户手动触发。 */
export function BinaryRegistryCard() {
  const [view, setView] = useState<BinaryRegistryView>({ servers: [] });
  const [error, setError] = useState<string | null>(null);
  const [scanning, setScanning] = useState(false);
  const [busyServer, setBusyServer] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    void mcpBinaryRegistry()
      .then((v) => {
        if (!cancelled) setView(v);
      })
      .catch((err: unknown) => {
        if (!cancelled) setError(err instanceof Error ? err.message : String(err));
      });
    return () => {
      cancelled = true;
    };
  }, []);

  async function handleScan() {
    setScanning(true);
    setError(null);
    try {
      setView(await mcpScanBinaries());
    } catch (err: unknown) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setScanning(false);
    }
  }

  async function handlePin(server: string) {
    setBusyServer(server);
    setError(null);
    try {
      setView(await mcpPinNpx(server));
    } catch (err: unknown) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusyServer(null);
    }
  }

  return (
    <>
      <p className="set-desc">
        登记本机已安装的 MCP 命令路径、版本与哈希,以及 npx 包是否锁定精确版本。 检测会读取文件哈希并执行一次{' '}
        <code>--version</code>(5 秒超时),不会下载或安装; 哈希变化与命令缺失只提示,不拦截调用。
      </p>
      {error && <p className="set-desc">操作失败:{error}</p>}
      <BinaryRegistryList
        view={view}
        scanning={scanning}
        busyServer={busyServer}
        onScan={() => void handleScan()}
        onPin={(server) => void handlePin(server)}
      />
    </>
  );
}
