import { useEffect, useState } from 'react';
import * as ipc from '../../lib/ipc';

const CONF_LABEL: Record<ipc.Impact['confidence'], string> = {
  high: '解析完整',
  medium: '部分文件未纳入',
  low: '扫描被截断',
};

/**
 * N3/P7:影响面区块(检查器「运行」页签的验证卡)。
 *
 * 数据源:最近一个会话检查点的变更文件 → 反向依赖(默认两跳)与建议测试。
 * 口径:直接依赖与间接依赖分开计数;未纳入扫描的文件显式列出,不假装精确;
 * 建议测试仅作参考,验证步骤仍执行全量命令(失败不会被静默跳过)。
 */
export function ImpactBlock({ sessionId }: { sessionId?: string | null }) {
  const [impact, setImpact] = useState<ipc.Impact | null>(null);
  const [changed, setChanged] = useState(0);
  const [open, setOpen] = useState(false);

  useEffect(() => {
    let alive = true;
    setImpact(null);
    setChanged(0);
    if (!sessionId) return;
    void (async () => {
      try {
        const cps = await ipc.checkpointList(sessionId);
        const files = cps[0]?.files.map((f) => f.rel) ?? [];
        if (files.length === 0) return;
        const data = await ipc.impactAnalyze(files.slice(0, 20), sessionId);
        if (alive) {
          setChanged(files.length);
          setImpact(data);
        }
      } catch {
        /* 影响面是增强信息:失败静默,不影响验证主流程 */
      }
    })();
    return () => {
      alive = false;
    };
  }, [sessionId]);

  if (!impact) return null;
  const tests = impact.tests.slice(0, 8);
  const extraTests = impact.tests.length - tests.length;
  const direct = impact.dependents.filter((d) => d.depth <= 1).length;
  const indirect = impact.dependents.length - direct;
  const unresolved = impact.unresolved.slice(0, 4);
  return (
    <div className="dwb-impact">
      <div className="dwb-impact-head">
        <span className="dwb-muted">影响面</span>
        <span className="dwb-chip">{CONF_LABEL[impact.confidence]}</span>
        <span className="sp" />
        <span className="dwb-muted">
          变更 {changed} · 直接 {direct} · 间接 {indirect} · 建议测试 {impact.tests.length}
        </span>
      </div>
      {impact.unresolved.length > 0 && (
        <div className="dwb-impact-unresolved">
          <span className="dwb-muted">未纳入扫描 {impact.unresolved.length} 个:</span>
          {unresolved.map((p) => (
            <span className="dwb-chip" key={p} title={p}>
              {p}
            </span>
          ))}
          {impact.unresolved.length > unresolved.length && (
            <span className="dwb-muted">等 {impact.unresolved.length - unresolved.length} 个</span>
          )}
        </div>
      )}
      {impact.dependents.length === 0 && impact.tests.length === 0 ? (
        <div className="dwb-muted">未发现依赖,可直接按全量步骤验证。</div>
      ) : (
        <>
          {tests.length > 0 && (
            <div className="dwb-impact-tests">
              <span className="dwb-muted">建议优先运行:</span>
              {tests.map((t) => (
                <span className="dwb-chip" key={t} title={t}>
                  {t.split('/').pop()}
                </span>
              ))}
              {extraTests > 0 && <span className="dwb-muted">等 {extraTests} 个</span>}
            </div>
          )}
          {impact.dependents.length > 0 && (
            <>
              <button type="button" className="btn xs" onClick={() => setOpen((v) => !v)}>
                {open ? '收起受影响文件' : '查看受影响文件'}
              </button>
              {open && (
                <ul className="dwb-impact-files">
                  {impact.dependents.map((d) => (
                    <li key={d.path}>
                      <span title={d.via.join('、')}>{d.path}</span>
                      <span className="dwb-muted">
                        {d.depth > 1 ? `第 ${d.depth} 跳` : '直接'} ← {d.via.join('、')}
                      </span>
                    </li>
                  ))}
                </ul>
              )}
            </>
          )}
          <div className="dwb-muted">
            建议测试仅供参考;验证步骤仍执行全量命令,失败时不会跳过全量。
          </div>
        </>
      )}
    </div>
  );
}
