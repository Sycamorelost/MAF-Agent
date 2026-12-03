import type { PreviewContent } from '../../../lib/preview/content';

interface Props {
  content: PreviewContent;
}

/** 图片 —— data URL 直出 + 自适应。SVG 已由 descriptor 加隔离警告。 */
export function ImageRenderer({ content }: Props) {
  if (content.kind !== 'dataUrl') return null;
  return (
    <div className="pv-image">
      <img
        src={content.dataUrl}
        alt="预览"
        style={{ maxWidth: '100%', maxHeight: '100%', objectFit: 'contain' }}
      />
    </div>
  );
}
