//! PreviewHost descriptor 推断 —— 纯函数,不做 IPC。
//!
//! 给定 PreviewTarget 和文件元数据,推断 renderer、能力布尔、警告和操作集合。
//! 纯函数:输入不含副作用,可在 jsdom 环境单测。

import type {
  DescriptorResult,
  PreviewAction,
  PreviewCapabilities,
  PreviewDescriptor,
  PreviewRenderer,
  PreviewTarget,
} from './types';

/** 扩展名到 renderer 的映射(小写,不含点)。 */
const EXT_RENDERER: Record<string, PreviewRenderer> = {
  // 纯文本 / 代码
  txt: 'text', log: 'text', csv: 'text', json: 'code',
  ts: 'code', tsx: 'code', js: 'code', jsx: 'code', mjs: 'code', cjs: 'code',
  py: 'code', rs: 'code', go: 'code', java: 'code', kt: 'code', c: 'code', h: 'code',
  cpp: 'code', hpp: 'code', cs: 'code', rb: 'code', php: 'code', swift: 'code',
  sh: 'code', bash: 'code', ps1: 'code', yaml: 'code', yml: 'code', toml: 'code',
  ini: 'code', conf: 'code', env: 'code', xml: 'code',
  // Markdown
  md: 'markdown', markdown: 'markdown',
  // 图片
  png: 'image', jpg: 'image', jpeg: 'image', gif: 'image', webp: 'image',
  bmp: 'image', svg: 'image', ico: 'image',
  // PDF
  pdf: 'pdf',
  // Office(仅 OOXML;旧版 .doc/.xls/.ppt 明确不支持)
  docx: 'docx',
  xlsx: 'xlsx',
  pptx: 'pptx',
  // HTML
  html: 'html', htm: 'html',
  // 压缩包(仅 ZIP;7z/rar 无解析器,走 meta)
  zip: 'zip',
  // 音视频
  mp3: 'audio', wav: 'audio', ogg: 'audio', flac: 'audio',
  mp4: 'video', webm: 'video', mov: 'video', avi: 'video',
};

