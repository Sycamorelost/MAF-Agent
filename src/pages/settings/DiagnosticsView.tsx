/**
 * P4 代码与开发 · 诊断与索引视图。
 *
 * 诊断包（本地生成、自动脱敏）直接复用原卡片；索引策略与审计源尚未实现，用规划卡列出。
 */

import { DiagnosticsCard } from './DiagnosticsCard';
import { PlannedFeaturesCard } from './PlannedFeaturesCard';

export function DiagnosticsView() {
  return (
    <>
      <h2>诊断与索引</h2>
      <p className="set-desc">
        排查问题与索引维护：诊断包可立即生成；索引重建策略与检索审计源随代码工作台提供。
      </p>

      <DiagnosticsCard />

      <PlannedFeaturesCard
        title="索引与审计"
        desc="只操作本机数据目录中的索引与日志，不读取工作区之外的路径。"
        items={[
          '文档分块索引：查看规模、按域重建、检查一致性',
          '检索审计源：记录命中的分块与耗时，便于调参',
          '日志级别与轮转策略（诊断包自动脱敏后带走）',
        ]}
      />
    </>
  );
}
