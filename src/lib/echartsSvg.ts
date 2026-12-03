/** 聊天与 PDF 共用的 ECharts SSR SVG 渲染。按需加载,不进入首屏常驻路径。 */

type EchartsMod = {
  init: typeof import('echarts/core')['init'];
  dispose: typeof import('echarts/core')['dispose'];
};

let echartsPromise: Promise<EchartsMod> | null = null;

function getEcharts(): Promise<EchartsMod> {
  if (!echartsPromise) {
    echartsPromise = Promise.all([
      import('echarts/core'),
      import('echarts/charts'),
      import('echarts/components'),
      import('echarts/renderers'),
    ]).then(([core, charts, comps, renderers]) => {
      core.use([
        charts.BarChart,
        charts.LineChart,
        charts.PieChart,
        charts.ScatterChart,
        charts.HeatmapChart,
        comps.GridComponent,
        comps.TitleComponent,
        comps.TooltipComponent,
        comps.LegendComponent,
        comps.DatasetComponent,
        comps.TransformComponent,
        comps.VisualMapComponent,
        renderers.SVGRenderer,
      ]);
      return { init: core.init, dispose: core.dispose };
    });
  }
  return echartsPromise;
}

/** 直接 JSON 失败后,兼容注释、尾逗号与 option= 前缀。 */
export function parseEchartsOption(raw: string): Record<string, unknown> | null {
  const tryParse = (s: string): Record<string, unknown> | null => {
    try {
      const value = JSON.parse(s);
      return value && typeof value === 'object' && !Array.isArray(value)
        ? (value as Record<string, unknown>)
        : null;
    } catch {
      return null;
    }
  };
  const text = raw.trim();
  const direct = tryParse(text);
  if (direct) return direct;
  let cleaned = text.replace(/\/\/[^\n]*/g, '').replace(/\/\*[\s\S]*?\*\//g, '');
  cleaned = cleaned.replace(/,\s*([}\]])/g, '$1');
  const brace = cleaned.indexOf('{');
  if (brace > 0) cleaned = cleaned.slice(brace);
  return tryParse(cleaned);
}

function numericValues(series: Record<string, unknown>, key: 'values' | 'data'): number[] {
  const values = series[key];
  if (!Array.isArray(values)) throw new Error('图表系列缺少数值数组');
  return values.map((value) => {
    const number = Number(value);
    if (!Number.isFinite(number)) throw new Error('图表系列含非数值项');
    return number;
  });
}

/** 与后端 ChartSpec 对齐的数据契约 → ECharts option。 */
export function chartSpecToOption(spec: Record<string, unknown>): Record<string, unknown> {
  const categories = Array.isArray(spec.categories) ? spec.categories.map(String) : [];
  const rawSeries = Array.isArray(spec.series) ? spec.series : [];
  if (!categories.length || !rawSeries.length) {
    throw new Error('chart 需要非空 categories 与 series');
  }
  const series = rawSeries.map((value, index) => {
    if (!value || typeof value !== 'object') throw new Error('图表系列必须是对象');
    const item = value as Record<string, unknown>;
    return {
      name: typeof item.name === 'string' && item.name ? item.name : `系列${index + 1}`,
      values: numericValues(item, 'values'),
    };
  });
  const kind = typeof spec.type === 'string' ? spec.type.toLowerCase() : 'bar';
  const title = typeof spec.title === 'string' ? spec.title : '';
  const unit = typeof spec.unit === 'string' ? spec.unit : '';
  const source = typeof spec.source === 'string' ? spec.source : '';
  const base: Record<string, unknown> = {
    animation: false,
    title: { text: title, subtext: source },
    legend: series.length > 1 ? { show: true } : { show: false },
  };
  if (kind === 'pie' || kind === 'doughnut' || kind === 'ring') {
    return {
      ...base,
      series: [{
        name: series[0].name,
        type: 'pie',
        radius: kind === 'pie' ? '65%' : ['42%', '68%'],
        data: categories.map((name, index) => ({ name, value: series[0].values[index] })),
      }],
    };
  }
  if (kind === 'scatter' || kind === 'bubble') {
    return {
      ...base,
      xAxis: { type: 'value' },
      yAxis: { type: 'value', name: unit },
      series: series.map((item) => ({
        name: item.name,
        type: 'scatter',
        data: item.values.map((value, index) => [Number(categories[index]) || index, value]),
      })),
    };
  }
  if (kind === 'heatmap' || kind === 'heat') {
    const data = series.flatMap((item, y) => item.values.map((value, x) => [x, y, value]));
    const values = series.flatMap((item) => item.values);
    return {
      ...base,
      xAxis: { type: 'category', data: categories },
      yAxis: { type: 'category', data: series.map((item) => item.name) },
      visualMap: { min: Math.min(...values), max: Math.max(...values), calculable: false },
      series: [{ type: 'heatmap', data }],
    };
  }
  return {
    ...base,
    xAxis: { type: 'category', data: categories },
    yAxis: { type: 'value', name: unit },
    series: series.map((item) => ({
      name: item.name,
      type: kind === 'line' || kind === 'area' ? 'line' : 'bar',
      ...(kind === 'area' ? { areaStyle: {} } : {}),
      data: item.values,
    })),
  };
}

export async function renderChartSvg(
  code: string,
  language: 'chart' | 'echarts',
  width = 960,
  height = 540,
): Promise<string> {
  const parsed = parseEchartsOption(code);
  if (!parsed) throw new Error('图表选项不是合法 JSON 对象');
  const option = language === 'chart' ? chartSpecToOption(parsed) : parsed;
  const mod = await getEcharts();
  const instance = (mod.init as any)(null, null, {
    renderer: 'svg', ssr: true, width: Math.round(width), height: Math.round(height),
  });
  try {
    instance.setOption({ ...option, animation: false });
    const svg = instance.renderToSVGString();
    if (!svg) throw new Error('ECharts 未生成 SVG');
    return svg;
  } finally {
    mod.dispose(instance);
  }
}
