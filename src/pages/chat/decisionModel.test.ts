import { describe, expect, it } from 'vitest';
import type { DecisionQuestion } from '../../lib/ipc/decision';
import {
  CUSTOM_OPTION_ID,
  buildAnswers,
  initDraft,
  missingRequired,
  setCustom,
  summaryTitle,
  toggleOption,
} from './decisionModel';

function question(over: Partial<DecisionQuestion> = {}): DecisionQuestion {
  return {
    id: 'stack',
    prompt: '技术栈?',
    required: true,
    selection_mode: 'single',
    allow_custom: true,
    options: [
      { id: 'rust', title: 'Rust' },
      { id: 'ts', title: 'TypeScript' },
    ],
    recommended: ['rust'],
    ...over,
  };
}

describe('decisionModel', () => {
  it('initializes empty drafts and never preselects recommended options', () => {
    const draft = initDraft([question()]);
    expect(draft.stack).toEqual({ selected: [], custom: '' });
  });

  it('single mode replaces selection; multiple toggles; open ignores options', () => {
    const q = question();
    let draft = initDraft([q]);
    draft = toggleOption(draft, q, 'rust');
    expect(draft.stack.selected).toEqual(['rust']);
    draft = toggleOption(draft, q, 'ts');
    expect(draft.stack.selected).toEqual(['ts']);
    // 再次点击同一项 = 取消选择
    draft = toggleOption(draft, q, 'ts');
    expect(draft.stack.selected).toEqual([]);

    const multi = question({ id: 'm', selection_mode: 'multiple' });
    draft = initDraft([multi]);
    draft = toggleOption(draft, multi, 'rust');
    draft = toggleOption(draft, multi, 'ts');
    expect(draft.m.selected).toEqual(['rust', 'ts']);

    const open = question({ id: 'o', selection_mode: 'open', options: [] });
    draft = initDraft([open]);
    expect(toggleOption(draft, open, 'rust').o.selected).toEqual([]);
  });

  it('flags only unanswered required questions', () => {
    const required = question();
    const optional = question({ id: 'opt', required: false });
    let draft = initDraft([required, optional]);
    expect(missingRequired([required, optional], draft)).toEqual(['stack']);
    draft.stack = { selected: ['rust'], custom: '' };
    expect(missingRequired([required, optional], draft)).toEqual([]);
    // 选中「其他方案」并填写内容,同样算已回答
    draft = setCustom(draft, required, '用现有栈');
    expect(draft.stack.selected).toEqual([CUSTOM_OPTION_ID]);
    expect(missingRequired([required, optional], draft)).toEqual([]);
    // 只勾「其他方案」却不写内容,仍算未回答
    draft.stack = { selected: [CUSTOM_OPTION_ID], custom: '  ' };
    expect(missingRequired([required, optional], draft)).toEqual(['stack']);
  });

  it('submits custom text through the pseudo option and never leaks its id', () => {
    const single = question();
    const open = question({ id: 'note', selection_mode: 'open', options: [], allow_custom: true });
    let draft = initDraft([single, open]);
    draft = setCustom(draft, single, '  只做后端  ');
    draft = setCustom(draft, open, '控制在 2000 字');
    const answers = buildAnswers([single, open], draft);
    expect(answers[0]).toEqual({ question_id: 'stack', selected: [], custom: '只做后端' });
    expect(answers[1]).toEqual({ question_id: 'note', selected: [], custom: '控制在 2000 字' });
  });

  it('keeps real options alongside custom text in multiple mode', () => {
    const multi = question({ id: 'm', selection_mode: 'multiple' });
    let draft = initDraft([multi]);
    draft = toggleOption(draft, multi, 'rust');
    draft = setCustom(draft, multi, '补充:需要缓存');
    expect(draft.m.selected).toEqual(['rust', CUSTOM_OPTION_ID]);
    expect(buildAnswers([multi], draft)[0]).toEqual({
      question_id: 'm',
      selected: ['rust'],
      custom: '补充:需要缓存',
    });
  });

  it('drops leftover custom text once the pseudo option is deselected', () => {
    const q = question();
    let draft = initDraft([q]);
    draft = setCustom(draft, q, '先做前端');
    draft = toggleOption(draft, q, 'rust');
    expect(buildAnswers([q], draft)[0]).toEqual({
      question_id: 'stack',
      selected: ['rust'],
      custom: '',
    });
  });

  it('does not send custom text when the question disallows it', () => {
    const q = question({ allow_custom: false });
    const draft = { stack: { selected: ['rust'], custom: '不应提交' } };
    expect(buildAnswers([q], draft)[0].custom).toBe('');
  });

  it('labels resolved summaries', () => {
    expect(summaryTitle({ resolution: 'user' })).toBe('你的决策');
    expect(summaryTitle({ resolution: 'auto_decide' })).toBe('已自动决策');
    expect(summaryTitle({ resolution: 'cancelled' })).toBe('决策已取消');
  });
});
