/** 会话实际使用的模型(providerId + model)。 */
export interface ModelRef {
  providerId: string;
  model: string;
}

/**
 * 解析会话记录的模型:`provider/model`,兼容旧的裸模型名。
 * 只接受「已配置 Key 且模型仍在启用列表中」的模板,无法解析返回 null
 * (由调用方回退到全局当前选择)。
 */
export function resolveSessionModel(
  modelId: string | null | undefined,
  templates: { id: string; models: string[] }[],
  hasKey: Record<string, boolean>,
): ModelRef | null {
  if (!modelId) return null;
  const ready = templates.filter((t) => hasKey[t.id] && t.models.length > 0);
  const i = modelId.indexOf('/');
  if (i > 0) {
    const providerId = modelId.slice(0, i);
    const model = modelId.slice(i + 1);
    const t = ready.find((x) => x.id === providerId);
    return t && t.models.includes(model) ? { providerId, model } : null;
  }
  const t = ready.find((x) => x.models.includes(modelId));
  return t ? { providerId: t.id, model: modelId } : null;
}
