import { FullTrustPanel } from './FullTrustPanel';
import { AddServerDialog } from './AddServerDialog';
import { ApprovalPolicyCard } from './ApprovalPolicyCard';
import { McpServerCard } from './McpServerCard';
import { ToolCapabilityCard } from './ToolCapabilityCard';
import { MirrorCard } from './McpUtilityCards';
import { BinaryRegistryCard } from './BinaryRegistryCard';
import { ToolWatchCard } from './ToolWatchCard';
import { WorkspaceSettingsCard } from './WorkspaceSettingsCard';
import { useMcpSettings } from './useMcpSettings';

/** MCP 设置页:能力总览 + 文件工作区 + 审批模式 + server 列表。 */
export function McpView() {
  const {
    cfg,
    status,
    loading,
    msg,
    showAdd,
    setShowAdd,
    policy,
    allowText,
    setAllowText,
    startingAll,
    wsRoot,
    settings,
    onToggleMirror,
    onToggleTools,
    onToggleBuiltin,
    onPickMode,
    onSaveAllowList,
    onStartAll,
    onEditDirs,
    onAddDir,
    onRemoveDir,
    onRemove,
    onStart,
    onToggleEnabled,
    onAddServer,
    onPickWorkspace,
    onResetWorkspace,
    onOpenWorkspace,
    onSecretScan,
    onDiagnose,
  } = useMcpSettings();

  if (loading) return <div className="set-hint">加载中…</div>;

  return (
    <div className="mcp-view">
      <h2>MCP 工具</h2>
      <p className="set-desc">
        开启「写入/执行工具」后,内置文件工具可全盘增删改查;关闭则仅下发只读工具。
        系统命令按审批模式放行;外部 MCP server 默认关闭,需手动启用。
      </p>
      {msg && (
        <div className={`mcp-msg${msg.startsWith("错误") || msg.includes("失败") ? " err" : ""}`}>
          {msg}
        </div>
      )}

      <ToolCapabilityCard
        cfg={cfg}
        mode={policy.mode}
        secretScan={settings?.secret_scan ?? 'warn'}
        onToggleTools={onToggleTools}
        onToggleBuiltin={onToggleBuiltin}
        onSecretScan={(v) => void onSecretScan(v)}
      />

      <WorkspaceSettingsCard
        wsRoot={wsRoot}
        onChange={onPickWorkspace}
        onReset={onResetWorkspace}
        onOpenWorkspace={onOpenWorkspace}
      />

      <ApprovalPolicyCard
        policy={policy}
        allowText={allowText}
        onAllowTextChange={setAllowText}
        onPickMode={onPickMode}
        onSaveAllowList={onSaveAllowList}
      />

      <FullTrustPanel fullTrust={policy.mode === "full"} />

      <MirrorCard chinaMirror={cfg?.china_mirror} onToggle={onToggleMirror} />

      <ToolWatchCard />

      <BinaryRegistryCard />

      <div className="mcp-servers">
        {cfg.servers.length === 0 && (
          <div className="set-hint">暂无 MCP server,点击下方按钮添加</div>
        )}
        {cfg.servers.map((s) => (
          <McpServerCard
            key={s.name}
            server={s}
            st={status[s.name]}
            onAddDir={onAddDir}
            onEditDirs={onEditDirs}
            onToggleEnabled={onToggleEnabled}
            onStart={onStart}
            onRemove={onRemove}
            onRemoveDir={onRemoveDir}
          />
        ))}
      </div>

      <div className="mcp-foot" style={{ display: 'flex', gap: 'var(--space-2)' }}>
        <button className="btn btn-primary" onClick={() => setShowAdd(true)}>
          + 添加 MCP Server
        </button>
        <button
          className="btn btn-primary"
          disabled={startingAll || cfg.servers.filter((s) => s.enabled).length === 0}
          onClick={() => void onStartAll()}
        >
          {startingAll ? '正在一键启动…' : `一键启动全部 (${cfg.servers.filter((s) => s.enabled).length})`}
        </button>
        <button className="btn" onClick={() => void onDiagnose()}>
          诊断所有服务
        </button>
      </div>

      {showAdd && (
        <AddServerDialog
          onClose={() => setShowAdd(false)}
          onAdd={onAddServer}
        />
      )}
    </div>
  );
}
