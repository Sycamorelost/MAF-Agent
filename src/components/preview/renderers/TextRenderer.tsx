import type { PreviewContent } from '../../../lib/preview/content';
import type { PreviewDescriptor } from '../../../lib/preview/types';

interface Props {
  content: PreviewContent;
  descriptor: PreviewDescriptor;
}

/** 文本 / 日志 / JSON / 代码 —— 纯渲染,不做编辑。 */
export function TextRenderer({ content, descriptor }: Props) {
  if (content.kind !== 'text') return null;
  const isCode = descriptor.renderer === 'code';
  return (
    <div className="pv-text">
      <pre className={isCode ? 'pv-code-block' : 'pv-text-block'}>
        {content.text}
      </pre>
      {content.truncated && (
        <div className="pv-truncated-note">
          已截断,点击「外部打开」查看完整文件
        </div>
      )}
    </div>
  );
}
