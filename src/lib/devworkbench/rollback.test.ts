import { describe, expect, it, vi } from 'vitest';
import { backupTime, pickBackupsForChangeSet, rollbackChangeSet, rollbackChangeSets } from './rollback';
import type { FsBackup } from '../ipc/fs';
import type { ChangeSet } from './types';

const restoreMock = vi.fn();
const listMock = vi.fn();

vi.mock('../ipc/fs', () => ({
  fsBackupList: (...a: unknown[]) => listMock(...a),
  fsRestore: (...a: unknown[]) => restoreMock(...a),
}));

const backup = (over: Partial<FsBackup>): FsBackup => ({
  id: 'b1',
  rel: 'a.ts',
  created: '2026-01-01T00:00:00Z',
  bytes: 10,
  existed: true,
  session_id: 's',
  folder_id: null,
  ...over,
});

const cs = (over: Partial<ChangeSet> = {}): ChangeSet => ({
  id: 'cs-1',
  plan_id: 'p',
  created_at_ms: Date.parse('2026-01-01T00:00:00Z'),
  files: [],
  status: 'applied',
  ...over,
});

describe('backupTime', () => {
  it('解析 ISO 时间为毫秒', () => {
    expect(backupTime('2026-01-01T00:00:00Z')).toBe(Date.parse('2026-01-01T00:00:00Z'));
  });

  it('无法解析返回 0', () => {
    expect(backupTime('')).toBe(0);
    expect(backupTime('nonsense')).toBe(0);
  });
});

describe('pickBackupsForChangeSet', () => {
  it('只要变更集之后、且原来存在的备份', () => {
    const list = [
      backup({ id: 'before', created: '2025-12-31T00:00:00Z' }),
      backup({ id: 'after', created: '2026-01-02T00:00:00Z' }),
      backup({ id: 'newfile', created: '2026-01-02T00:00:00Z', existed: false }),
    ];
    const picked = pickBackupsForChangeSet(list, cs());
    expect(picked.map((b) => b.id)).toEqual(['after']);
  });
});

describe('rollbackChangeSet', () => {
  it('逆序还原属于该变更集的备份', async () => {
    listMock.mockResolvedValue([
      backup({ id: 'b1', created: '2026-01-02T00:00:00Z' }),
      backup({ id: 'b2', created: '2026-01-03T00:00:00Z' }),
    ]);
    restoreMock.mockReset();
    restoreMock.mockResolvedValue('ok');
    const res = await rollbackChangeSet(cs(), 'sess');
    expect(res.restored).toBe(2);
    expect(restoreMock.mock.calls.map((c) => c[0])).toEqual(['b2', 'b1']);
  });

  it('无匹配备份时给出说明而不报错', async () => {
    listMock.mockResolvedValue([backup({ id: 'old', created: '2020-01-01T00:00:00Z' })]);
    const res = await rollbackChangeSet(cs(), 'sess');
    expect(res.restored).toBe(0);
    expect(res.note).toBeTruthy();
  });

  it('单条还原失败只记录,不中断其余', async () => {
    listMock.mockResolvedValue([
      backup({ id: 'b1', created: '2026-01-02T00:00:00Z' }),
      backup({ id: 'b2', created: '2026-01-03T00:00:00Z' }),
    ]);
    restoreMock.mockReset();
    restoreMock.mockImplementation((id: string) =>
      id === 'b2' ? Promise.reject(new Error('locked')) : Promise.resolve('ok'),
    );
    const res = await rollbackChangeSet(cs(), 'sess');
    expect(res.restored).toBe(1);
    expect(res.failed).toHaveLength(1);
    expect(res.failed[0].id).toBe('b2');
  });

  it('备份列表读取失败时退化为空,不抛错', async () => {
    listMock.mockRejectedValue(new Error('db down'));
    const res = await rollbackChangeSet(cs(), null);
    expect(res.restored).toBe(0);
    expect(res.note).toBeTruthy();
  });
});

describe('rollbackChangeSets', () => {
  it('按变更集逆序回滚', async () => {
    listMock.mockResolvedValue([backup({ id: 'b1', created: '2026-01-02T00:00:00Z' })]);
    restoreMock.mockReset();
    restoreMock.mockResolvedValue('ok');
    const res = await rollbackChangeSets(
      [cs({ id: 'cs-1' }), cs({ id: 'cs-2' })],
      'sess',
    );
    expect(res.map((r) => r.changeSetId)).toEqual(['cs-2', 'cs-1']);
    expect(restoreMock).toHaveBeenCalledTimes(2);
  });
});
