import { MemoMarkdown } from '../../MemoMarkdown';
import type { PreviewContent } from '../../../lib/preview/content';

interface Props {
  content: PreviewContent;
}

/** Markdown —— 复用 MemoMarkdown,带代码块高亮。 */
export function MarkdownRenderer({ content }: Props) {
  if (content.kind !== 'text') return null;
  return (
    <div className="pv-markdown md">
      <MemoMarkdown content={content.text} withCodeBlock />
      {content.truncated && (
        <div className="pv-truncated-note">已截断,点击「外部打开」查看完整文件</div>
      )}
    </div>
  );
}
