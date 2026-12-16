/**
 * P4 代码与开发 · 测试与覆盖率视图。
 *
 * 当前仓库的测试与覆盖率由命令行门禁保证（vitest / cargo test），页面只说明来源，
 * 不伪造运行按钮；内置运行器与覆盖率报告在后续阶段接入。
 */

import { PlannedFeaturesCard } from './PlannedFeaturesCard';

export function TestCoverageView() {
  return (
    <>
      <h2>测试与覆盖率</h2>
      <p className="set-desc">
        本项目的测试与覆盖率由仓库门禁保证：前端 <code>vitest</code>、Rust <code>cargo test</code>
        、Lint/格式与文件体积守卫。页面级运行器与覆盖率报告随代码工作台接入。
      </p>

      <PlannedFeaturesCard
        title="内置测试运行器"
        desc="命令与仓库门禁一致，结果落本机，不上传。"
        items={[
          '一键运行 vitest / cargo test 并展示失败用例',
          '覆盖率报告（按目录汇总，跳转到未覆盖文件）',
          '变更影响分析：按 git diff 推荐相关测试',
        ]}
      />
    </>
  );
}