/** mime 前缀兜底,覆盖无扩展名或扩展名不规范场景。 */
const MIME_PREFIX_RENDERER: Array<[RegExp, PreviewRenderer]> = [
  [/^text\/(markdown|x-markdown)$/, 'markdown'],
  [/^text\/(plain|csv|xml|javascript|json|yaml|x-yaml|perl|python|rust|go|java|c|cpp|hpp|sh|x-sh|bash|php|rb|swift|html|css|scss|less|xml)$/, 'text'],
  [/^text\//, 'text'], // 兜底 text/xxx
  [/^image\/(svg\+xml|png|jpeg|gif|webp|bmp|x-icon|avif)$/, 'image'],
  [/^image\//, 'image'], // 兜底 image/xxx
  [/^application\/pdf$/, 'pdf'],
  [/^application\/vnd\.openxmlformats-officedocument\.wordprocessingml\.document$/, 'docx'],
  [/^application\/vnd\.openxmlformats-officedocument\.spreadsheetml\.sheet$/, 'xlsx'],
  [/^application\/vnd\.openxmlformats-officedocument\.presentationml\.presentation$/, 'pptx'],
  [/^text\/html$/, 'html'],
  [/^application\/zip$/, 'zip'],
  [/^audio\//, 'audio'],
  [/^video\//, 'video'],
];

/** 各 renderer 对应的能力模板 —— 只声明已实装能力。 */
const RENDERER_CAPS: Record<PreviewRenderer, PreviewCapabilities> = {
  text:        { readable: true,  runnable: false },
  markdown:    { readable: true,  runnable: false },
  code:        { readable: true,  runnable: false },
  image:       { readable: true,  runnable: false },
  pdf:         { readable: true,  runnable: false },
  docx:        { readable: true,  runnable: false },
  xlsx:        { readable: true,  runnable: false },
  pptx:        { readable: true,  runnable: false },
  html:        { readable: true,  runnable: false },
  zip:         { readable: true,  runnable: false },
  audio:       { readable: true,  runnable: false },
  video:       { readable: true,  runnable: false },
  meta:        { readable: false, runnable: false },
  external:    { readable: false, runnable: false },
};

/** 大文件警告阈值(字节)。 */
const SIZE_WARN: Record<string, number> = {
  text: 2 * 1024 * 1024, // 2MB 以上分页
  code: 1 * 1024 * 1024,
  markdown: 2 * 1024 * 1024,
  image: 20 * 1024 * 1024,
  pdf: 50 * 1024 * 1024,
  docx: 50 * 1024 * 1024,
  xlsx: 30 * 1024 * 1024,
  pptx: 50 * 1024 * 1024,
};

/** 从文件名提取小写扩展名(不含点)。 */
function extOf(name: string): string {
  const i = name.lastIndexOf('.');
  return i >= 0 ? name.slice(i + 1).toLowerCase() : '';
}

/** 推断 renderer:先扩展名,后 mime 前缀,最后 unknown → meta。 */
export function inferRenderer(name: string, mime = ''): PreviewRenderer {
  const ext = extOf(name);
  if (ext && EXT_RENDERER[ext]) return EXT_RENDERER[ext];
  if (mime) {
    for (const [re, renderer] of MIME_PREFIX_RENDERER) {
      if (re.test(mime)) return renderer;
    }
  }
  return 'meta';
}

/** 推断 descriptor 的缓存版本 —— 输入文件元数据。 */
export function cacheVersionOf(size: number, mtimeMs?: number): string {
  return `${size}:${mtimeMs ?? '0'}`;
}

/** 推断 descriptor 稳定 ID。 */
function stableId(target: PreviewTarget): string {
  if (target.source === 'attachment') {
    if (target.asset_id) return `att:${target.asset_id}`;
    if (target.attachment_path) return `att-path:${target.attachment_path}`;
  }
  if (target.source === 'deliverable' && target.deliverable_path) {
    return `del:${target.session_id ?? ''}:${target.deliverable_path}`;
  }
  if (target.source === 'live_app' && target.live_url) return `live:${target.live_url}`;
  return `unknown:${target.display_name}:${Date.now()}`;
}

/** descriptor 可用操作集合 —— 只列 PreviewHost 真正装配了 handler 的动作。 */
function resolveActions(
  renderer: PreviewRenderer,
  caps: PreviewCapabilities,
): PreviewAction[] {
  const actions: PreviewAction[] = ['externalOpen', 'revealInFileManager', 'refresh'];
  if (caps.readable) actions.push('copy');
  if (renderer === 'markdown' || renderer === 'html') actions.push('toggleSource');
  return actions;
}

/** 构造 descriptor —— 纯函数。 */
export function buildDescriptor(
  target: PreviewTarget,
  file: { mime: string; size: number; mtimeMs?: number },
): DescriptorResult {
  const renderer = inferRenderer(target.display_name, file.mime);
  const caps = { ...RENDERER_CAPS[renderer] };
  // 实时页面由运行页承担生命周期,这里只标记可运行
  if (target.source === 'live_app') {
    caps.runnable = true;
  }
  const warnings: string[] = [];
  if (file.size === 0 && renderer !== 'zip') {
    warnings.push('文件为空');
  }
  if (SIZE_WARN[renderer] && file.size >= SIZE_WARN[renderer]) {
    const limitMB = (SIZE_WARN[renderer] / (1024 * 1024)).toFixed(0);
    warnings.push(`大文件(${Math.round(file.size / 1024)}KB),超过 ${limitMB}MB 将分页或降级`);
  }
  if (renderer === 'docx' || renderer === 'xlsx' || renderer === 'pptx') {
    warnings.push('Office 结构化预览(段落/表格/工作表/页文本),不还原版式');
  }
  {
    const ext = extOf(target.display_name);
    if (ext === 'doc' || ext === 'ppt' || ext === 'xls') {
      warnings.push('旧版二进制 Office 格式暂不支持,请转存为 docx/pptx/xlsx 或外部打开');
    }
  }
  if (renderer === 'html' && target.source !== 'live_app') {
    warnings.push('静态 HTML 预览默认关闭脚本,需要完整交互请在浏览器打开');
  }
  if (file.mime === 'image/svg+xml') {
    // svg → image renderer,隔离提示靠 mime 匹配
    warnings.push('SVG 按不可信内容隔离,脚本与外链已禁用');
  }
  const descriptor: PreviewDescriptor = {
    id: stableId(target),
    name: target.display_name,
    mime: file.mime || 'application/octet-stream',
    kind: target.source,
    size: file.size,
    version: cacheVersionOf(file.size, file.mtimeMs),
    renderer,
    caps,
    warnings,
    available_actions: resolveActions(renderer, caps),
  };
  let reason: string | undefined;
  if (renderer === 'meta') {
    reason = `未知格式(${file.mime || '无 mime'},${target.display_name}),仅展示元数据和外部操作`;
  }
  return { descriptor, reason };
}
