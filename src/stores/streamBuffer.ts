//! 流式 delta 合批:首包直通、其余按 50ms 合批写入。
//!
//! 正文流与思考流走同一套缓冲/定时器逻辑,合并成一份实现,
//! 避免两处几乎相同的代码在超时、旧流丢弃等细节上各自演化。

const FLUSH_MS = 50;

export interface DeltaSink {
  /** 收到一个 delta;empty 表示当前累积内容为空,此时首包直通、不等合批。 */
  push(
    sessionId: string,
    delta: string,
    empty: boolean,
    flush: (sessionId: string, text: string) => void,
  ): void;
  /** 取消定时器并取走尚未刷出的缓冲(结束流时保证不丢字)。 */
  take(sessionId: string): string;
  /** 丢弃缓冲与定时器(旧流收尾)。 */
  discard(sessionId: string): void;
}

export function createDeltaSink(flushMs = FLUSH_MS): DeltaSink {
  const buffers: Record<string, string> = {};
  const timers: Record<string, ReturnType<typeof setTimeout> | undefined> = {};

  /** 清空某个会话的缓冲,返回其中未刷出的内容。 */
  const drain = (sessionId: string): string => {
    const timer = timers[sessionId];
    if (timer) {
      clearTimeout(timer);
      timers[sessionId] = undefined;
    }
    const pending = buffers[sessionId] ?? '';
    buffers[sessionId] = '';
    return pending;
  };

  return {
    push(sessionId, delta, empty, flush) {
      buffers[sessionId] = (buffers[sessionId] ?? '') + delta;
      if (timers[sessionId]) return;
      if (empty) {
        const pending = buffers[sessionId];
        buffers[sessionId] = '';
        flush(sessionId, pending);
        return;
      }
      timers[sessionId] = setTimeout(() => {
        timers[sessionId] = undefined;
        const pending = buffers[sessionId] ?? '';
        buffers[sessionId] = '';
        if (pending) flush(sessionId, pending);
      }, flushMs);
    },
    take: drain,
    discard(sessionId) {
      drain(sessionId);
    },
  };
}
