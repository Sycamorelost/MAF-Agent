//! C5 交付清单 —— 按「源码 / 说明 / 运行方式 / 截图」核对产物是否齐全。
//!
//! 只根据产物表的真实字段(path/name/kind/note)判断,不读文件内容:
//! 缺失就是缺失,不用"大概齐"的推断掩盖。

import type { DeliverableDto } from '../ipc/deliverable';

export type DeliveryCategory =
  'source' | 'readme' | 'run' | 'screenshot' | 'report' | 'data' | 'reproducible';

export interface DeliveryRequirement {
  key: DeliveryCategory;
  label: string;
  hint: string;
}

export const DELIVERY_REQUIREMENTS: DeliveryRequirement[] = [
  { key: 'source', label: '源码', hint: '至少一个代码文件或源码压缩包' },
  { key: 'readme', label: '说明', hint: 'README 或说明文档' },
  { key: 'run', label: '运行方式', hint: '名称/备注里写清启动命令' },
  { key: 'screenshot', label: '截图', hint: '运行效果截图(图片产物)' },
  { key: 'report', label: '报告', hint: '报告类文档(md/docx/pdf/幻灯片)' },
  { key: 'data', label: '数据', hint: 'csv/xlsx/json 等数据附件' },
  {
    key: 'reproducible',
    label: '可复现',
    hint: '产物名/备注含 model_manifest.json 或写明「可复现」',
  },
];

/** 默认必备四项:源码、说明、运行方式、截图。 */
export const DEFAULT_REQUIRED: DeliveryCategory[] = ['source', 'readme', 'run', 'screenshot'];

export interface ChecklistRow extends DeliveryRequirement {
  present: boolean;
  /** 命中的产物路径(最多 3 个) */
  evidence: string[];
}

export interface DeliveryChecklist {
  rows: ChecklistRow[];
  missing: DeliveryCategory[];
  /** 因工具不可用而降级的类别:仍展示,但不计入缺失(避免逼模型编造截图路径)。 */
  degraded: DeliveryCategory[];
}

/** 能力开关:某项工具不可用时,该类别从「必备」降为「建议」。 */
export interface DeliveryOptions {
  /** 截图工具是否可用(ui_screenshot 只读免审批,随内置工具下发;仅 Windows)。 */
  screenshotTool?: boolean;
}

const IMAGE_EXT = /\.(png|jpe?g|gif|webp|bmp|svg)$/i;
const CODE_EXT = /\.(tsx?|jsx?|mjs|cjs|rs|py|go|java|kt|vue|svelte|rb|php|c|cc|cpp|h|hpp)$/i;
const DOC_EXT = /\.(md|docx?|pdf|pptx?|html?)$/i;
const DATA_EXT = /\.(csv|xlsx?|json|tsv|sql)$/i;

function matches(category: DeliveryCategory, d: DeliverableDto): boolean {
  const name = d.name || d.path;
  const note = d.note ?? '';
  switch (category) {
    case 'source':
      return d.kind === 'archive' || CODE_EXT.test(d.path) || CODE_EXT.test(name);
    case 'readme':
      return /(^|[/\\])(readme|说明)(\.|$)/i.test(name) || /(^|[/\\])(readme|说明)(\.|$)/i.test(d.path);
    case 'run':
      return /运行|启动|how\s*to\s*run/i.test(note) || /运行|启动|^run\b|^start\b/i.test(name);
    case 'screenshot':
      return d.kind === 'image' || IMAGE_EXT.test(d.path) || IMAGE_EXT.test(name);
    case 'report':
      return (
        ((d.kind === 'doc' || d.kind === 'slides') && DOC_EXT.test(d.path)) ||
        /报告|report/i.test(name) ||
        d.kind === 'slides'
      );
    case 'data':
      return DATA_EXT.test(d.path) || d.kind === 'sheet';
    case 'reproducible':
      return (
        /model_manifest\.json|可复现|reproducible/i.test(name) ||
        /model_manifest\.json|可复现|reproducible/i.test(note)
      );
    default:
      return false;
  }
}

/** 核对产物清单:required 决定必备项,其余项仍展示但不计入缺失。
 *  `options` 里显式关掉的能力对应类别降级为建议,不再判缺失。 */
export function checkDelivery(
  list: DeliverableDto[],
  required: DeliveryCategory[] = DEFAULT_REQUIRED,
  options: DeliveryOptions = {},
): DeliveryChecklist {
  const requiredSet = new Set(required);
  const rows = DELIVERY_REQUIREMENTS.map((r) => {
    const evidence = list
      .filter((d) => matches(r.key, d))
      .slice(0, 3)
      .map((d) => d.path);
    return { ...r, present: evidence.length > 0, evidence };
  });
  const degraded: DeliveryCategory[] = [];
  if (options.screenshotTool === false && requiredSet.has('screenshot')) degraded.push('screenshot');
  const degradedSet = new Set(degraded);
  const missing = rows
    .filter((r) => requiredSet.has(r.key) && !degradedSet.has(r.key) && !r.present)
    .map((r) => r.key);
  return { rows, missing, degraded };
}
