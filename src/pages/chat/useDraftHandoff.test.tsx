// @vitest-environment jsdom
//! 附件「插入当前会话」队列:图片附件必须补读 data URL,否则视觉模型看不到截图。
import { act, useState } from 'react';
import { createRoot, type Root } from 'react-dom/client';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import type { AttachmentMeta } from '../../lib/ipc';

const readAttachmentData = vi.hoisted(() => vi.fn());
const validateAttachmentFiles = vi.hoisted(() => vi.fn());
const saveAttachment = vi.hoisted(() => vi.fn());
const recordAttachmentRejects = vi.hoisted(() => vi.fn());

vi.mock('../../lib/ipc', async (importOriginal) => {
  const actual = await importOriginal<typeof import('../../lib/ipc')>();
  return {
    ...actual,
    readAttachmentData,
    validateAttachmentFiles,
    saveAttachment,
    recordAttachmentRejects,
  };
});

import { useDraftHandoff } from './useDraftHandoff';
import { useAttachmentInsertStore } from '../../stores/attachmentInsert';

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

function meta(over: Partial<AttachmentMeta>): AttachmentMeta {
  return {
    name: '截图-1.png',
    path: 'p1',
    kind: 'image',
    size: 10,
    extracted_text: null,
    ...over,
  };
}

let api: ReturnType<typeof useDraftHandoff> | null = null;
let lastError = '';
let lastNotice = '';

function Harness({ sessionId }: { sessionId: string }) {
  const [atts, setAtts] = useState<AttachmentMeta[]>([]);
  const [imgs, setImgs] = useState<Record<string, string>>({});
  api = useDraftHandoff({
    sessionId,
    setComposerText: () => {},
    pendingAttachments: atts,
    pendingImages: imgs,
    setPendingAttachments: setAtts,
    setPendingImages: setImgs,
    onSend: () => {},
    onError: (m) => {
      lastError = m;
    },
    onNotice: (m) => {
      lastNotice = m;
    },
  });
  return (
    <div id="probe">
      {atts.map((a) => a.name).join(',')}|{JSON.stringify(imgs)}
    </div>
  );
}

let container: HTMLDivElement;
let root: Root;

beforeEach(() => {
  api = null;
  lastError = '';
  lastNotice = '';
  useAttachmentInsertStore.setState({ queue: null });
  readAttachmentData.mockReset();
  validateAttachmentFiles.mockReset().mockReturnValue(null);
  saveAttachment.mockReset();
  recordAttachmentRejects.mockReset().mockResolvedValue(undefined);
  container = document.createElement('div');
  document.body.appendChild(container);
  root = createRoot(container);
});

afterEach(() => {
  act(() => root.unmount());
  container.remove();
});

async function flush() {
  await act(async () => {
    await Promise.resolve();
    await Promise.resolve();
  });
}

describe('useDraftHandoff 附件插入队列', () => {
  it('图片附件追加到输入框并补读 data URL', async () => {
    readAttachmentData.mockResolvedValue('data:image/png;base64,SHOT');
    act(() => root.render(<Harness sessionId="s1" />));
    act(() => useAttachmentInsertStore.getState().enqueue('s1', [meta({})]));
    await flush();
    expect(readAttachmentData).toHaveBeenCalledWith('p1');
    expect(container.textContent).toContain('截图-1.png');
    expect(container.textContent).toContain('data:image/png;base64,SHOT');
  });

  it('非图片附件不读取附件数据', async () => {
    act(() => root.render(<Harness sessionId="s1" />));
    act(() =>
      useAttachmentInsertStore.getState().enqueue('s1', [meta({ name: 'a.txt', path: 'p2', kind: 'text' })]),
    );
    await flush();
    expect(readAttachmentData).not.toHaveBeenCalled();
    expect(container.textContent).toContain('a.txt');
  });

  it('图片读取失败时仍保留附件占位,不写入图片数据', async () => {
    readAttachmentData.mockRejectedValue(new Error('读取失败'));
    act(() => root.render(<Harness sessionId="s1" />));
    act(() => useAttachmentInsertStore.getState().enqueue('s1', [meta({})]));
    await flush();
    expect(container.textContent).toContain('截图-1.png');
    expect(container.textContent).toContain('|{}');
  });

  it('无会话时不消费队列', async () => {
    act(() => root.render(<Harness sessionId="" />));
    act(() => useAttachmentInsertStore.getState().enqueue('s1', [meta({})]));
    await flush();
    expect(container.textContent).not.toContain('截图-1.png');
    expect(useAttachmentInsertStore.getState().queue?.sessionId).toBe('s1');
  });

  it('选择文件后落盘附件,移除后从输入框清空', async () => {
    saveAttachment.mockResolvedValue(meta({ name: 'a.txt', path: 'p3', kind: 'text' }));
    act(() => root.render(<Harness sessionId="s1" />));
    await act(async () => {
      await api?.handlePickFiles([new File(['hello'], 'a.txt', { type: 'text/plain' })]);
    });
    expect(saveAttachment).toHaveBeenCalledWith('s1', 'a.txt', expect.any(String));
    expect(container.textContent).toContain('a.txt');
    act(() => api?.handleRemoveAttachment(0));
    expect(container.textContent).not.toContain('a.txt');
  });

  it('空文件列表只提示,不落盘', async () => {
    act(() => root.render(<Harness sessionId="s1" />));
    await act(async () => {
      await api?.handlePickFiles([], '文件夹为空');
    });
    expect(lastNotice).toBe('文件夹为空');
    expect(saveAttachment).not.toHaveBeenCalled();
  });

  it('超过数量的文件直接报错,不落盘', async () => {
    validateAttachmentFiles.mockReturnValue('附件数量超过上限');
    act(() => root.render(<Harness sessionId="s1" />));
    await act(async () => {
      await api?.handlePickFiles([new File(['x'], 'b.txt', { type: 'text/plain' })]);
    });
    expect(lastError).toContain('上限');
    expect(saveAttachment).not.toHaveBeenCalled();
  });

  it('拖入文件夹被跳过的文件记录拒绝原因', async () => {
    act(() => root.render(<Harness sessionId="s1" />));
    await act(async () => {
      await api?.handlePickFiles([], '已跳过 1 个文件', [{ name: 'bad.exe', reason: '黑名单扩展名' }]);
    });
    expect(recordAttachmentRejects).toHaveBeenCalledWith('s1', [
      { name: 'bad.exe', reason: '黑名单扩展名', source: 'import' },
    ]);
    expect(lastNotice).toBe('已跳过 1 个文件');
  });

  it('选择图片时把 data URL 记入待发图片', async () => {
    saveAttachment.mockResolvedValue(meta({ name: 'x.png', path: 'p4', kind: 'image' }));
    act(() => root.render(<Harness sessionId="s1" />));
    await act(async () => {
      await api?.handlePickFiles([new File(['png'], 'x.png', { type: 'image/png' })]);
    });
    expect(container.textContent).toContain('x.png');
    expect(container.textContent).toContain('data:image/png;base64,');
  });

  it('队列属于其他会话时不消费', async () => {
    act(() => root.render(<Harness sessionId="s1" />));
    act(() => useAttachmentInsertStore.getState().enqueue('s2', [meta({})]));
    await flush();
    expect(container.textContent).not.toContain('截图-1.png');
    expect(useAttachmentInsertStore.getState().queue?.sessionId).toBe('s2');
  });
});
