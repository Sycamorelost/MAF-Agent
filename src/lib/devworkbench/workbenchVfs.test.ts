import { describe, expect, it, vi } from 'vitest';
import { baselineOf, workbenchVfs } from './workbenchVfs';
import { makeMemoryVfs } from './apply';

vi.mock('../ipc/fs', () => ({
  fsReadSnapshot: vi.fn((path: string) => {
    if (path === 'missing.ts') return Promise.resolve(null);
    if (path === 'huge.ts') return Promise.reject(new Error('超过精确读取上限'));
    return Promise.resolve({ text: `content:${path}`, bytes: 10 });
  }),
  fsWriteText: vi.fn(),
  fsDelete: vi.fn(),
}));

import { fsDelete, fsReadSnapshot, fsWriteText } from '../ipc/fs';

describe('workbenchVfs', () => {
  it('get 走精确读取;只有不存在才返回 null', async () => {
    const vfs = workbenchVfs('sess-1');
    expect(await vfs.get('a.ts')).toBe('content:a.ts');
    expect(await vfs.get('missing.ts')).toBeNull();
    expect(fsReadSnapshot).toHaveBeenCalledWith('a.ts', 'sess-1', expect.any(Number));
  });

  it('get 读取失败必须抛出,不能伪装成新建文件', async () => {
    const vfs = workbenchVfs('sess-1');
    await expect(vfs.get('huge.ts')).rejects.toThrow('超过精确读取上限');
  });

  it('put 复用 fsWriteText 并带 sessionId', async () => {
    const vfs = workbenchVfs('sess-1');
    await vfs.put('a.ts', 'hello');
    expect(fsWriteText).toHaveBeenCalledWith('a.ts', 'hello', 'sess-1');
  });

  it('delete 复用 fsDelete', async () => {
    const vfs = workbenchVfs(null);
    await vfs.delete('a.ts');
    expect(fsDelete).toHaveBeenCalledWith('a.ts', null);
  });
});

describe('baselineOf', () => {
  it('存在的文件返回内容散列与大小', async () => {
    const vfs = makeMemoryVfs({ 'a.ts': 'hello' });
    const b = await baselineOf('a.ts', vfs);
    expect(b.path).toBe('a.ts');
    expect(b.size).toBe(5);
    expect(b.hash).toBeTruthy();
    expect(b.hash).not.toBe('');
  });

  it('不存在的文件散列为空', async () => {
    const vfs = makeMemoryVfs({});
    const b = await baselineOf('a.ts', vfs);
    expect(b.hash).toBe('');
    expect(b.size).toBe(0);
  });
});
