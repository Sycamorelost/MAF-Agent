//! C2 设计一致性静态校验 —— 找出 CSS 里绕过设计令牌的硬编码值。
//!
//! 只做规则明确的检查:颜色字面量、非 token 字号、较大间距、非 token 圆角。
//! 1px/2px 的描边与微调不报,否则会把所有边框都算成违规。

export type TokenViolationKind = 'color' | 'font-size' | 'spacing' | 'radius';

export interface TokenViolation {
  file: string;
  line: number;
  kind: TokenViolationKind;
  /** 命中的原始值 */
  value: string;
  snippet: string;
}

export interface TokenSummary {
  color: number;
  'font-size': number;
  spacing: number;
  radius: number;
  total: number;
}

const HEX = /#[0-9a-fA-F]{3,8}\b/;
const FUNC_COLOR = /\b(?:rgba?|hsla?)\s*\(/i;
const SPACING_PROP = /(?:^|[;\s])(margin|padding|gap|row-gap|column-gap)(?:-[a-z]+)?\s*:\s*([^;]+)/gi;

function stripComment(line: string, inComment: boolean): { text: string; inComment: boolean } {
  let text = line;
  if (inComment) {
    const end = text.indexOf('*/');
    if (end < 0) return { text: '', inComment: true };
    text = text.slice(end + 2);
  }
  const start = text.indexOf('/*');
  if (start >= 0) {
    const end = text.indexOf('*/', start + 2);
    if (end < 0) return { text: text.slice(0, start), inComment: true };
    return { text: text.slice(0, start) + text.slice(end + 2), inComment: false };
  }
  return { text, inComment: false };
}

/** 是否有超过阈值的字面尺寸(px/rem);var() 与 em/% 不报。 */
function literalSize(value: string, minPx: number): string | null {
  if (/var\(--/.test(value)) return null;
  for (const m of value.matchAll(/(\d+(?:\.\d+)?)(px|rem)/gi)) {
    const n = Number(m[1]) * (m[2].toLowerCase() === 'rem' ? 16 : 1);
    if (n >= minPx) return m[0];
  }
  return null;
}

/** 扫描一份 CSS 文本。 */
export function scanCssTokens(file: string, css: string): TokenViolation[] {
  const out: TokenViolation[] = [];
  let inComment = false;
  css.split(/\r?\n/).forEach((raw, i) => {
    const stripped = stripComment(raw, inComment);
    inComment = stripped.inComment;
    const line = stripped.text;
    if (!line.trim()) return;
    const snippet = line.trim().slice(0, 80);

    // 令牌定义行(--brand: #123456)就是唯一允许写颜色字面量的地方
    const isTokenDef = /--[\w-]+\s*:/.test(line);
    if (!isTokenDef && !/var\(--/.test(line)) {
      const hex = line.match(HEX);
      const fn = line.match(FUNC_COLOR);
      if (hex || fn) {
        out.push({ file, line: i + 1, kind: 'color', value: (hex ?? fn)![0], snippet });
      }
    }

    const fontSize = line.match(/font-size\s*:\s*([^;]+)/i);
    if (fontSize) {
      const hit = literalSize(fontSize[1], 4);
      if (hit) out.push({ file, line: i + 1, kind: 'font-size', value: hit, snippet });
    }

    for (const m of line.matchAll(SPACING_PROP)) {
      const hit = literalSize(m[2], 4);
      if (hit) out.push({ file, line: i + 1, kind: 'spacing', value: hit, snippet });
    }

    const radius = line.match(/border-radius\s*:\s*([^;]+)/i);
    if (radius && !/var\(--/.test(radius[1])) {
      const v = radius[1].trim();
      if (!/^0(px|rem|%)?$/.test(v) && !/^50%$/.test(v)) {
        out.push({ file, line: i + 1, kind: 'radius', value: v.slice(0, 24), snippet });
      }
    }
  });
  return out;
}

export function summarizeTokens(list: TokenViolation[]): TokenSummary {
  const s: TokenSummary = { color: 0, 'font-size': 0, spacing: 0, radius: 0, total: list.length };
  for (const v of list) s[v.kind] += 1;
  return s;
}

/** 递归目录时要跳过的重型目录。 */
export const SKIP_DIRS = new Set([
  'node_modules',
  'dist',
  'build',
  'target',
  '.git',
  '.next',
  'coverage',
  'vendor',
]);
