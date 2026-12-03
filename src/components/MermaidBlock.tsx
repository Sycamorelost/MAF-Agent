/**
 * Mermaid v12 图表渲染器(DOM-first):
 *   1. 把 code 放进 <pre class="mermaid"> → 插入 host div
 *   2. mermaid.run({ nodes }) 把 pre 替换成 <svg>
 * 动态 import + code-split + securityLevel:strict。
 *
 * 宽度适配:不靠 ResizeObserver 重跑(清空重绘会闪烁/抖动),
 * 而是移除 svg 固定 width/height 保留 viewBox,靠 CSS max-width:100%;height:auto
 * 让浏览器原生缩放 —— 窗口 resize 零重绘。
 */
import { useEffect, useRef, useState } from 'react';

import { useInView } from '../lib/useInView';
import { getMermaid } from '../lib/mermaidSvg';

export default function MermaidBlock({ code }: { code: string }) {
  const hostRef = useRef<HTMLDivElement>(null);
  // 懒加载:mermaid 体积大,滚动到视口附近才真的 import 并绘制(不涉及动画参数)
  const { ref: viewRef, inView } = useInView<HTMLDivElement>();
  const [err, setErr] = useState<string | null>(null);
  const [done, setDone] = useState(false);

  useEffect(() => {
    if (!inView) return;
    let cancelled = false;
    setErr(null);
    setDone(false);

    void (async () => {
      const host = hostRef.current;
      if (!host) return;
      try {
        const mod = await getMermaid();
        if (cancelled || !hostRef.current) return;

        hostRef.current.innerHTML = '';
        const pre = document.createElement('pre');
        pre.className = 'mermaid';
        pre.textContent = code.trim();
        hostRef.current.appendChild(pre);

        await mod.run({ nodes: [pre] });
        if (cancelled || !hostRef.current) return;

        const svg = hostRef.current.querySelector('svg');
        if (!svg) {
          setErr('Mermaid 未生成 SVG');
          return;
        }
        // 宽度双向适配(内联 max-width 的值即图的自然宽,读取后移除):
        //  · 自然宽 ≤ 容器:放大充满,但不超过 2 倍(矢量等比不失真;小图放大过多会糊成大色块)
        //  · 自然宽 > 容器:保持原生尺寸,容器 overflow-x 滚动 —— 超宽图(如横向流程图)
        //    若缩到容器宽,文字会小到不可读、宽高比悬殊,不如原尺寸 + 滚动
        // 高度一律由 viewBox 比例推导,窗口 resize 零重绘。
        const natural = parseFloat(svg.style.maxWidth ?? '');
        svg.style.removeProperty('max-width');
        const cw = hostRef.current?.clientWidth ?? 0;
        if (natural > 0 && cw > 0) {
          svg.style.width = natural <= cw ? `${Math.min(cw, natural * 2)}px` : `${natural}px`;
        }
        svg.setAttribute('preserveAspectRatio', 'xMidYMid meet');
        setDone(true);
      } catch (e: unknown) {
        if (cancelled) return;
        const msg = e instanceof Error ? e.message : JSON.stringify(e);
        setErr(`Mermaid 渲染失败: ${msg}`);
      }
    })();

    return () => {
      cancelled = true;
    };
  }, [code, inView]);

  return (
    <div className="mermaid-block" ref={viewRef}>
      <div ref={hostRef} className="mermaid-svg" />
      {!done && !err && <div className="mermaid-loading">正在渲染图表…</div>}
      {err && <div className="mermaid-error">{err}</div>}
    </div>
  );
}
