import js from '@eslint/js';
import tseslint from 'typescript-eslint';
import reactHooks from 'eslint-plugin-react-hooks';
import jsxA11y from 'eslint-plugin-jsx-a11y';

/**
 * 前端静态检查：类型感知的 bug 规则 + hooks 规则 + JSX 可访问性规则。
 *
 * 分级原则：能证明是缺陷的规则设为 error（阻断）；风格类与迁移期噪声大的规则不开或降为 warn。
 * 首次接入期若某条规则在存量代码上大量命中，先按文件忽略并登记待清理，而不是直接关闭规则。
 */
export default tseslint.config(
  {
    ignores: [
      'dist/**',
      'coverage/**',
      'node_modules/**',
      'src-tauri/**',
      'outputs/**',
      'evals/**',
      'test-results/**',
      'playwright-report/**',
    ],
  },
  js.configs.recommended,
  ...tseslint.configs.recommendedTypeChecked,
  {
    files: ['src/**/*.{ts,tsx}'],
    languageOptions: {
      parserOptions: {
        projectService: true,
        tsconfigRootDir: import.meta.dirname,
      },
    },
    plugins: {
      'react-hooks': reactHooks,
      'jsx-a11y': jsxA11y,
    },
    rules: {
      // hooks 只启用经典两条；v7 的 React Compiler 规则要求改写组件，暂不启用
      'react-hooks/rules-of-hooks': 'error',
      'react-hooks/exhaustive-deps': 'warn',
      ...jsxA11y.flatConfigs.recommended.rules,
      // 异步遗漏：事件处理器里调用 async 函数却不处理返回的 Promise
      '@typescript-eslint/no-floating-promises': 'error',
      '@typescript-eslint/restrict-template-expressions': ['error', { allowNumber: true }],
      // 迁移期降级为告警：存量代码问题量大且改动面广，按文件逐步清理（见 ADR 0001 后果）
      '@typescript-eslint/no-misused-promises': 'warn',
      '@typescript-eslint/no-explicit-any': 'warn',
      '@typescript-eslint/no-unsafe-assignment': 'warn',
      '@typescript-eslint/no-unsafe-member-access': 'warn',
      '@typescript-eslint/no-unsafe-call': 'warn',
      '@typescript-eslint/no-unsafe-return': 'warn',
      '@typescript-eslint/no-unsafe-argument': 'warn',
      'jsx-a11y/label-has-associated-control': 'warn',
      // 可访问性：图标按钮容易漏 aria-label，作为告警提示人工补
      'jsx-a11y/no-autofocus': 'warn',
      'jsx-a11y/click-events-have-key-events': 'warn',
      'jsx-a11y/no-static-element-interactions': 'warn',
      // 未使用变量交给 tsc 的 noUnusedLocals 处理，避免与类型检查重复报错
      '@typescript-eslint/no-unused-vars': 'off',
      // 存量代码里偶有非空断言，迁移期不阻断
      '@typescript-eslint/no-non-null-assertion': 'warn',
    },
  },
  {
    // 测试文件放宽：允许非空断言与明确的 mock 类型断言
    files: ['src/**/*.test.{ts,tsx}'],
    rules: {
      '@typescript-eslint/no-non-null-assertion': 'off',
      '@typescript-eslint/unbound-method': 'off',
      '@typescript-eslint/no-unsafe-assignment': 'off',
    },
  },
);
