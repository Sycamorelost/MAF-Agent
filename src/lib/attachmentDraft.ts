import type { AttachmentMeta } from './ipc';

/** 新附件按内容资产去重；旧数据没有 asset_id 时退化为规范化路径。 */
export function attachmentDraftKey(meta: AttachmentMeta): string {
  if (meta.asset_id) return `asset:${meta.asset_id}`;
  return `path:${meta.path.replaceAll('/', '\\').toLowerCase()}`;
}

/** 合并待发附件，保留首次选择及其展示名，避免同一资产重复进入一条消息。 */
export function mergeAttachmentDraft(
  current: AttachmentMeta[],
  incoming: AttachmentMeta[],
): AttachmentMeta[] {
  const merged = [...current];
  const seen = new Set(current.map(attachmentDraftKey));
  for (const meta of incoming) {
    const key = attachmentDraftKey(meta);
    if (seen.has(key)) continue;
    seen.add(key);
    merged.push(meta);
  }
  return merged;
}
