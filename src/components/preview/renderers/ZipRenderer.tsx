import type { ZipPreviewEntry } from '../../../lib/ipc/preview';

interface Props {
  name: string;
  entries: ZipPreviewEntry[];
  total: number;
  truncated: boolean;
}

/** 单页最多渲染的条目数(后端已限制 500,这里再挡一次渲染量)。 */
const RENDER_LIMIT = 200;

/**
 * ZIP renderer —— 只渲染 PreviewHost 已取回的目录数据。
 * 组件不直接调 IPC:读取、来源校验都由 lib/preview/content 统一完成。
 */
export function ZipRenderer({ name, entries, total, truncated }: Props) {
  const dirs = entries.filter((e) => e.is_dir);
  const files = entries.filter((e) => !e.is_dir);
  const shown = [...dirs, ...files].slice(0, RENDER_LIMIT);

  return (
    <div className="pv-zip">
      <div className="pv-zip-meta">
        {name} · {dirs.length} 目录 · {files.length} 文件 ·
        {files.reduce((s, f) => s + f.size, 0).toLocaleString()} 字节
      </div>
      <div className="pv-zip-list">
        {shown.map((e) => (
          <div key={e.path} className={`pv-zip-row${e.is_dir ? ' is-dir' : ''}`}>
            <span className="pv-zip-path">{e.path}{e.is_dir ? '/' : ''}</span>
            {!e.is_dir && <span className="pv-zip-size">{e.size.toLocaleString()}</span>}
          </div>
        ))}
        {(truncated || entries.length > RENDER_LIMIT) && (
          <div className="pv-zip-truncated">
            共 {total} 项,仅显示前 {Math.min(shown.length, RENDER_LIMIT)} 项;完整内容请解压后查看
          </div>
        )}
      </div>
    </div>
  );
}
