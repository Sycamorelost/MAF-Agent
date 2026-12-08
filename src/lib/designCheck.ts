//! 解析 `design_check` 工具结果文本,供对话内检查卡与检查器共用。
//!
//! 工具结果是稳定文本协议(见 src-tauri/src/mcp/builtin/design.rs):
//! `[design_check]` 头 → `[violations]` 列表 → `[states]` → 可选渲染采集 → `[summary]` JSON。
//! 解析失败时保留原文,卡片降级为「原始输出」,不伪造结论。

import type { DesignAuditReport, DesignViolation, ProbeReport } from './ipc/design';

export interface DesignProbeViewport {
  width: number;
  overflow: string[];
  counts: Record<string, string>;
  states: Record<string, string>;
}

export interface DesignProbeView {
  url: string;
  title: string;
  viewports: DesignProbeViewport[];
  consoleErrors: number;
  consoleSamples: string[];
  a11y: string | null;
  screenshot: string | null;
  notes: string[];
}

export interface DesignCheckView {
  /** 工具是否执行成功(失败时 raw 里是错误原因) */
  ok: boolean;
  root: string;
  cssFiles: number;
  total: number;
  shown: number;
  truncated: boolean;
  byKind: Record<string, number>;
  violations: DesignViolation[];
  missingStates: string[];
  probe: DesignProbeView | null;
  probeError: string | null;
  raw: string;
}

const VIOLATION_RE = /^-\s+(.+?):(\d+)\s+([\w-]+)=(.+?)\s+→\s+(.+?)\s+\|\s+`(.*)`$/;
const VIEWPORT_RE = /^-\s+(\d+)px:\s+overflow=(.*?)\s+counts\((.*?)\)\s+states\((.*?)\)$/;

function emptyView(raw = ''): DesignCheckView {
  return {
    ok: true,
    root: '',
    cssFiles: 0,
    total: 0,
    shown: 0,
    truncated: false,
    byKind: {},
    violations: [],
    missingStates: [],
    probe: null,
    probeError: null,
    raw,
  };
}

function numText(value: unknown): string {
  return typeof value === 'number' || typeof value === 'string' || typeof value === 'boolean'
    ? String(value)
    : '';
}

/** `buttons=3, inputs=1` → { buttons: '3', inputs: '1' }。 */
function kvText(raw: string): Record<string, string> {
  const out: Record<string, string> = {};
  for (const part of raw.split(',')) {
    const at = part.indexOf('=');
    if (at <= 0) continue;
    const key = part.slice(0, at).trim();
    const value = part.slice(at + 1).trim();
    if (key) out[key] = value;
  }
  return out;
}

function emptyProbe(url = '', title = ''): DesignProbeView {
  return {
    url,
    title,
    viewports: [],
    consoleErrors: 0,
    consoleSamples: [],
    a11y: null,
    screenshot: null,
    notes: [],
  };
}

