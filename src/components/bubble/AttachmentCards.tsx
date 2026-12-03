import { useState } from 'react';
import type { AttachmentMeta } from '../../lib/ipc';
import { PreviewHost } from '../preview/PreviewHost';
import type { PreviewTarget } from '../../lib/preview/types';
import { IconDoc, IconInfo, IconX } from '../icons';

/**
 * 附件卡列表(渲染在气泡上方)。
 *
 * M2:图片/文本都走 PreviewHost 统一入口,保留原卡片外观(用户习惯已建立),
 * 点击卡片弹出 docked 层完整预览。非图片保留元信息卡(kind/chunk/extract_note)。
 */
export function AttachmentCards({
  attachments,
  sessionId,
}: {
  attachments: string | null;
  sessionId?: string;
}) {
  const [openTarget, setOpenTarget] = useState<PreviewTarget | null>(null);

  if (!attachments) return null;
  let metas: AttachmentMeta[] = [];
  try {
    metas = JSON.parse(attachments);
  } catch {
    return null;
  }
  if (metas.length === 0) return null;

  const targetOf = (m: AttachmentMeta): PreviewTarget | null => {
    if (!m.asset_id) return null;
    return {
      source: 'attachment',
      asset_id: m.asset_id,
      session_id: sessionId,
      display_name: m.name,
      requested_mode: 'auto',
    };
  };

  return (
    <>
      <div className="attach-cards">
        {metas.map((m, i) => {
          const tgt = targetOf(m);
          if (m.kind === 'image') {
            return tgt ? (
              <button
                key={`${m.path}-${i}`}
                type="button"
                className="attach-card attach-card-clickable"
                onClick={() => setOpenTarget(tgt)}
                title="点击打开完整预览"
                style={{ padding: 0, border: 'none', background: 'transparent', cursor: 'pointer' }}
              >
                <PreviewHost
                  target={tgt}
                  level="thumb"
                  thumbChars={0 /* 图片不用文本 */}
                  className="attach-thumb-host"
                />
              </button>
            ) : null;
          }
          // 非图片:元信息卡 + 点击预览
          return (
            <div
              key={`${m.path}-${i}`}
              className={`attach-card attach-card-clickable${m.extract_note ? ' attach-card-warn' : ''}`}
              onClick={() => tgt && setOpenTarget(tgt)}
              title={tgt ? '点击打开完整预览' : m.extract_note ?? m.path}
              style={{ cursor: tgt ? 'pointer' : 'default' }}
            >
              {m.extract_note ? <IconInfo size={16} /> : <IconDoc size={16} />}
              <div className="attach-card-info">
                <div className="attach-card-name">{m.name}</div>
                <div className="attach-card-kind">
                  {m.kind.toUpperCase()}
                  {m.chunk_count
                    ? ` · 已驻留 ${m.chunk_count} 块`
                    : m.extracted_text
                      ? ' · 已解析文本'
                      : ''}
                  {m.extract_note ? ` · ${m.extract_note}` : ''}
                </div>
              </div>
            </div>
          );
        })}
      </div>
      {/* 统一 docked 预览层 —— 弹窗式,点外部关闭 */}
      {openTarget && (
        <div className="pv-modal-backdrop" onClick={() => setOpenTarget(null)}>
          <div className="pv-bubble-modal" onClick={(e) => e.stopPropagation()}>
            <button
              type="button"
              className="pv-bubble-x"
              aria-label="关闭预览"
              title="关闭预览"
              onClick={() => setOpenTarget(null)}
            >
              <IconX size={14} />
            </button>
            <PreviewHost target={openTarget} level="docked" />
          </div>
        </div>
      )}
    </>
  );
}
