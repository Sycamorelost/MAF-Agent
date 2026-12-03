import { beforeEach, describe, expect, it, vi, type Mock } from 'vitest';

import { fetchContent } from './content';
import type { PreviewTarget } from './types';

vi.mock('../ipc/preview', () => ({
  previewGetAssetInfo: vi.fn(),
  previewGetAssetInfoByPath: vi.fn(),
  previewReadAttachmentText: vi.fn(),
  previewReadBinary: vi.fn(),
  previewReadOffice: vi.fn(),
  previewReadZip: vi.fn(),
}));
vi.mock('../ipc/fs', () => ({ fsReadText: vi.fn() }));

import { previewGetAssetInfo, previewReadBinary, previewReadZip } from '../ipc/preview';

const zipMock = previewReadZip as Mock;
const binaryMock = previewReadBinary as Mock;

function target(partial: Partial<PreviewTarget> & Pick<PreviewTarget, 'source' | 'display_name'>): PreviewTarget {
  return { requested_mode: 'auto', ...partial };
}

beforeEach(() => {
  vi.clearAllMocks();
});

describe('fetchContent · ZIP 统一路由', () => {
  it('附件 ZIP 只传 asset_id,后端按来源解析', async () => {
    zipMock.mockResolvedValue({
      name: 'a.zip',
      entries: [{ path: 'a.txt', size: 3, compressed: 3, is_dir: false }],
      total: 1,
      truncated: false,
    });
    const c = await fetchContent(
      target({ source: 'attachment', asset_id: 'asset-1', session_id: 's1', display_name: 'a.zip' }),
      { size: 100, mime: 'application/zip' },
    );
    expect(zipMock).toHaveBeenCalledWith({
      source: 'attachment',
      asset_id: 'asset-1',
      path: null,
      session_id: 's1',
    });
    expect(c).toMatchObject({ kind: 'zip', name: 'a.zip', total: 1 });
  });

  it('产物 ZIP 传相对路径与 session,不读 data URL', async () => {
    zipMock.mockResolvedValue({ name: 'w.zip', entries: [], total: 0, truncated: false });
    const c = await fetchContent(
      target({ source: 'deliverable', deliverable_path: 'dist/w.zip', session_id: 's2', display_name: 'w.zip' }),
      { size: 100, mime: 'application/zip' },
    );
    expect(zipMock).toHaveBeenCalledWith({
      source: 'deliverable',
      path: 'dist/w.zip',
      session_id: 's2',
    });
    expect(c.kind).toBe('zip');
    expect(binaryMock).not.toHaveBeenCalled();
  });

  it('7z/rar 不冒充 zip,仍按二进制读取', async () => {
    binaryMock.mockResolvedValue({
      mime: 'application/octet-stream',
      size: 100,
      data_url: 'data:application/octet-stream;base64,AAAA',
    });
    const c = await fetchContent(
      target({ source: 'deliverable', deliverable_path: 'a.7z', display_name: 'a.7z' }),
      { size: 100, mime: 'application/x-7z-compressed' },
    );
    expect(zipMock).not.toHaveBeenCalled();
    expect(c.kind).toBe('dataUrl');
  });

  it('产物 PDF 走统一二进制命令,不再受图片白名单限制', async () => {
    binaryMock.mockResolvedValue({
      mime: 'application/pdf',
      size: 100,
      data_url: 'data:application/pdf;base64,JVBERi0=',
    });
    const c = await fetchContent(
      target({ source: 'deliverable', deliverable_path: 'docs/a.pdf', session_id: 's3', display_name: 'a.pdf' }),
      { size: 100, mime: 'application/pdf' },
    );
    expect(binaryMock).toHaveBeenCalledWith({
      source: 'deliverable',
      path: 'docs/a.pdf',
      session_id: 's3',
    });
    expect(c).toEqual({ kind: 'dataUrl', dataUrl: 'data:application/pdf;base64,JVBERi0=' });
  });

  it('附件二进制同样走统一命令,不依赖 stored_path 直读', async () => {
    (previewGetAssetInfo as Mock).mockResolvedValue({
      asset_id: 'a1',
      stored_path: 'C:\\vault\\a.wav',
      display_name: 'a.wav',
      mime: 'audio/wav',
      size: 100,
      mtime_ms: 1,
      available: true,
    });
    binaryMock.mockResolvedValue({ mime: 'audio/wav', size: 100, data_url: 'data:audio/wav;base64,AAAA' });
    const c = await fetchContent(
      target({ source: 'attachment', asset_id: 'a1', session_id: 's1', display_name: 'a.wav' }),
      { size: 100, mime: 'audio/wav' },
    );
    expect(binaryMock).toHaveBeenCalledWith({
      source: 'attachment',
      asset_id: 'a1',
      path: null,
      session_id: 's1',
    });
    expect(c.kind).toBe('dataUrl');
  });

  it('后端 ZIP 失败时返回 error 内容,不抛异常', async () => {
    zipMock.mockRejectedValue(new Error('解析 zip 失败'));
    const c = await fetchContent(
      target({ source: 'deliverable', deliverable_path: 'x.zip', display_name: 'x.zip' }),
      { size: 100, mime: 'application/zip' },
    );
    expect(c).toEqual({ kind: 'error', reason: '解析 zip 失败' });
  });
});
