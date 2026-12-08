//! C3 接口契约 diff 的冻结测试:字段缺失、类型、可选性都要报出来。

import { describe, expect, it } from 'vitest';
import { diffContracts, parseRustStructs, parseTsStructs } from './apiContract';

const TS = `
export interface Task {
  id: string;
  session_id: string;
  title: string;
  status: string;
  priority: string;
  plan: string | null;
  extra?: number;
}
export interface Other { a: string }
`;

const RS = `
pub struct Task {
    pub id: String,
    pub session_id: String,
    pub title: String,
    pub status: String,
    pub priority: String,
    pub plan: Option<String>,
    pub created: String,
}
struct Other { a: String }
`;

describe('parseTsStructs', () => {
  it('解析必填/可选与 null 联合类型', () => {
    const [t] = parseTsStructs(TS, 'task.ts');
    expect(t.name).toBe('Task');
    expect(t.fields.find((f) => f.raw === 'plan')?.optional).toBe(true);
    expect(t.fields.find((f) => f.raw === 'plan')?.type).toBe('string');
    expect(t.fields.find((f) => f.raw === 'extra')?.optional).toBe(true);
  });
});

describe('parseRustStructs', () => {
  it('把 Option<T> 视为可选并保留字段名', () => {
    const [t] = parseRustStructs(RS, 'task.rs');
    expect(t.fields.find((f) => f.raw === 'plan')?.optional).toBe(true);
    expect(t.fields.find((f) => f.raw === 'plan')?.type).toBe('String');
  });
});

describe('diffContracts', () => {
  it('双向报告缺失字段与类型差异', () => {
    const diffs = diffContracts(
      parseTsStructs(TS, 'task.ts'),
      parseRustStructs(RS, 'task.rs'),
    );
    const task = diffs.filter((d) => d.struct === 'Task');
    expect(task.some((d) => d.kind === 'missing-in-backend' && d.field === 'extra')).toBe(true);
    expect(task.some((d) => d.kind === 'missing-in-frontend' && d.field === 'created')).toBe(true);
    expect(task.some((d) => d.kind === 'type-mismatch')).toBe(false);
    // snake_case ↔ camelCase 归一后不应误报
    expect(task.some((d) => d.kind === 'missing-in-backend' && d.field === 'session_id')).toBe(false);
  });

  it('类型映射正确时不报错', () => {
    const diffs = diffContracts(
      parseTsStructs('export interface A { count: number; ok: boolean }', 'a.ts'),
      parseRustStructs('struct A { pub count: i64, pub ok: bool }', 'a.rs'),
    );
    expect(diffs).toEqual([]);
  });
});
