import { describe, expect, it } from 'vitest';
import { isNearBottom } from './useChatPageScroll';

describe('会话跟随底部判定', () => {
  it('80px 内跟随，非底端显示回到最新入口', () => {
    expect(isNearBottom(921, 2000, 1000)).toBe(true);
    expect(isNearBottom(920, 2000, 1000)).toBe(false);
    expect(isNearBottom(100, 2000, 1000)).toBe(false);
  });

  it('短会话和空会话不会误显示按钮', () => {
    expect(isNearBottom(0, 600, 600)).toBe(true);
    expect(isNearBottom(0, 0, 600)).toBe(true);
  });
});
