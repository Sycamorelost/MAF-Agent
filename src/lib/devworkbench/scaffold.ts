//! C6 项目脚手架 —— 前端 / 全栈 / 脚本三种最小可运行模板。
//!
//! 产物只依赖 Node 与 npm,不引入需要联网下载脚手架的 CLI:
//! 写入后先 `npm install`,再按 verify 里的命令做首次验证。
//! 设计模板(令牌与四态组件)拆在 `templates.ts`,守住单文件行数上限。

import { REACT_APP, STATE_VIEW, TOKENS_CSS } from './templates';

export type ScaffoldKind = 'frontend' | 'fullstack' | 'script';

export interface ScaffoldFile {
  path: string;
  content: string;
}

export interface ScaffoldPlan {
  kind: ScaffoldKind;
  title: string;
  files: ScaffoldFile[];
  agents_md: string;
  /** 首次验证命令(按顺序执行) */
  verify: string[];
  /** 安装/运行说明,写入 README 与界面提示 */
  notes: string[];
}

/** 目录名归一:只保留小写字母/数字/连字符,避免出现奇怪路径。 */
export function scaffoldName(raw: string): string {
  const name = raw
    .trim()
    .toLowerCase()
    .replace(/[^a-z0-9-]+/g, '-')
    .replace(/^-+|-+$/g, '');
  return name || 'my-app';
}

function agentsMd(name: string, kind: ScaffoldKind, commands: string[]): string {
  const label = kind === 'frontend' ? '前端应用' : kind === 'fullstack' ? '全栈应用' : '脚本项目';
  return `# AGENTS.md

## 项目
- 名称:${name}
- 类型:${label}

## 命令
${commands.map((c) => `- \`${c}\``).join('\n')}

## UI 约定(涉及界面时强制)
- 先输出 \`design-contract\` 围栏(目标 / 核心操作 / 四态 / 令牌 / 视口 / 验收),再写代码。
- 只用 \`src/styles/tokens.css\` 里的 \`var(--…)\` 令牌,不写硬编码颜色/字号/间距/圆角。
- 四态齐全(空 / 加载 / 错误 / 成功);错误态可重试,空态给出下一步操作。
- 1280 / 768 / 420 三档无横向溢出;键盘可达且焦点可见。
- 改完用 \`design_check\` + \`ui_screenshot\` 在真实渲染上核对,并汇报截图路径。

## 约定
- 相对路径按工作区解析;改动前先读文件。
- 每次改完必须跑类型检查;提交前跑构建。
- 不写入密钥、令牌或本机绝对路径。
`;
}

const README = (name: string, body: string) => `# ${name}

${body}

## 运行
\`\`\`bash
npm install
npm run dev
\`\`\`

## 验证
\`\`\`bash
npm run typecheck
\`\`\`
`;

function tsconfig(strict = true): string {
  return JSON.stringify(
    {
      compilerOptions: {
        target: 'ES2022',
        lib: ['ES2022', 'DOM', 'DOM.Iterable'],
        module: 'ESNext',
        moduleResolution: 'bundler',
        jsx: 'react-jsx',
        strict,
        skipLibCheck: true,
        noEmit: true,
        allowImportingTsExtensions: true,
      },
      include: ['src'],
    },
    null,
    2,
  );
}

const REACT_MAIN = `import { createRoot } from 'react-dom/client';
import App from './App';
import './styles/tokens.css';

createRoot(document.getElementById('root')!).render(<App />);
`;

function frontendFiles(name: string): ScaffoldFile[] {
  return [
    {
      path: 'package.json',
      content: JSON.stringify(
        {
          name,
          private: true,
          version: '0.1.0',
          type: 'module',
          scripts: {
            dev: 'vite',
            build: 'tsc --noEmit && vite build',
            typecheck: 'tsc --noEmit',
            preview: 'vite preview',
          },
          dependencies: { react: '^18.3.1', 'react-dom': '^18.3.1' },
          devDependencies: {
            '@types/react': '^18.3.12',
            '@types/react-dom': '^18.3.1',
            '@vitejs/plugin-react': '^4.3.4',
            typescript: '^5.6.3',
            vite: '^6.0.3',
          },
        },
        null,
        2,
      ),
    },
    {
      path: 'index.html',
      content: '<!doctype html>\n<html lang="zh-CN">\n  <head>\n    <meta charset="UTF-8" />\n    <meta name="viewport" content="width=device-width, initial-scale=1.0" />\n    <title>App</title>\n  </head>\n  <body>\n    <div id="root"></div>\n    <script type="module" src="/src/main.tsx"></script>\n  </body>\n</html>\n',
    },
    { path: 'tsconfig.json', content: tsconfig() },
    {
      path: 'vite.config.ts',
      content: "import { defineConfig } from 'vite';\nimport react from '@vitejs/plugin-react';\n\nexport default defineConfig({ plugins: [react()] });\n",
    },
    { path: 'src/main.tsx', content: REACT_MAIN },
    { path: 'src/App.tsx', content: REACT_APP },
    { path: 'src/components/StateView.tsx', content: STATE_VIEW },
    { path: 'src/styles/tokens.css', content: TOKENS_CSS },
  ];
}

