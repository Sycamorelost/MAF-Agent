//! xterm.js 终端视图 —— 单个 PTY 会话的显示与输入层。
//!
//! 职责边界:
//! - 显示:PTY 输出 event → terminal.write
//! - 输入:term.onData → terminal_input IPC(用户键盘)
//! - 尺寸:ResizeObserver → fit → terminal_resize IPC
//! - 回放:按 seq 去重,只接受严格递增的输出

import { useEffect, useRef } from 'react';
import { Terminal } from '@xterm/xterm';
import { FitAddon } from '@xterm/addon-fit';
import { WebLinksAddon } from '@xterm/addon-web-links';
import '@xterm/xterm/css/xterm.css';

import {
  terminalInput,
  terminalReplay,
  terminalResize,
  watchTerminalExit,
  watchTerminalOutput,
  type TerminalOutputPayload,
} from '../../lib/ipc/terminal';
import { perfTracker } from '../../lib/perf/marks';
import { UI_SCALE_EVENT, readUiScale } from '../../lib/uiScale';
import { createFrameBatcher } from '../../lib/terminal/frameBatcher';

/** xterm 字号不读 CSS 变量,按同一比例换算像素,随「字体大小」缩放。 */
const BASE_FONT_PX = 13;
function termFontSize(): number {
  return Math.max(9, Math.round(BASE_FONT_PX * readUiScale()));
}

interface Props {
  terminalId: string;
  /** 只读模式(Agent 任务输出标签)—— 不向 PTY 写 stdin */
  readOnly?: boolean;
  /** 是否为当前可见标签:可见时抢焦点,否则首次回车会落到别处 */
  active?: boolean;
  /** 递增即重新抢一次焦点(用户点了终端标签,焦点被按钮抢走时用) */
  focusTick?: number;
  onExit?: (code: number | null) => void;
}

