/**
 * P4 写作与文学 · 笔记与术语视图。
 *
 * 术语表与笔记联动尚未实现，这里只列出规划中的能力。
 */

import { PlannedFeaturesCard } from './PlannedFeaturesCard';

export function NotesView() {
  return (
    <>
      <h2>笔记与术语</h2>
      <p className="set-desc">
        笔记正文与版本快照已在本机可用；术语表、双向链接与统一搜索将在写作面板接入后集中生效。
      </p>

      <PlannedFeaturesCard
        title="术语表与笔记联动"
        desc="术语表同时服务写作面板与笔记，避免两处各存一份。"
        items={[
          '术语/缩写表：全局一份，可导出为 Markdown',
          '笔记双向链接与反向引用列表',
          '笔记本体与版本快照的一键回滚',
        ]}
      />
    </>
  );
}
