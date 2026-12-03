import { useEffect, useMemo, useState } from 'react';

import type { PreviewContent } from '../../../lib/preview/content';
import { useInView } from '../../../lib/useInView';

interface Props {
  content: PreviewContent;
  /** live_app 时直接渲染 live URL */
  isLive?: boolean;
  /** 独立窗口/分栏时占满容器高度(默认 400px 停靠高度) */
  fill?: boolean;
}

/**
 * HTML sandbox renderer:
 *
 * - source===HTML 文件(content.kind==='text'):srcdoc + sandbox,脚本默认关闭
 * - source===live_app(content.kind==='live'):直接 iframe src,无 sandbox(用户明确要运行)
 */
export function HtmlRenderer({ content, isLive, fill }: Props) {
  const [scriptEnabled, setScriptEnabled] = useState(false);
  // 懒加载重内容:iframe 在滚动到视口附近才挂载,避免长会话里多个预览同时吃掉渲染
  const { ref: boxRef, inView } = useInView<HTMLDivElement>();
  const showFrame = inView || !!isLive;

  // live_app 始终允许脚本
  useEffect(() => {
    if (isLive) setScriptEnabled(true);
  }, [isLive]);

  const sandboxAttr = useMemo(() => {
    if (scriptEnabled) {
      // 允许脚本,但禁止弹窗/top 导航/表单提交
      return 'allow-scripts allow-forms';
    }
    // 默认:禁止脚本,只渲染样式/结构
    return 'allow-same-origin';
  }, [scriptEnabled]);

  if (content.kind === 'live') {
    return (
      <div className="pv-html pv-live">
        <iframe
          src={content.url}
          title="实时页面预览"
          className="pv-html-frame"
          style={{ width: '100%', height: '100%', border: 'none' }}
          sandbox="allow-scripts allow-forms allow-popups allow-same-origin"
        />
        <div className="pv-html-bar">
          <span>实时页面: {content.url}</span>
        </div>
      </div>
    );
  }

  if (content.kind !== 'text') return null;

  return (
    <div className="pv-html" ref={boxRef}>
      <div className="pv-html-bar">
        <button
          type="button"
          className="pv-html-toggle"
          onClick={() => setScriptEnabled((v) => !v)}
          title={scriptEnabled ? '关闭脚本(安全)' : '启用脚本(可能有风险)'}
        >
          {scriptEnabled ? '脚本:开(不安全)' : '脚本:关(推荐)'}
        </button>
        <span className="pv-html-note">静态 HTML 预览默认关闭脚本</span>
      </div>
      {showFrame ? (
        <iframe
          srcDoc={content.text}
          title="HTML 文件预览"
          sandbox={sandboxAttr}
          className="pv-html-frame"
          style={{ width: '100%', height: fill ? '100%' : '400px', border: '1px solid #ddd' }}
        />
      ) : (
        <div className="pv-html-idle">滚动到此处时加载预览</div>
      )}
    </div>
  );
}
