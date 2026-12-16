import * as ipc from '../../lib/ipc';
import type { MemoryStrategy } from '../../lib/ipc';
import { injectByStrategy, enforceBudget, MEMORY_BUDGET_TOKENS } from '../../lib/memoryInject';
import { useMemoryStore } from '../../stores/memory';
import { fenceUntrusted } from '../../lib/systemPrompt';

/** 正在提炼的会话,避免并发重复提炼。 */
const summarizing = new Set<string>();

/** 需要时后台自动提炼记忆:needs_summarize → summarize_memory → write_memory → 刷新面板。
 *  D3.7:优先使用设置中的提炼专用小模型,缺省回退当前会话模型。
 *  B2:Agent 模板 memory_write=false 时跳过(如代码审查/翻译等不写记忆的智能体)。 */
export async function maybeAutoSummarize(
  sessionId: string, providerId: string, model: string, memoryWrite: boolean,
) {
  if (!memoryWrite || summarizing.has(sessionId)) return;
  try {
    const need = await ipc.needsSummarize(sessionId);
    if (!need) return;
    summarizing.add(sessionId);
    // 提炼专用模型设置(缺省 = 当前会话模型);base_url 由后端按 provider_id 解析模板
    const settings = await ipc.getSettings().catch(() => null);
    const content = await ipc.summarizeMemory({
      session_id: sessionId,
      provider_id: settings?.summarize_provider_id || providerId,
      model: settings?.summarize_model || model,
      custom_base_url: null, custom_display_name: null,
    });
    // M3:提炼命令已在后端落盘 memory.md 并写入结构化条目,这里不再二次 writeMemory。
    void content;
    await useMemoryStore.getState().load(sessionId);
  } catch (e) {
    console.warn('[auto_summarize] failed:', e);
  } finally {
    summarizing.delete(sessionId);
  }
}

/** 用记忆正文 + 注入策略组装 system。 */
export function composeSystemPrompt(
  base: string, memBody: string, strategy: MemoryStrategy,
): string {
  const injected = injectByStrategy(memBody, strategy);
  if (!injected) return base;
  // D3.5 注入预算护栏:超限硬截断兜底(正常路径已在发送前自动压缩)
  const memText = enforceBudget(injected);
  // G3:memory.md 是外部写入的非可信内容,用围栏包裹防止提示注入
  const fenced = fenceUntrusted(memText);
  return `${base}\n\n以下是关于当前会话的记忆(memory.md),请在回答时参考:\n\n${fenced}`;
}

/** D3.5:记忆预算护栏(发送前检测,超限自动压缩),返回压缩提示(无提示时 null)。 */
export async function compressMemoryIfOverBudget(
  sessionId: string,
  current: { providerId: string; model: string },
  reload: (sessionId: string) => Promise<void>,
): Promise<string | null> {
  let st: ipc.BudgetStatus;
  try {
    st = await ipc.memoryBudgetStatus(sessionId);
  } catch {
    return null;
  }
  if (!st.over) return null;
  try {
    // 提炼专用小模型优先(D3.7)
    const settings = await ipc.getSettings().catch(() => null);
    const content = await ipc.summarizeMemory({
      session_id: sessionId,
      provider_id: settings?.summarize_provider_id || current.providerId,
      model: settings?.summarize_model || current.model,
      custom_base_url: null, custom_display_name: null,
    });
    void content;
    await reload(sessionId);
    const after = await ipc.memoryBudgetStatus(sessionId).catch(() => null);
    const to = after?.tokens ?? '?';
    return `记忆已自动压缩(约 ${st.tokens} → ${to} tokens,上限 ${MEMORY_BUDGET_TOKENS})`;
  } catch {
    return '记忆超出预算,自动压缩失败,本次注入将临时截断';
  }
}
