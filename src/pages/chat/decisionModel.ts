//! 决策卡的纯函数:草稿初始化、选项切换、必答校验与答案组装。
//! 与后端使用同一组约束(单选/多选/开放、必答、自定义补充),前端只做即时反馈,
//! 最终校验仍以后端为准。

import type { DecisionAnswer, DecisionQuestion, DecisionSelectionMode } from '../../lib/ipc/decision';

export interface QuestionDraft {
  selected: string[];
  custom: string;
}

export type DecisionDraft = Record<string, QuestionDraft>;

/** 「其他方案」伪选项 id:只用于前端选中态,提交前会被剔除,后端仍只收真实选项 id。 */
export const CUSTOM_OPTION_ID = '__custom__';

export const STAGE_LABEL: Record<string, string> = {
  planning: '规划阶段',
  execution: '执行阶段',
  review: '审查阶段',
  delivery: '交付阶段',
};

export const SOURCE_LABEL: Record<string, string> = {
  model: '由助手发起',
  workflow: '由工作流发起',
  tool: '由工具结果发起',
};

/** 打开卡片时每题都是空草稿;不要在卡片内预选中推荐项。 */
export function initDraft(questions: DecisionQuestion[]): DecisionDraft {
  const draft: DecisionDraft = {};
  for (const q of questions) draft[q.id] = { selected: [], custom: '' };
  return draft;
}

export function selectionModeOf(q: DecisionQuestion): DecisionSelectionMode {
  return q.selection_mode === 'multiple' || q.selection_mode === 'open' ? q.selection_mode : 'single';
}

/** 切换选项:单选替换、多选增删;开放题不允许选择候选项。 */
export function toggleOption(
  draft: DecisionDraft,
  question: DecisionQuestion,
  optionId: string,
): DecisionDraft {
  const mode = selectionModeOf(question);
  if (mode === 'open') return draft;
  const current = draft[question.id] ?? { selected: [], custom: '' };
  let selected: string[];
  if (mode === 'single') {
    selected = current.selected.includes(optionId) ? [] : [optionId];
  } else {
    selected = current.selected.includes(optionId)
      ? current.selected.filter((id) => id !== optionId)
      : [...current.selected, optionId];
  }
  return { ...draft, [question.id]: { ...current, selected } };
}

/** 填写自定义内容即视为选中「其他方案」:单选替换候选项,多选与候选项并存。 */
export function setCustom(draft: DecisionDraft, question: DecisionQuestion, custom: string): DecisionDraft {
  const current = draft[question.id] ?? { selected: [], custom: '' };
  if (selectionModeOf(question) === 'open') {
    return { ...draft, [question.id]: { ...current, custom } };
  }
  const selected = current.selected.includes(CUSTOM_OPTION_ID)
    ? current.selected
    : selectionModeOf(question) === 'single'
      ? [CUSTOM_OPTION_ID]
      : [...current.selected, CUSTOM_OPTION_ID];
  return { ...draft, [question.id]: { selected, custom } };
}

/** 返回仍未回答的必答题 id,用于提交前定位并聚焦。 */
export function missingRequired(questions: DecisionQuestion[], draft: DecisionDraft): string[] {
  return questions
    .filter((q) => q.required)
    .filter((q) => {
      const value = draft[q.id];
      if (!value) return true;
      const selected = value.selected.filter((id) => id !== CUSTOM_OPTION_ID);
      const customOn = value.selected.includes(CUSTOM_OPTION_ID);
      const customText = value.custom.trim();
      if (selectionModeOf(q) === 'open') return customText.length === 0;
      if (selected.length > 0) return false;
      // 只勾了「其他方案」却没写内容,仍算未回答
      return !(q.allow_custom && customOn && customText.length > 0);
    })
    .map((q) => q.id);
}

/** 组装提交给后端的答案(保留用户填写的中文与换行,不做富文本处理)。 */
export function buildAnswers(questions: DecisionQuestion[], draft: DecisionDraft): DecisionAnswer[] {
  return questions.map((q) => {
    const value = draft[q.id] ?? { selected: [], custom: '' };
    const open = selectionModeOf(q) === 'open';
    const customOn = value.selected.includes(CUSTOM_OPTION_ID);
    // 自定义内容只在「其他方案」被选中(或开放题)时提交,取消选中后残留的文字不再混入结果。
    const custom = open || (q.allow_custom && customOn) ? value.custom.trim() : '';
    return {
      question_id: q.id,
      selected: open ? [] : value.selected.filter((id) => id !== CUSTOM_OPTION_ID),
      custom,
    };
  });
}

/** 已解决摘要的标题。 */
export function summaryTitle(record: { resolution: string }): string {
  if (record.resolution === 'auto_decide') return '已自动决策';
  if (record.resolution === 'cancelled') return '决策已取消';
  return '你的决策';
}
