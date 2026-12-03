//! 开发工作台的定时器抽象:轮询逻辑共用一份 sleep。
//!
//! 注入 `TimerLike` 让单测用假定时器(不必真的等待),不注入时走全局 setTimeout。

export interface TimerLike {
  set: (fn: () => void, ms: number) => unknown;
  clear: (handle: unknown) => void;
}

const defaultTimer: TimerLike = {
  set: (fn, ms) => setTimeout(fn, ms),
  clear: (h) => clearTimeout(h as ReturnType<typeof setTimeout>),
};

/** 等待 ms 毫秒;可注入定时器。 */
export const sleep = (ms: number, timer?: TimerLike): Promise<void> =>
  new Promise<void>((resolve) => {
    (timer ?? defaultTimer).set(resolve, ms);
  });
