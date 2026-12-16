//! 设置 · 子代理注册表:只读展示内置角色(id / 显示名 / 一句话描述 / 工具规模)。
//!
//! P1 阶段无新增/编辑表单;角色清单以 Rust `subagent::registry` 为单一事实源。

import { useEffect, useState } from 'react';
import * as ipc from '../../lib/ipc';

/** 纯展示组件:便于在没有 Tauri 环境时做渲染测试。 */
export function SubagentSpecList({ specs }: { specs: ipc.SubagentSpecDto[] }) {
  return (
    <div className="set-card">
      <div className="set-card-h">
        内置角色
        <span className="st">共 {specs.length} 个</span>
      </div>
      <div className="set-card-b">
        {specs.length === 0 ? (
          <p className="set-desc">暂无内置子代理角色。</p>
        ) : (
          specs.map((spec) => (
            <div key={spec.id} className="set-row">
              <div className="lbl">
                {spec.display_name}
                <span className="st" style={{ marginLeft: 8 }}>
                  {spec.id}
                </span>
              </div>
              <div>
                <div>{spec.description}</div>
                <div className="set-desc">可用工具 {spec.tool_count} 个</div>
              </div>
            </div>
          ))
        )}
      </div>
    </div>
  );
}

/** 设置页入口:加载内置子代理角色;失败时只提示,不影响其他设置。 */
export function SubagentRegistryView() {
  const [specs, setSpecs] = useState<ipc.SubagentSpecDto[]>([]);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    void ipc
      .listSubagentSpecs()
      .then((items) => {
        if (!cancelled) setSpecs(items);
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
      <h2>子代理注册表</h2>
      <p className="set-desc">
        主代理可把任务委派给以下专用角色;每个角色只开放完成本职所需的工具集,只读角色绝不碰写入与 shell。
      </p>
      {error && <p className="set-desc">读取失败:{error}</p>}
      <SubagentSpecList specs={specs} />
    </>
  );
}
