//! 包管理器命令构造(§8.1「命令不靠猜」的执行侧)。
//!
//! 规则:
//! - pnpm / yarn 一律走 `corepack <manager>`:这两个管理器常由 Corepack 提供,
//!   直接写 `pnpm` 在没全局安装的机器上会报「'pnpm' is not recognized」(实机已复现)。
//!   corepack 随 Node 分发,只要项目能跑 Node 就可用;已全局安装 pnpm 时同样兼容。
//! - npm / bun / 其他管理器保持原样,不额外包一层。

export function managerBin(manager: string): string {
  const m = manager.trim().toLowerCase();
  return m === 'pnpm' || m === 'yarn' ? `corepack ${m}` : manager;
}

/** 运行 package.json 里的脚本,例如 `corepack pnpm run test`。 */
export function runScriptCommand(manager: string, script: string): string {
  return `${managerBin(manager)} run ${script}`;
}
