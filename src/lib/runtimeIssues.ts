//! 运行时错误证据(§8.4 console / pageerror 的本应用侧替代)。
//!
//! 不引入 Playwright(§11.1 已决策),但"页面报错时没有人知道"不可接受:
//! 这里采集主窗口的 error / unhandledrejection,有界保存在内存里,
//! 由「运行」页展示。只记消息与来源,**不记录请求体、令牌或完整堆栈**。

export interface RuntimeIssue {
  at: number;
  kind: 'error' | 'unhandledrejection';
  message: string;
  /** 出错文件或组件来源(有界) */
  source: string | null;
}

export const MAX_ISSUES = 20;
const MESSAGE_CAP = 500;

/** 浏览器自身的良性告警:不代表应用出错,记进来只会淹没真问题。 */
const BENIGN = [/ResizeObserver loop/i, /ResizeObserver loop completed with undelivered notifications/i];

function isBenign(message: string): boolean {
  return BENIGN.some((re) => re.test(message));
}

let issues: RuntimeIssue[] = [];
const listeners = new Set<() => void>();

function emit() {
  for (const l of listeners) l();
}

function push(issue: RuntimeIssue) {
  // 同一错误反复刷屏时只保留最新一条,避免把 20 条容量挤满
  const dup = issues.some((i) => i.message === issue.message && i.kind === issue.kind);
  const next = dup ? issues.filter((i) => !(i.message === issue.message && i.kind === issue.kind)) : issues;
  issues = [...next, issue].slice(-MAX_ISSUES);
  emit();
}

export function recordRuntimeIssue(issue: Omit<RuntimeIssue, 'at'> & { at?: number }): void {
  const raw = issue.message ?? '';
  if (!raw.trim()) return;
  if (isBenign(raw)) return;
  const message = raw.slice(0, MESSAGE_CAP);
  push({
    at: issue.at ?? Date.now(),
    kind: issue.kind,
    message,
    source: issue.source ? issue.source.slice(0, 200) : null,
  });
}

export function getRuntimeIssues(): RuntimeIssue[] {
  return issues;
}

export function subscribeRuntimeIssues(fn: () => void): () => void {
  listeners.add(fn);
  return () => {
    listeners.delete(fn);
  };
}

export function clearRuntimeIssues(): void {
  issues = [];
  emit();
}

interface CaptureTarget {
  addEventListener: (type: string, listener: (e: Event) => void) => void;
  removeEventListener: (type: string, listener: (e: Event) => void) => void;
}

/** 安装采集器,返回卸载函数(便于测试与热重载)。 */
export function installRuntimeIssueCapture(target: CaptureTarget): () => void {
  const onError = (e: Event) => {
    const err = e as ErrorEvent;
    recordRuntimeIssue({
      kind: 'error',
      message: err.message || String(err.error ?? 'unknown error'),
      source: err.filename ? `${err.filename}:${err.lineno ?? 0}` : null,
    });
  };
  const onRejection = (e: Event) => {
    const rej = e as PromiseRejectionEvent;
    const reason = rej.reason;
    recordRuntimeIssue({
      kind: 'unhandledrejection',
      message:
        reason instanceof Error
          ? reason.message
          : typeof reason === 'string'
            ? reason
            : JSON.stringify(reason ?? 'unknown rejection'),
      source: null,
    });
  };
  target.addEventListener('error', onError);
  target.addEventListener('unhandledrejection', onRejection);
  return () => {
    target.removeEventListener('error', onError);
    target.removeEventListener('unhandledrejection', onRejection);
  };
}
