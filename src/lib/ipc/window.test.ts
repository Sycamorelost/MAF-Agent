import { describe, expect, it, vi } from 'vitest';
import { invoke } from '@tauri-apps/api/core';
import {
  popoutOpenState,
  setPopoutAlpha,
  toggleMainMaximize,
  togglePopout,
  trayMenuAction,
  trayMenuFit,
} from './window';

vi.mock('@tauri-apps/api/core', () => ({ invoke: vi.fn() }));
const mockInvoke = vi.mocked(invoke);

describe('窗口 / 托盘 IPC 参数组装', () => {
  it('托盘动作只传动作名', async () => {
    await trayMenuAction('popout');
    expect(mockInvoke).toHaveBeenCalledWith('tray_menu_action', { action: 'popout' });
  });

  it('菜单贴合使用后端 snake_case 字段', async () => {
    await trayMenuFit({
      width: 220,
      height: 160,
      cardWidth: 216,
      cardHeight: 156,
      offsetX: 2,
      offsetY: 2,
    });
    expect(mockInvoke).toHaveBeenCalledWith('tray_menu_fit', {
      width: 220,
      height: 160,
      cardWidth: 216,
      cardHeight: 156,
      offsetX: 2,
      offsetY: 2,
    });
  });

  it('小窗透明度与开关命令', async () => {
    await setPopoutAlpha(80);
    expect(mockInvoke).toHaveBeenCalledWith('set_popout_alpha', { alphaPct: 80 });
    await togglePopout();
    expect(mockInvoke).toHaveBeenCalledWith('toggle_popout');
    await popoutOpenState();
    expect(mockInvoke).toHaveBeenCalledWith('popout_open_state');
    await toggleMainMaximize();
    expect(mockInvoke).toHaveBeenCalledWith('toggle_main_maximize');
  });
});