function fullstackFiles(name: string): ScaffoldFile[] {
  return [
    ...frontendFiles(`${name}-web`).filter((f) => f.path !== 'package.json'),
    {
      path: 'package.json',
      content: JSON.stringify(
        {
          name,
          private: true,
          version: '0.1.0',
          type: 'module',
          scripts: {
            dev: 'vite',
            build: 'tsc --noEmit && vite build',
            typecheck: 'tsc --noEmit',
            'check:server': 'node --check server/index.mjs',
            check: 'npm run check:server && npm run typecheck',
          },
          dependencies: { react: '^18.3.1', 'react-dom': '^18.3.1' },
          devDependencies: {
            '@types/react': '^18.3.12',
            '@types/react-dom': '^18.3.1',
            '@vitejs/plugin-react': '^4.3.4',
            typescript: '^5.6.3',
            vite: '^6.0.3',
          },
        },
        null,
        2,
      ),
    },
    {
      path: 'server/index.mjs',
      content: `import { createServer } from 'node:http';

const port = Number(process.env.PORT ?? 8787);

const server = createServer((req, res) => {
  if (req.url === '/api/health') {
    res.writeHead(200, { 'content-type': 'application/json' });
    res.end(JSON.stringify({ ok: true }));
    return;
  }
  res.writeHead(404, { 'content-type': 'application/json' });
  res.end(JSON.stringify({ error: 'not_found' }));
});

server.listen(port, () => {
  console.log(\`api listening on http://127.0.0.1:\${port}\`);
});
`,
    },
    {
      path: 'src/api.ts',
      content: "export interface Health {\n  ok: boolean;\n}\n\nexport async function getHealth(): Promise<Health> {\n  const res = await fetch('/api/health');\n  return (await res.json()) as Health;\n}\n",
    },
  ];
}

function scriptFiles(name: string): ScaffoldFile[] {
  return [
    {
      path: 'package.json',
      content: JSON.stringify(
        {
          name,
          private: true,
          version: '0.1.0',
          type: 'module',
          scripts: {
            dev: 'node --watch --experimental-strip-types src/index.ts',
            start: 'node --experimental-strip-types src/index.ts',
            typecheck: 'tsc --noEmit',
          },
          devDependencies: { '@types/node': '^22.10.1', typescript: '^5.6.3' },
        },
        null,
        2,
      ),
    },
    { path: 'tsconfig.json', content: tsconfig() },
    {
      path: 'src/index.ts',
      content: "export function main(argv: string[]): number {\n  console.log('args:', argv.join(' '));\n  return 0;\n}\n\nprocess.exit(main(process.argv.slice(2)));\n",
    },
  ];
}

const VERIFY: Record<ScaffoldKind, string[]> = {
  frontend: ['npm install', 'npm run typecheck', 'npm run build'],
  fullstack: ['npm install', 'npm run check', 'npm run build'],
  script: ['npm install', 'npm run typecheck', 'npm start'],
};

const TITLE: Record<ScaffoldKind, string> = {
  frontend: '前端应用',
  fullstack: '全栈应用',
  script: '脚本项目',
};

const NOTES: Record<ScaffoldKind, string[]> = {
  frontend: ['先 npm install,再 npm run dev 打开 Vite 开发服务器。'],
  fullstack: ['前端走 Vite,API 用 node server/index.mjs 启动(默认 8787)。'],
  script: ['直接 npm start 运行入口脚本;Node 22+ 用 strip-types 执行 TS。'],
};

/** 生成脚手架文件集合;同名文件只保留一份。 */
export function scaffoldProject(kind: ScaffoldKind, rawName: string): ScaffoldPlan {
  const name = scaffoldName(rawName);
  const files = kind === 'fullstack' ? fullstackFiles(name) : kind === 'script' ? scriptFiles(name) : frontendFiles(name);
  const md = agentsMd(name, kind, VERIFY[kind]);
  const all = [...files.filter((f) => f.path !== 'AGENTS.md'), { path: 'AGENTS.md', content: md }];
  const withReadme = all.some((f) => f.path === 'README.md')
    ? all
    : [...all, { path: 'README.md', content: README(name, TITLE[kind]) }];
  return {
    kind,
    title: `${TITLE[kind]} · ${name}`,
    files: withReadme,
    agents_md: md,
    verify: VERIFY[kind],
    notes: NOTES[kind],
  };
}