export function TerminalView({
  terminalId,
  readOnly = false,
  active = true,
  focusTick = 0,
  onExit,
}: Props) {
  const hostRef = useRef<HTMLDivElement>(null);
  const termRef = useRef<Terminal | null>(null);
  // onExit 存 ref:调用方每次渲染都会传新的箭头函数,直接放进依赖会让
  // 主 effect 每次渲染都重建 xterm(整屏重绘、重新回放、焦点丢失)。
  const onExitRef = useRef(onExit);
  useEffect(() => {
    onExitRef.current = onExit;
  }, [onExit]);

  useEffect(() => {
    const host = hostRef.current;
    if (!host) return;

    const term = new Terminal({
      fontFamily: 'Consolas, "Cascadia Mono", "Microsoft YaHei Mono", monospace',
      fontSize: termFontSize(),
      lineHeight: 1.2,
      cursorBlink: true,
      scrollback: 5000,
      convertEol: false,
      theme: { background: '#1e1e1e', foreground: '#d4d4d4' },
    });
    const fit = new FitAddon();
    term.loadAddon(fit);
    term.loadAddon(new WebLinksAddon());
    term.open(host);
    termRef.current = term;

    // 初始尺寸
    requestAnimationFrame(() => {
      try { fit.fit(); } catch { /* 面板未布局时忽略 */ }
      void terminalResize(terminalId, term.cols, term.rows).catch(() => {});
    });

    // seq 去重:PTY 事件保证单调递增
    let lastSeq = 0;
    let disposed = false;
    // 回放完成前的实时输出先缓存,避免与回放块重复或乱序
    let ready = false;
    const pending: TerminalOutputPayload[] = [];
    // 最近一次键盘输入的时刻,用于 terminal.echo 时延
    let inputAt = 0;

    // 高频输出合帧:同一窗口内的块合并成一次 write(§9.2)。
    // 但只在「真的高频」时启用:低频逐块直写,回显时延不受影响。
    const batch = createFrameBatcher((data) => term.write(data));
    let highRate = false;
    let rateWindowStart = performance.now();
    let chunksInWindow = 0;

    const emit = (data: string) => {
      const now = performance.now();
      if (now - rateWindowStart > 1000) {
        rateWindowStart = now;
        chunksInWindow = 0;
        highRate = false;
      }
      chunksInWindow += 1;
      if (chunksInWindow > 40) highRate = true;
      if (highRate) batch.push(data);
      else term.write(data);
    };

    const write = (payload: TerminalOutputPayload) => {
      if (payload.seq <= lastSeq) return;
      lastSeq = payload.seq;
      emit(payload.data);
    };

    void watchTerminalOutput(terminalId, (payload) => {
      if (disposed) return;
      if (!ready) {
        pending.push(payload);
        return;
      }
      // §9.2 terminal.echo ≤50ms:键盘输入到第一块回显的时延
      if (inputAt > 0) {
        const dt = performance.now() - inputAt;
        inputAt = 0;
        // 超过 2s 的"回显"其实是别的输出(后台进程刷屏等),不计入时延
        if (dt <= 2000) perfTracker.record('terminal.echo', dt);
      }
      write(payload);
    });

    // 重挂/切回:先回放后端有界缓冲,再放行实时流(顺序与实时流一致,不额外延迟)
    void terminalReplay(terminalId, 0, 2000)
      .then((chunks) => {
        if (disposed) return;
        for (const c of chunks) write(c);
      })
      .catch(() => {
        /* 终端已不在(例如已停止)时无内容可回放 */
      })
      .finally(() => {
        if (disposed) return;
        ready = true;
        for (const p of pending) write(p);
        pending.length = 0;
      });

    void watchTerminalExit(terminalId, (payload) => {
      if (disposed) return;
      // 先把已缓冲输出写出,退出提示不会插到旧输出前面
      batch.flush();
      term.write(`\r\n\x1b[33m[进程已退出, code=${payload.exit_code ?? '?'}]\x1b[0m\r\n`);
      onExitRef.current?.(payload.exit_code);
    });

    // 用户键盘 → PTY stdin(只读模式不写)
    const dataSub = readOnly
      ? null
      : term.onData((data) => {
          if (!data) return;
          inputAt = performance.now();
          void terminalInput(terminalId, data).catch(() => {});
        });

    // 尺寸/字号变化 → 合并后 fit。
    // 直接在 ResizeObserver 回调里 fit 会再次改变尺寸,触发
    // "ResizeObserver loop completed with undelivered notifications";
    // 这里合并到一次延迟执行,既避免告警也避免抖动时反复 resize PTY。
    let fitTimer: ReturnType<typeof setTimeout> | null = null;
    const scheduleFit = () => {
      if (fitTimer !== null) return;
      fitTimer = setTimeout(() => {
        fitTimer = null;
        try {
          fit.fit();
        } catch {
          return;
        }
        void terminalResize(terminalId, term.cols, term.rows).catch(() => {});
      }, 60);
    };

    const ro = new ResizeObserver(() => scheduleFit());
    ro.observe(host);

    // 字体缩放:xterm 字号按像素算,必须显式跟随并重新 fit,否则行列与视觉不一致
    const onScale = () => {
      term.options.fontSize = termFontSize();
      scheduleFit();
    };
    window.addEventListener(UI_SCALE_EVENT, onScale);

    return () => {
      disposed = true;
      window.removeEventListener(UI_SCALE_EVENT, onScale);
      if (fitTimer !== null) clearTimeout(fitTimer);
      ro.disconnect();
      dataSub?.dispose();
      batch.dispose();
      term.dispose();
      termRef.current = null;
    };
  }, [terminalId, readOnly]);

  // 切换到本标签 / 首次挂载时把焦点交给终端。
  // 不做的话,用户直接敲回车会落到页面上,表现为"首次回车不提交"。
  //
  // 为什么不是聚焦一次就算了:xterm 的 open() 内部走 rAF 布局,可能在聚焦之后
  // 重建 helper textarea 并夺走焦点;切页签回来时窗口焦点也会重排。
  // 这里轮询到 activeElement 真的落进终端为止(有上限),并跟随窗口重新激活。
  useEffect(() => {
    if (!active || readOnly) return;
    void focusTick; // 仅作为"再抢一次焦点"的信号,不参与计算
    const host = hostRef.current;
    let tries = 0;
    let timer = 0;

    const attempt = () => {
      const t = termRef.current;
      if (!t) return;
      t.focus();
      tries += 1;
      const ae = document.activeElement;
      const landed = !!host && !!ae && host.contains(ae);
      if (!landed && tries < 20) timer = window.setTimeout(attempt, 100);
    };

    attempt();
    const onWindowFocus = () => attempt();
    window.addEventListener('focus', onWindowFocus);

    return () => {
      window.clearTimeout(timer);
      window.removeEventListener('focus', onWindowFocus);
    };
  }, [active, readOnly, focusTick]);

  return <div ref={hostRef} className="term-view" onMouseDown={() => termRef.current?.focus()} />;
}
