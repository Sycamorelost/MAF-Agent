//! 决策卡中的单个问题:真实 radio/checkbox 语义 + 「其他方案」伪选项输入。
//! 选项与补充均为纯文本渲染,不执行任何 HTML/脚本。

import { useId } from 'react';
import type { DecisionQuestion } from '../../lib/ipc/decision';
import { CUSTOM_OPTION_ID, selectionModeOf, type QuestionDraft } from './decisionModel';

interface Props {
  question: DecisionQuestion;
  value: QuestionDraft;
  disabled: boolean;
  /** 同一张卡里存在选答题时才给必答题标注「必答」。 */
  showRequired: boolean;
  /** 自定义输入:模型层会自动把「其他方案」置为选中。 */
  onCustom: (text: string) => void;
  onToggle: (optionId: string) => void;
}

export function DecisionQuestionBlock({
  question,
  value,
  disabled,
  showRequired,
  onCustom,
  onToggle,
}: Props) {
  const groupId = useId();
  const titleId = `${groupId}-title`;
  const customInputId = `${groupId}-custom`;
  const mode = selectionModeOf(question);
  const isOpen = mode === 'open';
  const customChecked = value.selected.includes(CUSTOM_OPTION_ID);
  const inputType = mode === 'multiple' ? 'checkbox' : 'radio';
  return (
    <section className="dec-q" id={`decision-q-${question.id}`} role="group" aria-labelledby={titleId}>
      <div className="dec-q-title" id={titleId}>
        <span className="dec-q-text">{question.prompt}</span>
        {question.required && showRequired && <span className="dec-required">必答</span>}
      </div>
      {question.context && <p className="dec-q-context">{question.context}</p>}
      {!isOpen && (
        <div className="dec-options">
          {question.options.map((opt) => {
            const checked = value.selected.includes(opt.id);
            const recommended = question.recommended.includes(opt.id);
            return (
              <label
                key={opt.id}
                className={`dec-option${checked ? ' on' : ''}`}
                title={recommended ? (question.recommended_reason ?? '推荐项') : undefined}
              >
                <input
                  type={inputType}
                  name={`dec-${groupId}`}
                  value={opt.id}
                  checked={checked}
                  disabled={disabled}
                  onChange={() => onToggle(opt.id)}
                />
                <span className="dec-option-title" title={opt.title}>
                  <span className="dec-option-name">{opt.title}</span>
                  {recommended && <span className="dec-recommend">推荐</span>}
                </span>
                {opt.description && (
                  <span className="dec-option-desc" title={opt.description}>
                    {opt.description}
                  </span>
                )}
              </label>
            );
          })}
          {question.allow_custom && (
            <div className={`dec-option dec-option-custom${customChecked ? ' on' : ''}`}>
              <input
                id={customInputId}
                type={inputType}
                name={`dec-${groupId}`}
                value={CUSTOM_OPTION_ID}
                checked={customChecked}
                disabled={disabled}
                onChange={() => onToggle(CUSTOM_OPTION_ID)}
              />
              <label className="dec-option-title" htmlFor={customInputId}>
                <span className="dec-option-name">其他方案</span>
              </label>
              {customChecked && (
                <textarea
                  className="dec-custom-input dec-option-custom-input"
                  rows={2}
                  value={value.custom}
                  disabled={disabled}
                  maxLength={4000}
                  placeholder="填写你的方案或补充要求"
                  onChange={(e) => onCustom(e.target.value)}
                />
              )}
            </div>
          )}
        </div>
      )}
      {isOpen && (
        <label className="dec-custom">
          <span className="dec-custom-label">你的回答</span>
          <textarea
            className="dec-custom-input"
            rows={2}
            value={value.custom}
            disabled={disabled}
            maxLength={4000}
            placeholder="直接填写你的要求"
            onChange={(e) => onCustom(e.target.value)}
          />
        </label>
      )}
    </section>
  );
}
