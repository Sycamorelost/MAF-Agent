//! 会话底部需求决策卡:合并展示 1—3 个关联问题,提交后原任务自动继续。
//! 卡片不是权限审批,不改变任何工具授权。
//! 已解决摘要与自动决策提示分别由 `DecisionNotices` 承接,本组件只负责待决策态。

import { useEffect, useId, useRef, useState } from 'react';
import { IconChevronDown, IconChevronRight } from '../../components/icons';
import {
  SOURCE_LABEL,
  STAGE_LABEL,
  buildAnswers,
  initDraft,
  missingRequired,
  setCustom,
  toggleOption,
  type DecisionDraft,
} from './decisionModel';
import { TodoStatusIcon } from './chatTodoIcons';
import { DecisionQuestionBlock } from './DecisionQuestionBlock';
import type { DecisionState } from './useDecisionState';

interface Props {
  state: DecisionState;
  /** 原 run 已中断时,用摘要文本自动续跑;必须带回决策所属会话,避免发进别的会话。 */
  onResume: (text: string, ownerSessionId: string) => void;
}

type Busy = 'idle' | 'submitting' | 'auto' | 'cancel';

export function DecisionPrompt({ state, onResume }: Props) {
  const request = state.pending[0];
  const requestId = request?.decision_id ?? '';
  const [draft, setDraft] = useState<DecisionDraft>({});
  const [busy, setBusy] = useState<Busy>('idle');
  const [localError, setLocalError] = useState<string | null>(null);
  const [showFade, setShowFade] = useState(false);
  // 与任务清单条一致:头部可收起;决策默认展开,题面直接可答。
  const [expanded, setExpanded] = useState(true);
  const questionsRef = useRef<HTMLDivElement | null>(null);
  const bodyId = useId();

  // 底部渐隐只在「确实还能往下滚」时出现:内容没溢出,或已滚到底,
  // 最后一行的下沿都不会被遮罩吃掉。
  const syncFade = () => {
    const el = questionsRef.current;
    if (!el) return;
    const overflowing = el.scrollHeight > el.clientHeight + 1;
    setShowFade(overflowing && el.scrollTop + el.clientHeight < el.scrollHeight - 8);
  };

  // 换一张卡(或同一会话来了新请求)时重置草稿,绝不复用上一题的答案。
  useEffect(() => {
    if (!request) return;
    setDraft(initDraft(request.questions));
    setLocalError(null);
    setBusy('idle');
    setShowFade(false);
    setExpanded(true);
    // 只认决策 id:refresh 会换新对象引用,按对象重置会清掉用户刚选的答案。
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [requestId]);

  // 内容或可视高度变化(换题、报错、窗口缩放)后重新判断是否溢出。
  useEffect(() => {
    const el = questionsRef.current;
    if (!el) return;
    syncFade();
    if (typeof ResizeObserver === 'undefined') return;
    const ro = new ResizeObserver(syncFade);
    ro.observe(el);
    for (const child of Array.from(el.children)) ro.observe(child);
    return () => ro.disconnect();
  }, [requestId]);

  // 只认最近一条:关掉最新摘要后不应把更早的旧摘要顶上来。
  const askLocal = (message: string, questionId?: string) => {
    setLocalError(message);
    if (!questionId) return;
    const node = document.getElementById(`decision-q-${questionId}`);
    node?.querySelector<HTMLElement>('input,textarea')?.focus();
  };

  const onSubmit = async () => {
    if (!request || busy !== 'idle') return;
    const missing = missingRequired(request.questions, draft);
    if (missing.length > 0) {
      const first = request.questions.find((q) => q.id === missing[0]);
      askLocal(
        `请先回答必答问题:${missing
          .map((id) => request.questions.find((q) => q.id === id)?.prompt ?? id)
          .join('、')}`,
        first?.id,
      );
      return;
    }
    setBusy('submitting');
    setLocalError(null);
    try {
      const result = await state.submit(requestId, buildAnswers(request.questions, draft), '');
      if (result.resume_text) onResume(result.resume_text, request.session_id);
    } catch (e) {
      // 失败保留已选内容:清空草稿会把用户刚做的选择弄丢。
      setLocalError(`提交失败:${e instanceof Error ? e.message : String(e)}`);
    } finally {
      setBusy('idle');
    }
  };

  // 交给模型决定:只跳过当前这一次询问,长期静默走 设置·外观 的默认模式。
  const onAuto = async () => {
    if (!request || busy !== 'idle') return;
    setBusy('auto');
    try {
      const result = await state.auto(requestId, 'task');
      if (result.resume_text) onResume(result.resume_text, request.session_id);
    } catch (e) {
      setLocalError(`设置失败:${e instanceof Error ? e.message : String(e)}`);
    } finally {
      setBusy('idle');
    }
  };

  const onCancel = async () => {
    if (!request || busy !== 'idle') return;
    setBusy('cancel');
    try {
      await state.cancel(requestId);
    } catch {
      /* 错误由 state.error 展示 */
    } finally {
      setBusy('idle');
    }
  };

  if (!request) return null;

  const error = localError ?? state.error;
  const disabled = busy !== 'idle';
  // 全部必答时「必答」标签是噪音,只有存在选答题时才标注。
  const partialRequired = request.questions.some((q) => !q.required);
  // 头部读数:已回答题数 / 总题数,与任务清单条的完成比例同构。
  const total = request.questions.length;
  const answered = request.questions.filter((q) => {
    const value = draft[q.id];
    return Boolean(value) && (value.selected.length > 0 || value.custom.trim().length > 0);
  }).length;
  const percent = total > 0 ? Math.round((answered / total) * 100) : 0;
  const allAnswered = total > 0 && answered === total;

  return (
    <section className="chat-decision" aria-label="需求决策" aria-busy={disabled}>
      <button
        type="button"
        className="dec-head"
        aria-expanded={expanded}
        aria-controls={bodyId}
        onClick={() => setExpanded((v) => !v)}
      >
        <span className="dec-kicker">决策</span>
        <span className="dec-count">
          {answered}/{total}
        </span>
        <span
          className="dec-progress"
          role="progressbar"
          aria-label={`已填写 ${percent}%`}
          aria-valuemin={0}
          aria-valuemax={100}
          aria-valuenow={percent}
        >
          <i style={{ width: `${percent}%` }} />
        </span>
        <span className="dec-summary">
          <span className="dec-summary-state">
            <TodoStatusIcon status={allAnswered ? 'completed' : 'pending'} size={12} />
            <span>{allAnswered ? '已填写' : '待确认'}</span>
          </span>
          <span className="dec-summary-brief">{request.topic}</span>
        </span>
        <span className="dec-meta">
          {STAGE_LABEL[request.stage] ?? request.stage} · {SOURCE_LABEL[request.source] ?? request.source}
        </span>
        {expanded ? <IconChevronDown size={14} /> : <IconChevronRight size={14} />}
      </button>
      {expanded && (
        <div className="dec-body" id={bodyId}>
          {state.pending.length > 1 && (
            <p className="dec-queue">还有 {state.pending.length - 1} 个待决策请求,提交后依次显示。</p>
          )}

          <div
            className={`dec-questions${showFade ? ' is-scroll' : ''}`}
            ref={questionsRef}
            onScroll={syncFade}
          >
            {request.questions.map((q) => (
              <DecisionQuestionBlock
                key={q.id}
                question={q}
                value={draft[q.id] ?? { selected: [], custom: '' }}
                disabled={disabled}
                showRequired={partialRequired}
                onCustom={(text) => setDraft((prev) => setCustom(prev, q, text))}
                onToggle={(optionId) => setDraft((prev) => toggleOption(prev, q, optionId))}
              />
            ))}
          </div>

          {error && (
            <p className="dec-error" role="alert">
              {error}
            </p>
          )}

          <div className="dec-actions">
            <button type="button" className="btn-ghost" disabled={disabled} onClick={() => void onAuto()}>
              由模型决定
            </button>
            <button type="button" className="dec-cancel" disabled={disabled} onClick={() => void onCancel()}>
              {busy === 'cancel' ? '取消中…' : '取消等待'}
            </button>
            {/* 主操作贴右下角:次要动作靠左,视线终点落在「提交决策」 */}
            <span className="dec-spacer" />
            <button type="button" className="btn" disabled={disabled} onClick={() => void onSubmit()}>
              {busy === 'submitting' ? '提交中…' : '提交决策'}
            </button>
          </div>
        </div>
      )}
    </section>
  );
}
