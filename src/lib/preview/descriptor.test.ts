import { describe, expect, it } from 'vitest';
import { buildDescriptor, cacheVersionOf, inferRenderer } from './descriptor';
import type { PreviewTarget } from './types';

function makeTarget(
  target: Partial<PreviewTarget> & { source: PreviewTarget['source']; display_name: string },
): PreviewTarget {
  return {
    asset_id: 'asset-1',
    session_id: 'sess-1',
    requested_mode: 'auto',
    ...target,
  };
}

describe('inferRenderer', () => {
  it('扩展名优先,覆盖常见代码和文档格式', () => {
    expect(inferRenderer('hello.md', '')).toBe('markdown');
    expect(inferRenderer('a.ts', '')).toBe('code');
    expect(inferRenderer('b.json', '')).toBe('code');
    expect(inferRenderer('c.tsx', '')).toBe('code');
    expect(inferRenderer('d.py', '')).toBe('code');
    expect(inferRenderer('e.rs', '')).toBe('code');
    expect(inferRenderer('f.yml', '')).toBe('code');
    expect(inferRenderer('g.txt', '')).toBe('text');
    expect(inferRenderer('h.csv', '')).toBe('text');
    expect(inferRenderer('i.log', '')).toBe('text');
    expect(inferRenderer('j.png', '')).toBe('image');
    expect(inferRenderer('k.svg', 'image/svg+xml')).toBe('image');
    expect(inferRenderer('l.pdf', '')).toBe('pdf');
    expect(inferRenderer('m.docx', '')).toBe('docx');
    expect(inferRenderer('n.xlsx', '')).toBe('xlsx');
    expect(inferRenderer('o.pptx', '')).toBe('pptx');
    expect(inferRenderer('p.html', '')).toBe('html');
    expect(inferRenderer('q.zip', '')).toBe('zip');
    expect(inferRenderer('r.mp3', '')).toBe('audio');
    expect(inferRenderer('s.mp4', '')).toBe('video');
  });
  it('mime 前缀兜底无扩展名或未知扩展名场景', () => {
    expect(inferRenderer('noext', 'text/plain')).toBe('text');
    expect(inferRenderer('unknown.xyz', 'application/pdf')).toBe('pdf');
    expect(inferRenderer('blob', 'image/png')).toBe('image');
  });
  it('unknown 格式降级为 meta,不伪造支持', () => {
    expect(inferRenderer('weird.xyz', 'application/x-unknown')).toBe('meta');
    expect(inferRenderer('nope.xyz', '')).toBe('meta');
  });
});

describe('cacheVersionOf', () => {
  it('size+mtime 组成稳定版本键', () => {
    expect(cacheVersionOf(1024, 1700000000000)).toBe('1024:1700000000000');
    expect(cacheVersionOf(1024)).toBe('1024:0');
    expect(cacheVersionOf(1024, 0)).toBe('1024:0');
  });
});

