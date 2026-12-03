import type { PreviewContent } from '../../../lib/preview/content';

/** video —— 交给 WebView 原生控件;解码失败时提示外部打开。 */
export function VideoRenderer({ content }: { content: PreviewContent }) {
  if (content.kind !== 'dataUrl') {
    return <div className="pv-empty">视频内容不可用</div>;
  }
  return (
    <div className="pv-media">
      {/* eslint-disable-next-line jsx-a11y/media-has-caption -- 用户上传的视频没有字幕轨道,无法伪造 */}
      <video controls src={content.dataUrl} className="pv-video">
        当前环境不支持视频播放,请外部打开。
      </video>
      <div className="pv-media-hint">若无法播放,可能是 WebView 不支持该编码,请外部打开。</div>
    </div>
  );
}
