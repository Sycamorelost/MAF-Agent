/**
 * ECharts 图表渲染器(DOM-first,与 MermaidBlock 同一套约定):
 *   1. 动态 import echarts/core(按需注册 bar/line/pie/scatter + SVG 渲染器)
 *   2. SSR 模式同步 setOption + renderToSVGString() 取出完整 SVG
 *   3. dispose 实例,移除 SVG 固定 width/height 保留 viewBox,交给 CSS 原生缩放
 * 宽度适配零重绘(不挂 ResizeObserver,避免清空重绘闪烁),导出 DOM 序列化即所见即所得。
 * 解析/渲染失败降级为普通代码块展示,不阻塞报告阅读。
 */
import { useEffect, useRef, useState } from 'react';

import { renderChartSvg } from '../lib/echartsSvg';

export default function EchartsBlock({ code }: { code: string }) {
  const hostRef = useRef<HTMLDivElement>(null);
  const [err, setErr] = useState<string | null>(null);
  const [done, setDone] = useState(false);

  useEffect(() => {
    let cancelled = false;
    setErr(null);
    setDone(false);

    void (async () => {
      const host = hostRef.current;
      if (!host) return;
      try {
        const width = Math.max(host.clientWidth, 240);
        const svgStr = await renderChartSvg(code, 'echarts', width, 360);
        if (cancelled || !hostRef.current) return;
        host.innerHTML = svgStr;
        // 交给 CSS 原生缩放(与 mermaid 同策略),避免固定像素宽度压破容器
        const svg = host.querySelector('svg');
        if (svg) {
          svg.removeAttribute('width');
          svg.removeAttribute('height');
          svg.setAttribute('preserveAspectRatio', 'xMidYMid meet');
        }
        setDone(true);
      } catch (e: unknown) {
        if (cancelled) return;
        const msg = e instanceof Error ? e.message : JSON.stringify(e);
        setErr(`ECharts 渲染失败: ${msg}`);
      }
    })();

    return () => {
      cancelled = true;
    };
  }, [code]);

  return (
    <div className="echarts-block">
      <div ref={hostRef} className="echarts-svg" />
      {!done && !err && <div className="echarts-loading">正在渲染图表…</div>}
      {err && (
        <div className="echarts-error">
          <div>{err}</div>
          <pre className="echarts-raw">{code}</pre>
        </div>
      )}
    </div>
  );
}