describe('buildDescriptor', () => {
  it('attachment 来源返回 asset_id 开头的稳定 id', () => {
    const target = makeTarget({ source: 'attachment', asset_id: 'asset-f25b', display_name: 'attachment.txt' });
    const { descriptor } = buildDescriptor(target, { mime: 'text/plain', size: 100, mtimeMs: 1700000000000 });
    expect(descriptor.id).toBe('att:asset-f25b');
    expect(descriptor.renderer).toBe('text');
    expect(descriptor.kind).toBe('attachment');
    expect(descriptor.version).toBe('100:1700000000000');
  });
  it('deliverable 来源包含 session_id+相对路径', () => {
    const target = makeTarget({
      source: 'deliverable',
      session_id: 'sess-70220f53',
      deliverable_path: 'out/report.md',
      display_name: 'report.md',
    });
    const { descriptor } = buildDescriptor(target, { mime: 'text/markdown', size: 2048 });
    expect(descriptor.id).toBe('del:sess-70220f53:out/report.md');
    expect(descriptor.renderer).toBe('markdown');
    expect(descriptor.kind).toBe('deliverable');
  });
  it('live_app 来源使用 URL 作稳定 id,runable=true', () => {
    const target = makeTarget({
      source: 'live_app',
      live_url: 'http://localhost:5173',
      display_name: 'dev page',
    });
    const { descriptor } = buildDescriptor(target, { mime: 'text/html', size: 0 });
    expect(descriptor.id).toBe('live:http://localhost:5173');
    expect(descriptor.caps.runnable).toBe(true);
  });

  it('代码/文本 renderer 只声明已实装能力:可读、不可运行', () => {
    const target = makeTarget({ source: 'deliverable', deliverable_path: 'a.tsx', display_name: 'a.tsx' });
    const { descriptor } = buildDescriptor(target, { mime: 'text/typescript', size: 1000 });
    expect(descriptor.renderer).toBe('code');
    expect(descriptor.caps).toEqual({ readable: true, runnable: false });
  });
  it('图片 renderer 只声明已实装能力', () => {
    const target = makeTarget({ source: 'attachment', asset_id: 'img-1', display_name: 'photo.png' });
    const { descriptor } = buildDescriptor(target, { mime: 'image/png', size: 50_000 });
    expect(descriptor.renderer).toBe('image');
    expect(descriptor.caps).toEqual({ readable: true, runnable: false });
  });
  it('PDF renderer 不再声称分页/搜索/缩放', () => {
    const target = makeTarget({ source: 'attachment', asset_id: 'pdf-1', display_name: 'report.pdf' });
    const { descriptor } = buildDescriptor(target, { mime: 'application/pdf', size: 200_000 });
    expect(descriptor.renderer).toBe('pdf');
    expect(descriptor.caps).toEqual({ readable: true, runnable: false });
    expect(descriptor.available_actions).not.toContain('pagePrev');
  });
  it('meta renderer:无 readable,available_actions 仍给 external', () => {
    const target = makeTarget({ source: 'attachment', asset_id: 'bin-1', display_name: 'mystery.xyz' });
    const { descriptor, reason } = buildDescriptor(target, { mime: 'application/x-unknown', size: 500 });
    expect(descriptor.renderer).toBe('meta');
    expect(descriptor.caps.readable).toBe(false);
    expect(reason).toMatch(/未知格式/);
    expect(descriptor.available_actions).toContain('externalOpen');
    expect(descriptor.available_actions).toContain('revealInFileManager');
  });

  it('Office 格式声明结构化预览,不声称分页/搜索/编辑', () => {
    const target = makeTarget({ source: 'attachment', asset_id: 'docx-1', display_name: 'doc.docx' });
    const { descriptor } = buildDescriptor(target, { mime: 'application/vnd.openxmlformats-officedocument.wordprocessingml.document', size: 30_000 });
    expect(descriptor.renderer).toBe('docx');
    expect(descriptor.warnings.some((w) => w.includes('结构化预览'))).toBe(true);
    expect(descriptor.available_actions).not.toContain('edit');
    expect(descriptor.available_actions).not.toContain('pagePrev');
  });
  it('旧版 .doc 降级为 meta,不冒充 Office 预览', () => {
    const target = makeTarget({ source: 'attachment', asset_id: 'old-doc', display_name: 'old.doc' });
    const { descriptor } = buildDescriptor(target, { mime: 'application/msword', size: 30_000 });
    expect(descriptor.renderer).toBe('meta');
    expect(descriptor.caps.readable).toBe(false);
    expect(descriptor.warnings.some((w) => w.includes('旧版二进制'))).toBe(true);
  });
  it('旧版 .xls 与 7z/rar 不冒充可解析格式', () => {
    const xls = buildDescriptor(
      makeTarget({ source: 'attachment', asset_id: 'old-xls', display_name: 'old.xls' }),
      { mime: 'application/vnd.ms-excel', size: 30_000 },
    ).descriptor;
    expect(xls.renderer).toBe('meta');
    expect(xls.warnings.some((w) => w.includes('旧版二进制'))).toBe(true);

    const sevenZip = buildDescriptor(
      makeTarget({ source: 'attachment', asset_id: '7z-1', display_name: 'a.7z' }),
      { mime: 'application/x-7z-compressed', size: 1000 },
    ).descriptor;
    expect(sevenZip.renderer).toBe('meta');
    const rar = buildDescriptor(
      makeTarget({ source: 'attachment', asset_id: 'rar-1', display_name: 'a.rar' }),
      { mime: 'application/vnd.rar', size: 1000 },
    ).descriptor;
    expect(rar.renderer).toBe('meta');
  });
  it('音视频不出现翻页动作,但可读', () => {
    const audio = buildDescriptor(
      makeTarget({ source: 'attachment', asset_id: 'a-1', display_name: 'a.mp3' }),
      { mime: 'audio/mpeg', size: 1000 },
    ).descriptor;
    expect(audio.renderer).toBe('audio');
    expect(audio.caps.readable).toBe(true);
    expect(audio.available_actions).not.toContain('pagePrev');
    const video = buildDescriptor(
      makeTarget({ source: 'attachment', asset_id: 'v-1', display_name: 'v.mp4' }),
      { mime: 'video/mp4', size: 1000 },
    ).descriptor;
    expect(video.renderer).toBe('video');
    expect(video.available_actions).not.toContain('pageNext');
  });
  it('超过大文件阈值触发 size 警告', () => {
    const target = makeTarget({ source: 'attachment', asset_id: 'big-code', display_name: 'huge.c' });
    const { descriptor } = buildDescriptor(target, { mime: 'text/plain', size: 3 * 1024 * 1024 });
    expect(descriptor.warnings.some((w) => w.includes('大文件'))).toBe(true);
  });
  it('空文件加"文件为空"警告', () => {
    const target = makeTarget({ source: 'attachment', asset_id: 'empty-txt', display_name: 'empty.txt' });
    const { descriptor } = buildDescriptor(target, { mime: 'text/plain', size: 0 });
    expect(descriptor.warnings.some((w) => w.includes('文件为空'))).toBe(true);
  });

  it('available_actions 只含已实装动作,不含引用管理/编辑器动作', () => {
    const target = makeTarget({ source: 'attachment', asset_id: 'att', display_name: 'att.txt' });
    const { descriptor } = buildDescriptor(target, { mime: 'text/plain', size: 10 });
    expect(descriptor.available_actions).toEqual(
      expect.arrayContaining(['copy', 'externalOpen', 'revealInFileManager', 'refresh']),
    );
    for (const removed of ['unlinkRef', 'deleteRef', 'edit', 'diff', 'rollback', 'saveAs', 'search', 'zoomIn']) {
      expect(descriptor.available_actions).not.toContain(removed);
    }
  });
  it('deliverable 来源含 toggleSource(文本类),不含编辑/回滚', () => {
    const target = makeTarget({
      source: 'deliverable', session_id: 's', deliverable_path: 'a.md', display_name: 'a.md',
    });
    const { descriptor } = buildDescriptor(target, { mime: 'text/markdown', size: 10 });
    expect(descriptor.available_actions).toContain('toggleSource');
    expect(descriptor.available_actions).not.toContain('edit');
    expect(descriptor.available_actions).not.toContain('rollback');
  });
});
