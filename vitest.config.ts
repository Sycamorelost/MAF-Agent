import { defineConfig } from 'vitest/config';

// 前端单元测试:纯逻辑模块(stores / lib)为主,node 环境即可;
// 涉及 @tauri-apps/api 的模块在测试内用 vi.mock 拦截 invoke。
export default defineConfig({
  test: {
    environment: 'node',
    include: ['src/**/*.test.ts', 'src/**/*.test.tsx'],
    coverage: {
      provider: 'v8',
      reporter: ['text-summary', 'lcov'],
      include: ['src/**/*.{ts,tsx}'],
      exclude: [
        'src/**/*.test.{ts,tsx}',
        'src/**/*.d.ts',
        'src/main.tsx',
        'src/**/__mocks__/**',
      ],
      // 阈值取实测基线向下取整(2026-11-30:lines 16.19% / statements 16.19% /
      // functions 37.95% / branches 73.23%),只升不降。
      // 口径含全部 UI 组件,因此数值偏低属预期:它的作用不是评优,而是防止下跌。
      thresholds: {
        lines: 16,
        functions: 37,
        branches: 72,
        statements: 16,
      },
    },
  },
});
