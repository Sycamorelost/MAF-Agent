//! M5 验证步骤规划(§8.4)—— 由项目画像推导「最小验证集合」。
//!
//! 硬规则(与 VerifyReport 契约一致):
//! - 只列出项目真实存在的脚本;缺脚本显式标为「未发现」,不补默认命令
//! - 规划出来的步骤一律是 not_run,只有真的跑过才可能变成 passed/failed
//! - 不执行安装、不联网(安装属于单独审批动作)

import type { ProjectProfile } from './types';
import { runScriptCommand } from './commands';

export interface VerifyStepSpec {
  key: string;
  label: string;
  /** null = 项目没有该脚本,不可运行 */
  command: string | null;
  /** 命令的 cwd(子应用使用自己的目录) */
  cwd: string | null;
  /** 建议默认勾选(快且信息量高) */
  recommended: boolean;
}

const CANDIDATES: Array<{ key: string; label: string; names: string[]; recommended: boolean }> = [
  { key: 'typecheck', label: '类型检查', names: ['typecheck', 'type-check', 'check'], recommended: true },
  { key: 'lint', label: '静态检查', names: ['lint'], recommended: false },
  { key: 'test', label: '单元测试', names: ['test'], recommended: true },
  { key: 'build', label: '构建', names: ['build'], recommended: false },
];

/** 根应用(目录为 `.`)优先;没有根应用时退回第一个带脚本的应用。 */
function primaryApp(profile: ProjectProfile) {
  const withScripts = profile.apps.filter((a) => Object.keys(a.scripts).length > 0);
  return withScripts.find((a) => a.dir === '.') ?? withScripts[0] ?? null;
}

/**
 * 规划验证步骤。
 * 审计口径:profile 为空(未扫描/扫描失败)时返回空数组 —— 空数组在 UI 上是「未运行」,
 * 不会伪装成全部通过。
 */
export function planVerifySteps(profile: ProjectProfile | null): VerifyStepSpec[] {
  if (!profile) return [];
  const app = primaryApp(profile);
  if (!app) return [];

  return CANDIDATES.map((c) => {
    const script = c.names.find((n) => app.scripts[n]);
    const base = script ? runScriptCommand(app.manager, script) : null;
    return {
      key: c.key,
      label: script ? c.label : `${c.label}(未发现脚本)`,
      command: base ? (app.dir === '.' ? base : `cd ${app.dir} && ${base}`) : null,
      cwd: null,
      recommended: c.recommended && Boolean(base),
    };
  });
}
