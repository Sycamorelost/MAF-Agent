import { describe, expect, it } from 'vitest';
import { readdirSync, readFileSync, statSync } from 'node:fs';
import { join, relative, resolve } from 'node:path';

/**
 * 源文件体积守卫:拒绝超大文件回潮。
 *
 * 规则:
 * - 新文件(不在基线表)单文件不超过 400 行 / 24KB;
 * - 存量文件登记在 LEGACY 基线中,只允许缩行,不允许上调;降到 400 行以内后
 *   必须从基线表删除(测试会校验基线值必须 >400,防止“基线永久豁免”);
 * - 生成物(src-tauri/gen)与构建产物不参与检查。
 */
const ROOT = resolve(process.cwd());
const MAX_LINES = 400;
const MAX_BYTES = 24 * 1024;
const LEGACY_MAX_BYTES = 40 * 1024;

/** 存量基线:路径 → 当前行数(只降不升)。路径统一用 `/`。 */
const LEGACY: Record<string, number> = {
  // P1-3 重复任务与依赖:tasks/mod.rs 从 ~384 行增至 656 行(recurrence 生成器 + blocked_by 校验 + V65 subagent_id)。
  // 后续拆分时再降基线;降到 400 以内必须删除条目。
  'src-tauri/src/tasks/mod.rs': 656,
  // failover/mod.rs 426 行(重试策略 + 错误分类 + 回退链),后续拆分时再降基线。
  'src-tauri/src/commands/provider/chat/failover/mod.rs': 426,
  // skills.rs 536 行(SKILL.md 解析 + 索引 + 冲突检测),后续拆分时再降基线。
  'src-tauri/src/skills.rs': 536,
  // ChatPage.tsx 424 行(会话页主组件,含模式切换/纲要/输入区),后续拆分时再降基线。
  'src/pages/chat/ChatPage.tsx': 424,
  // messages.ts 413 行(消息 store,含流式/附件/引用),后续拆分时再降基线。
  'src/stores/messages.ts': 413,
};

const SCAN: { dir: string; exts: string[] }[] = [
  { dir: join(ROOT, 'src'), exts: ['.ts', '.tsx', '.css'] },
  { dir: join(ROOT, 'src-tauri', 'src'), exts: ['.rs'] },
  { dir: join(ROOT, 'evals'), exts: ['.mjs'] },
];

function walk(dir: string, exts: string[], out: string[] = []): string[] {
  for (const name of readdirSync(dir)) {
    const full = join(dir, name);
    if (statSync(full).isDirectory()) {
      walk(full, exts, out);
    } else if (exts.some((e) => name.endsWith(e))) {
      out.push(full);
    }
  }
  return out;
}

function countLines(text: string): number {
  const lines = text.split(/\r?\n/);
  if (lines[lines.length - 1] === '') lines.pop();
  return lines.length;
}

describe('源文件体积守卫', () => {
  it(`新文件不超过 ${MAX_LINES} 行 / ${MAX_BYTES / 1024}KB,存量只降不升`, () => {
    const offenders = SCAN.flatMap(({ dir, exts }) => walk(dir, exts)).flatMap((full) => {
      const text = readFileSync(full, 'utf8');
      const lines = countLines(text);
      const bytes = Buffer.byteLength(text, 'utf8');
      const rel = relative(ROOT, full).replace(/\\/g, '/');
      const limit = LEGACY[rel];
      const maxLines = limit ?? MAX_LINES;
      const maxBytes = limit ? LEGACY_MAX_BYTES : MAX_BYTES;
      const tooLong = lines > maxLines;
      const tooBig = bytes > maxBytes;
      if (!tooLong && !tooBig) return [];
      const where = `${rel} (${lines} 行 / ${(bytes / 1024).toFixed(1)}KB)`;
      return [
        where +
          (tooLong ? ` 超出 ${lines - maxLines} 行,请拆分到 ≤${MAX_LINES} 行` : '') +
          (tooBig ? ` 超出 ${((bytes - maxBytes) / 1024).toFixed(1)}KB,请抽出子模块` : ''),
      ];
    });
    expect(offenders.sort()).toEqual([]);
  });

  it('基线条目必须仍然超过 400 行(缩到 400 以内请删除条目)', () => {
    const stale = Object.entries(LEGACY)
      .filter(([, lines]) => lines <= MAX_LINES)
      .map(([path, lines]) => `${path} 已降到 ${lines} 行,请从 LEGACY 删除`);
    expect(stale.sort()).toEqual([]);
  });
});
