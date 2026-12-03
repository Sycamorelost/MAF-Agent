//! PreviewActionBar —— descriptor-driven 动作按钮组。
//!
//! 只渲染 descriptor 声明且 handlers 真正实现的动作,不出现假按钮。
//! 动作集合见 PreviewAction:目前只有复制/源码切换/外部打开/定位目录/刷新。

import type { PreviewAction, PreviewDescriptor } from '../../lib/preview/types';
import { perfTracker } from '../../lib/perf/marks';
import { IconCopy, IconExternalLink, IconFolder } from '../icons';

export interface ActionBarHandlers {
  externalOpen?: () => void | Promise<void>;
  revealInFileManager?: () => void | Promise<void>;
  copy?: () => void | Promise<void>;
  toggleSource?: () => void | Promise<void>;
  refresh?: () => void | Promise<void>;
}

const ACTION_LABEL: Record<PreviewAction, string> = {
  toggleSource: '预览/源码',
  copy: '复制',
  externalOpen: '外部打开',
  revealInFileManager: '定位目录',
  refresh: '刷新',
};

/** 渲染动作按钮组。descriptor 声明但 handlers 未实现的动作不渲染。 */
export function PreviewActionBar({
  descriptor,
  handlers,
  sourceMode,
}: {
  descriptor: PreviewDescriptor;
  handlers: ActionBarHandlers;
  sourceMode?: boolean;
}) {
  const handleClick = async (action: PreviewAction) => {
    const handler = handlers[action];
    if (!handler) return;
    const t0 = performance.now();
    const running = (async () => {
      try { await handler(); } catch { /* PreviewHost 外层兜底 */ }
    })();
    // §9.2 preview.feedback ≤100ms:量的是"点了之后 UI 多久给出反馈",
    // 所以只等下一帧,不含后面真正的异步加载/写盘。
    requestAnimationFrame(() => perfTracker.record('preview.feedback', performance.now() - t0));
    await running;
  };

  const actions = descriptor.available_actions.filter((a) => typeof handlers[a] === 'function');
  if (actions.length === 0) return null;

  // 分组:查看 / 操作
  const groups: { label: string; items: PreviewAction[] }[] = [
    { label: '查看', items: actions.filter((a) => a === 'toggleSource') },
    { label: '操作', items: actions.filter((a) => a !== 'toggleSource') },
  ];

  return (
    <div className="pv-actionbar" role="toolbar" aria-label="预览操作栏">
      {groups.filter((g) => g.items.length > 0).map((g) => (
        <div key={g.label} className="pv-actionbar-group">
          {g.items.map((action) => {
            const label = ACTION_LABEL[action];
            return (
              <button
                key={action}
                type="button"
                className="pv-actionbar-btn"
                title={label}
                onClick={() => handleClick(action)}
                aria-label={label}
              >
                {action === 'toggleSource' && (sourceMode ? '渲染' : '源码')}
                {action === 'externalOpen' && <IconExternalLink size={12} />}
                {action === 'revealInFileManager' && <IconFolder size={12} />}
                {action === 'copy' && <IconCopy size={12} />}
                {action === 'refresh' && label}
              </button>
            );
          })}
        </div>
      ))}
    </div>
  );
}
