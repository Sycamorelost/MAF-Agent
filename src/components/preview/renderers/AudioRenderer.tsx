import type { PreviewContent } from '../../../lib/preview/content';

/** audio —— 交给 WebView 原生控件;解码失败时提示外部打开。 */
export function AudioRenderer({ content }: { content: PreviewContent }) {
  if (content.kind !== 'dataUrl') {
    return <div className="pv-empty">音频内容不可用</div>;
  }
  return (
    <div className="pv-media">
      {/* eslint-disable-next-line jsx-a11y/media-has-caption -- 用户上传的音频没有字幕轨道,无法伪造 */}
      <audio controls src={content.dataUrl} className="pv-audio">
        当前环境不支持音频播放,请外部打开。
      </audio>
      <div className="pv-media-hint">若无法播放,可能是 WebView 不支持该编码,请外部打开。</div>
    </div>
  );
}
