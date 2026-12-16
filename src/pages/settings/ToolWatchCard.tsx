/** W2.2 工具元数据审计卡片:只读展示描述指纹、可疑模式与最近变更。 */

import { useEffect, useState } from 'react';
import { mcpToolWatch, type ToolWatchView } from '../../lib/ipc/mcp';

export function ToolWatchList({ view }: { view: ToolWatchView }) {
  const riskTotal = view.servers.reduce((sum, s) => sum + s.tools.reduce((n, t) => n + t.risks.length, 0), 0);
  return (
    <div className="set-card">
      <div className="set-card-h">
        工具指纹与变更
        <span className="st">
          {view.servers.length} 台 / {riskTotal} 处可疑
        </span>
      </div>
      <div className="set-card-b">
        {view.servers.length === 0 ? (
          <p className="set-desc">还没有工具快照:首次获取工具列表后会自动建立基线。</p>
        ) : (
          view.servers.map((server) => (
            <div key={server.server} className="set-row">
              <div className="lbl">
                {server.server}
                <span className="st" style={{ marginLeft: 8 }}>
                  {server.tools.length} 个工具
                </span>
              </div>
              <div>
                {server.tools.map((tool) => (
                  <div key={tool.name} style={{ marginBottom: 6 }}>
                    <div>
                      {tool.name}
                      <span className="st" style={{ marginLeft: 8 }}>
                        {tool.hash.slice(0, 12)}
                      </span>
                    </div>
                    {tool.risks.length > 0 && (
                      <div className="set-desc">
                        可疑:{tool.risks.map((r) => `${r.rule}(${r.snippet})`).join('、')}
                      </div>
                    )}
                  </div>
                ))}
                {server.updated_at && <div className="set-desc">更新:{server.updated_at}</div>}
              </div>
            </div>
          ))
        )}
        {view.events.length > 0 && (
          <>
            <div className="set-desc" style={{ marginTop: 10 }}>
              最近变更
            </div>
            {view.events.slice(-5).map((event, i) => (
              <div key={`${event.ts}-${i}`} className="set-desc">
                {event.ts} {event.server}：{event.detail}
              </div>
            ))}
          </>
        )}
      </div>
    </div>
  );
}

/** 设置页入口:加载只读快照;失败只提示,不影响其他设置。 */
export function ToolWatchCard() {
  const [view, setView] = useState<ToolWatchView>({ servers: [], events: [] });
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    void mcpToolWatch()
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

  return (
    <>
      <p className="set-desc">
        每次获取工具列表时记录描述与参数指纹。描述或参数变化、命中提示注入等可疑模式时只在
        这里和审计日志提示,不拦截调用,也不改变审批策略。
      </p>
      {error && <p className="set-desc">读取失败:{error}</p>}
      <ToolWatchList view={view} />
    </>
  );
}
