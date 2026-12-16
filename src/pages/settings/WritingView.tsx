/**
 * P4 写作与文学 · 写作偏好视图。
 *
 * 已有能力（版本历史）直接复用原卡片；字数目标与专注模式尚未实现，用规划卡列清楚，
 * 避免出现"能点但没反应"的控件。
 */

import { PlannedFeaturesCard } from './PlannedFeaturesCard';
import { VersionHistoryCard } from './VersionHistoryCard';

export function WritingView() {
  return (
    <>
      <h2>写作偏好</h2>
      <p className="set-desc">
        面向笔记、论文与长文的本地写作设置：版本快照已可用；字数目标、专注模式与导出格式随写作面板提供。
      </p>

      <VersionHistoryCard />

      <PlannedFeaturesCard
        title="字数目标与专注模式"
        desc="写作面板统一入口，设置只在本机生效，不联网、不上传草稿。"
        items={[
          '每篇/每日字数目标与进度提示',
          '专注模式：隐藏侧栏与状态岛，仅保留编辑器',
          '术语表与缩写替换（与「笔记与术语」共用一份）',
        ]}
      />
    </>
  );
}
