//! 路由连通性守卫:路由清单是产品可达面的唯一真源,
//! 直接解析 App.tsx 断言「清单 ↔ 实际注册」一致,防止新增页面漏注册或旧路由被误删。

import { describe, it, expect } from 'vitest';
import fs from 'node:fs';
import path from 'node:path';

/** 允许从界面到达的路由(顺序即侧栏/深链的使用顺序)。 */
export const APP_ROUTE_PATHS = [
  '/',
  '/chat/:id',
  '/workspace',
  '/memory',
  '/knowledge',
  '/notes',
  '/attachments',
  '/tasks',
  '/archive',
  '/settings',
] as const;

const appSource = fs.readFileSync(path.resolve(process.cwd(), 'src/App.tsx'), 'utf8');

function registeredPaths(): string[] {
  return [...appSource.matchAll(/<Route\s+path="([^"]+)"/g)].map((m) => m[1]);
}

describe('路由连通性', () => {
  it('清单内每条路由都已注册', () => {
    const registered = registeredPaths();
    for (const p of APP_ROUTE_PATHS) {
      expect(registered, `缺少路由 ${p}`).toContain(p);
    }
  });

  it('不存在清单外的业务路由(新增页面必须同步清单)', () => {
    const registered = registeredPaths().filter((p) => p !== '*');
    expect(registered.sort()).toEqual([...APP_ROUTE_PATHS].sort());
  });

  it('通配路由回首页,不落入空白页', () => {
    expect(appSource).toMatch(/<Route\s+path="\*"\s+element=\{<Navigate\s+to="\/"\s+replace\s*\/>\}\s*\/>/);
  });
});
