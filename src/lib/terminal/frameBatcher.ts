//! 终端输出合帧 —— 高频输出(编译日志、`dir /s`)会把每个 2KB 块都变成一次
//! xterm.write,每秒上百次会挤占主线程(§9.2「终端输出不阻塞聊天滚动」「输入回显 ≤50ms」)。
//!
//! 策略(自适应,保证不牺牲回显时延):
//! - 距上次写入已超过一个窗口 → 立即写(低频/击键回显路径,零附加延迟)
//! - 一个窗口内连续到达的后续块 → 合并成一次写(高频刷屏路径,写入次数按窗口收敛)
//! - 超长块(整屏重绘/粘贴)→ 立即写,避免拼出超大字符串反而更慢
//!
//! seq 去重不在这里做:去重属于协议层(TerminalView 的 lastSeq),
//! 本模块只负责「同样的数据,更少的写入次数」。

export interface FrameBatcher {
  /** 追加一块输出(空串忽略) */
  push: (data: string) => void;
  /** 立刻写出当前缓冲 */
  flush: () => void;
  /** 丢弃并停止(停止前会把已缓冲内容写出) */
  dispose: () => void;
  /** 实际调用 write 的次数(埋点/测试用) */
  writeCount: () => number;
}

/** 单块超过该长度直接写:拼接只会让单次渲染更慢 */
export const BATCH_IMMEDIATE_ABOVE = 8192;

export function createFrameBatcher(
  write: (data: string) => void,
  windowMs = 16,
): FrameBatcher {
  let pending: string[] = [];
  let timer: ReturnType<typeof setTimeout> | null = null;
  let lastWriteAt = Number.NEGATIVE_INFINITY;
  let writes = 0;
  let disposed = false;

  const flush = () => {
    if (timer !== null) {
      clearTimeout(timer);
      timer = null;
    }
    if (pending.length === 0) return;
    const data = pending.join('');
    pending = [];
    lastWriteAt = Date.now();
    if (disposed) return;
    writes += 1;
    write(data);
  };

  return {
    push(data) {
      if (disposed || !data) return;
      if (data.length >= BATCH_IMMEDIATE_ABOVE) {
        pending.push(data);
        flush();
        return;
      }
      // 低频路径:窗口内没有别的写入,直接落屏,不引入额外帧延迟
      if (timer === null && Date.now() - lastWriteAt >= windowMs) {
        pending.push(data);
        flush();
        return;
      }
      pending.push(data);
      if (timer === null) timer = setTimeout(flush, windowMs);
    },
    flush,
    dispose() {
      flush();
      disposed = true;
    },
    writeCount: () => writes,
  };
}
