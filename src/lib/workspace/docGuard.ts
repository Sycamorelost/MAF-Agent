//! 文件面板关闭守卫 —— 未保存修改在关面板前询问。
//!
//! 面板(DocPane)把「是否脏 / 如何保存」注册进来,关闭入口(标签 ×、面板 ×)
//! 统一走 confirmCloseDoc:无注册或不脏直接放行,否则按用户偏好
//! (localStorage 记忆)保存 / 放弃 / 取消。

import { uiChoose } from '../../components/confirmService';

/** 面板注册给关闭守卫的两个能力:查脏、保存(返回是否成功)。 */
export interface DocGuard {
  dirty: () => boolean;
  save: () => Promise<boolean>;
}

/** 记住选择的 localStorage 键(ConfirmHost 在勾选「记住」时写入 save / discard)。 */
export const DOC_CLOSE_REMEMBER_KEY = 'docw.closeChoice';

const guards = new Map<string, DocGuard>();

/** 注册面板守卫,返回注销函数(注销时只删自己,避免覆盖后误删新的注册)。 */
export function registerDocGuard(paneId: string, guard: DocGuard): () => void {
  guards.set(paneId, guard);
  return () => {
    if (guards.get(paneId) === guard) guards.delete(paneId);
  };
}

function readRemembered(): string | null {
  try {
    return typeof localStorage === 'undefined' ? null : localStorage.getItem(DOC_CLOSE_REMEMBER_KEY);
  } catch {
    return null;
  }
}

/** 关闭前确认:true 表示可以关闭,false 表示保持面板打开。 */
export async function confirmCloseDoc(paneId: string): Promise<boolean> {
  const guard = guards.get(paneId);
  if (!guard || !guard.dirty()) return true;

  const remembered = readRemembered();
  if (remembered === 'save') return guard.save();
  if (remembered === 'discard') return true;

  const r = await uiChoose({
    title: '文件有未保存的修改',
    message: '关闭前是否保存修改？',
    confirmText: '保存并关闭',
    extraText: '不保存',
    cancelText: '取消',
    rememberKey: DOC_CLOSE_REMEMBER_KEY,
    rememberLabel: '记住我的选择，以后不再询问',
  });
  if (r === 'cancel') return false;
  if (r === 'extra') return true;
  // 保存失败时保持面板打开,错误提示由 DocPane 自己显示
  return guard.save();
}
