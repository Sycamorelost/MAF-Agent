import { useState, type CSSProperties, type SyntheticEvent } from 'react';

import type { PreviewContent } from '../../../lib/preview/content';

interface Props {
  content: PreviewContent;
}

/** 最长边不超过该值视为「极小图」:1px 级图片按原尺寸几乎不可见,需要放大才看得出内容 */
const TINY_MAX_SIDE = 8;
/** 放大后最长边的目标像素:整数倍放大并保持像素锐利,便于辨认 */
const TINY_TARGET_SIDE = 64;

/** 图片 —— data URL 直出,尺寸约束统一交给 preview.css 的 .pv-image(等比分层定界)。 */
export function ImageRenderer({ content }: Props) {
  const [failed, setFailed] = useState(false);
  const [tiny, setTiny] = useState<{ w: number; h: number; scale: number } | null>(null);
  if (content.kind !== 'dataUrl') return null;
  // 损坏文件 / 不支持的格式:浏览器解码失败时给可读提示,不留下破图图标
  if (failed) {
    return (
      <div className="pv-image pv-image-error" role="alert">
        图片无法解码:文件可能已损坏,或格式不受当前内核支持。
      </div>
    );
  }
  const onLoad = (e: SyntheticEvent<HTMLImageElement>) => {
    const img = e.currentTarget;
    const max = Math.max(img.naturalWidth, img.naturalHeight);
    if (max === 0 || max > TINY_MAX_SIDE) {
      setTiny(null);
      return;
    }
    setTiny({
      w: img.naturalWidth,
      h: img.naturalHeight,
      scale: Math.max(1, Math.floor(TINY_TARGET_SIDE / max)),
    });
  };
  return (
    <div className={tiny ? 'pv-image is-tiny' : 'pv-image'}>
      <img
        src={content.dataUrl}
        alt="预览"
        onError={() => setFailed(true)}
        onLoad={onLoad}
        style={
          tiny
            ? ({
                // 放大尺寸走 CSS 变量:缩略层可用同名规则覆盖,避免内联样式压过卡片尺寸
                '--pv-tiny-w': `${tiny.w * tiny.scale}px`,
                '--pv-tiny-h': `${tiny.h * tiny.scale}px`,
              } as CSSProperties)
            : undefined
        }
      />
      {tiny && (
        <div className="pv-image-note">
          原图 {tiny.w}×{tiny.h} 像素
          {tiny.scale > 1 ? `,已按 ${tiny.scale}× 放大显示` : ''}
        </div>
      )}
    </div>
  );
}