/** 解析工具结果文本;未知行忽略,不抛错。 */
export function parseDesignCheck(text: string): DesignCheckView {
  const view = emptyView(text);
  let section: 'none' | 'violations' | 'states' | 'probe' = 'none';
  let summarySeen = false;

  for (const rawLine of text.split('\n')) {
    const line = rawLine.trim();
    if (!line) continue;

    if (line.startsWith('[design_check]')) {
      const m = /^\[design_check\]\s+root=(.*?)\s+css_files=(\d+)\s+violations=(\d+)\s+shown=(\d+)\s+truncated=(true|false)$/.exec(line);
      if (m) {
        view.root = m[1];
        view.cssFiles = Number(m[2]);
        view.total = Number(m[3]);
        view.shown = Number(m[4]);
        view.truncated = m[5] === 'true';
      }
      section = 'none';
      continue;
    }
    if (line.startsWith('[violations]')) {
      section = 'violations';
      continue;
    }
    if (line.startsWith('[states]')) {
      section = 'states';
      continue;
    }
    if (line.startsWith('--- 渲染采集 ---')) {
      section = 'probe';
      continue;
    }
    if (line.startsWith('[summary]')) {
      const json = line.slice('[summary]'.length).trim();
      try {
        const s = JSON.parse(json) as {
          total?: unknown;
          shown?: unknown;
          truncated?: unknown;
          by_kind?: Record<string, unknown>;
        };
        summarySeen = true;
        if (typeof s.total === 'number') view.total = s.total;
        if (typeof s.shown === 'number') view.shown = s.shown;
        if (typeof s.truncated === 'boolean') view.truncated = s.truncated;
        if (s.by_kind && typeof s.by_kind === 'object') {
          for (const [k, v] of Object.entries(s.by_kind)) {
            const n = typeof v === 'number' ? v : Number(v);
            if (Number.isFinite(n)) view.byKind[k] = n;
          }
        }
      } catch {
        // 摘要 JSON 损坏时保留头部计数
      }
      continue;
    }
    if (line.startsWith('[probe-error]')) {
      view.probeError = line.slice('[probe-error]'.length).trim();
      continue;
    }
    if (line.startsWith('[probe]')) {
      const m = /^\[probe\]\s+url=(\S*)\s+title=(.*)$/.exec(line);
      if (m) {
        view.probe ??= emptyProbe();
        view.probe.url = m[1];
        view.probe.title = m[2];
      }
      continue;
    }
    if (line.startsWith('[console-errors]')) {
      view.probe ??= emptyProbe();
      const m = /^\[console-errors\]\s+(\d+)\s+条(?::(.*))?$/.exec(line);
      if (m) {
        view.probe.consoleErrors = Number(m[1]);
        const samples = (m[2] ?? '')
          .split('||')
          .map((s) => s.trim())
          .filter(Boolean)
          .map((s) => (s.length > 220 ? `${s.slice(0, 220)}…` : s));
        view.probe.consoleSamples = samples;
      }
      continue;
    }
    if (line.startsWith('[a11y]')) {
      view.probe ??= emptyProbe();
      view.probe.a11y = line.slice('[a11y]'.length).trim();
      continue;
    }
    if (line.startsWith('[screenshot]')) {
      view.probe ??= emptyProbe();
      view.probe.screenshot = line.slice('[screenshot]'.length).trim();
      continue;
    }
    if (line.startsWith('[note]')) {
      view.probe ??= emptyProbe();
      view.probe.notes.push(line.slice('[note]'.length).trim());
      continue;
    }

    if (!line.startsWith('- ')) continue;
    if (section === 'violations') {
      const m = VIOLATION_RE.exec(line);
      if (m) {
        view.violations.push({
          file: m[1],
          line: Number(m[2]),
          kind: m[3],
          value: m[4],
          hint: m[5],
          snippet: m[6],
        });
      }
      continue;
    }
    if (section === 'states') {
      view.missingStates.push(line.slice(2).trim());
      continue;
    }
    if (section === 'probe') {
      const m = VIEWPORT_RE.exec(line);
      if (m) {
        view.probe ??= emptyProbe();
        view.probe.viewports.push({
          width: Number(m[1]),
          overflow: m[2].includes('无') ? [] : m[2].split('|').map((s) => s.trim()).filter(Boolean),
          counts: kvText(m[3]),
          states: kvText(m[4]),
        });
      }
    }
  }

  if (!summarySeen && view.violations.length > 0) {
    view.byKind = view.violations.reduce<Record<string, number>>((acc, v) => {
      acc[v.kind] = (acc[v.kind] ?? 0) + 1;
      return acc;
    }, {});
    view.total = view.violations.length;
    view.shown = view.violations.length;
  }
  view.ok = !/^design_check 失败/.test(text.trim());
  return view;
}

/** 静态审计 IPC 结果 → 卡片视图(保留已有渲染采集)。 */
export function viewFromAudit(report: DesignAuditReport, base?: DesignCheckView): DesignCheckView {
  const prev = base ?? emptyView();
  return {
    ...prev,
    ok: true,
    root: report.root,
    cssFiles: report.files_scanned,
    total: report.summary?.total ?? report.violations.length,
    shown: report.violations.length,
    truncated: report.truncated,
    byKind: report.summary ?? {},
    violations: report.violations,
    missingStates: report.missing_states,
  };
}

function a11yText(report: ProbeReport): string | null {
  if (!report.a11y || report.a11y.available !== true) {
    return '未执行(axe-core 未注入或运行失败)';
  }
  const list = report.a11y.violations ?? [];
  const ids = list.map((v) => `${v.id ?? '?'}×${v.nodes ?? 0}`).join(', ');
  return `critical/serious ${list.length} 项:${ids || '无'}`;
}

/** 渲染采集 IPC 结果 → 卡片视图(保留静态审计结果)。 */
export function viewWithProbe(report: ProbeReport, base?: DesignCheckView): DesignCheckView {
  const prev = base ?? emptyView();
  return {
    ...prev,
    probe: {
      url: report.url,
      title: report.title,
      viewports: report.viewports.map((v) => ({
        width: v.width,
        overflow: v.overflow,
        counts: Object.fromEntries(
          Object.entries(v.counts ?? {}).map(([k, val]) => [k, numText(val)]),
        ),
        states: Object.fromEntries(
          Object.entries(v.states ?? {}).map(([k, val]) => [k, numText(val)]),
        ),
      })),
      consoleErrors: report.console_errors.length,
      consoleSamples: report.console_errors.slice(0, 6).map((e) =>
        e.length > 220 ? `${e.slice(0, 220)}…` : e,
      ),
      a11y: a11yText(report),
      screenshot: report.screenshot,
      notes: report.notes,
    },
    probeError: null,
  };
}

/** 从工具参数 JSON 里取 `url`(用于「重新采集」)。 */
export function designCheckUrl(args: string | null): string | null {
  if (!args) return null;
  try {
    const v = JSON.parse(args) as { url?: unknown };
    return typeof v.url === 'string' && v.url.trim() ? v.url.trim() : null;
  } catch {
    return null;
  }
}
