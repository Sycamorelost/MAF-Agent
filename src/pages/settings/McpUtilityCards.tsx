/** MCP 页的辅助卡片:国内镜像开关。 */

/** 开箱即用卡片:国内镜像下载源开关。 */
export function MirrorCard({ chinaMirror, onToggle }: { chinaMirror: boolean | undefined; onToggle: () => void }) {
  return (
    <div className="mcp-policy-card">
      <div className="mcp-time-label">开箱即用</div>
      <label className="mcp-trust-row">
        <input
          type="checkbox"
          checked={chinaMirror ?? true}
          onChange={onToggle}
        />
        <span className="mcp-trust-body">
          <b>下载优先使用国内镜像</b>
          <span className="mcp-trust-desc">
            安装与首次下载走国内镜像:npx / npm / pnpm / yarn / bunx 走 npmmirror,uvx / uv / pip 走清华
            PyPI。只影响包管理器下载,不改变模型 API、联网搜索和自定义服务地址。
          </span>
        </span>
      </label>
    </div>
  );
}
