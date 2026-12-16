//! 共享原语守卫：`components/ui/**` 必须纯展示。
//!
//! 规则（开发书 §6.8）：不调 ipc、不读 store、不 import 页面；数据由调用方传入。

import { describe, expect, it } from 'vitest';
import fs from 'node:fs';
import path from 'node:path';

const ROOT = path.resolve(process.cwd(), 'src/components/ui');

function sources(): string[] {
  if (!fs.existsSync(ROOT)) return [];
  return fs
    .readdirSync(ROOT)
    .filter((n) => /\.(tsx?|ts)$/.test(n) && !n.endsWith('.test.ts') && !n.endsWith('.test.tsx'))
    .map((n) => path.join(ROOT, n));
}

describe('components/ui 守卫', () => {
  it('不 import 页面 / store / ipc', () => {
    const bad: string[] = [];
    for (const file of sources()) {
      const text = fs.readFileSync(file, 'utf8');
      if (/from\s+['"][^'"]*(pages\/|stores\/|lib\/ipc)/.test(text)) {
        bad.push(path.basename(file));
      }
    }
    expect(bad).toEqual([]);
  });

  it('不直接调用 invoke / listen', () => {
    const bad: string[] = [];
    for (const file of sources()) {
      const text = fs.readFileSync(file, 'utf8');
      if (/\binvoke\s*\(|\blisten\s*\(/.test(text)) bad.push(path.basename(file));
    }
    expect(bad).toEqual([]);
  });

  it('至少存在首版三个原语', () => {
    const names = sources().map((f) => path.basename(f));
    for (const need of ['EmptyState.tsx', 'ScopePicker.tsx', 'Chip.tsx']) {
      expect(names).toContain(need);
    }
  });
});
