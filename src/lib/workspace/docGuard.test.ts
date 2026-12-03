import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

// 只关心守卫的决策链路:对话框本身由 ConfirmDialog 的静态渲染测试覆盖
vi.mock('../../components/confirmService', () => ({ uiChoose: vi.fn() }));

import { uiChoose } from '../../components/confirmService';
import {
  DOC_CLOSE_REMEMBER_KEY,
  confirmCloseDoc,
  registerDocGuard,
} from './docGuard';

const choose = vi.mocked(uiChoose);

/** node 环境没有 localStorage:用内存实现代替,并返回底层 Map 便于断言。 */
function useFakeStorage(initial: Record<string, string> = {}) {
  const map = new Map(Object.entries(initial));
  vi.stubGlobal('localStorage', {
    getItem: (k: string) => map.get(k) ?? null,
    setItem: (k: string, v: string) => { map.set(k, v); },
    removeItem: (k: string) => { map.delete(k); },
    clear: () => map.clear(),
    key: (i: number) => Array.from(map.keys())[i] ?? null,
    get length() { return map.size; },
  });
  return map;
}

function makeGuard(dirty: boolean) {
  const save = vi.fn(() => Promise.resolve(true));
  return { guard: { dirty: () => dirty, save }, save };
}

beforeEach(() => {
  choose.mockReset();
  useFakeStorage();
});

afterEach(() => {
  vi.unstubAllGlobals();
});

describe('confirmCloseDoc 关闭守卫', () => {
  it('未注册守卫的面板直接放行', async () => {
    await expect(confirmCloseDoc('pane-none')).resolves.toBe(true);
    expect(choose).not.toHaveBeenCalled();
  });

  it('未修改时直接关闭,不弹窗也不保存', async () => {
    const { guard, save } = makeGuard(false);
    const off = registerDocGuard('pane-clean', guard);
    await expect(confirmCloseDoc('pane-clean')).resolves.toBe(true);
    expect(choose).not.toHaveBeenCalled();
    expect(save).not.toHaveBeenCalled();
    off();
  });

  it('记住「保存」时直接保存并关闭', async () => {
    useFakeStorage({ [DOC_CLOSE_REMEMBER_KEY]: 'save' });
    const { guard, save } = makeGuard(true);
    const off = registerDocGuard('pane-save', guard);
    await expect(confirmCloseDoc('pane-save')).resolves.toBe(true);
    expect(save).toHaveBeenCalledTimes(1);
    expect(choose).not.toHaveBeenCalled();
    off();
  });

  it('记住「不保存」时直接关闭,不写盘', async () => {
    useFakeStorage({ [DOC_CLOSE_REMEMBER_KEY]: 'discard' });
    const { guard, save } = makeGuard(true);
    const off = registerDocGuard('pane-discard', guard);
    await expect(confirmCloseDoc('pane-discard')).resolves.toBe(true);
    expect(save).not.toHaveBeenCalled();
    expect(choose).not.toHaveBeenCalled();
    off();
  });

  it('用户取消时保持面板打开', async () => {
    choose.mockResolvedValue('cancel');
    const { guard, save } = makeGuard(true);
    const off = registerDocGuard('pane-cancel', guard);
    await expect(confirmCloseDoc('pane-cancel')).resolves.toBe(false);
    expect(save).not.toHaveBeenCalled();
    off();
  });

  it('用户选「不保存」时直接关闭', async () => {
    choose.mockResolvedValue('extra');
    const { guard, save } = makeGuard(true);
    const off = registerDocGuard('pane-extra', guard);
    await expect(confirmCloseDoc('pane-extra')).resolves.toBe(true);
    expect(save).not.toHaveBeenCalled();
    off();
  });

  it('用户选「保存并关闭」时执行保存,成功才关闭', async () => {
    choose.mockResolvedValue('confirm');
    const { guard, save } = makeGuard(true);
    const off = registerDocGuard('pane-confirm', guard);
    await expect(confirmCloseDoc('pane-confirm')).resolves.toBe(true);
    expect(save).toHaveBeenCalledTimes(1);
    off();
  });

  it('保存失败时保持面板打开', async () => {
    choose.mockResolvedValue('confirm');
    const save = vi.fn(() => Promise.resolve(false));
    const off = registerDocGuard('pane-fail', { dirty: () => true, save });
    await expect(confirmCloseDoc('pane-fail')).resolves.toBe(false);
    expect(save).toHaveBeenCalledTimes(1);
    off();
  });

  it('询问时带上记住键,由 ConfirmHost 负责落盘', async () => {
    choose.mockResolvedValue('cancel');
    const { guard } = makeGuard(true);
    const off = registerDocGuard('pane-remember', guard);
    await confirmCloseDoc('pane-remember');
    expect(choose).toHaveBeenCalledWith(expect.objectContaining({
      title: '文件有未保存的修改',
      confirmText: '保存并关闭',
      extraText: '不保存',
      cancelText: '取消',
      rememberKey: DOC_CLOSE_REMEMBER_KEY,
      rememberLabel: expect.stringContaining('记住'),
    }));
    off();
  });

  it('注销后不再拦截关闭', async () => {
    const { guard, save } = makeGuard(true);
    const off = registerDocGuard('pane-off', guard);
    off();
    await expect(confirmCloseDoc('pane-off')).resolves.toBe(true);
    expect(save).not.toHaveBeenCalled();
    expect(choose).not.toHaveBeenCalled();
  });
});
