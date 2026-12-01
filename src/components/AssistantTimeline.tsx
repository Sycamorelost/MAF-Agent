//! 流式与历史共用的 assistant 时间线;所有片段均为消息列的直接子块。

import { useMemo } from 'react';
import { buildAssistantTimeline, cutTimelineSegments } from '../lib/assistantTimeline';
import { useSubagentsStore } from '../stores/subagents';
import { MemoMarkdown } from './MemoMarkdown';
import { SubagentCard } from './SubagentCard';
import { ToolTrace, ToolTraceGroup } from './ToolTrace';

interface Props {
  content: string;
  sessionId?: string;
  /** 仅当前流式回复或最后一条历史回复接收实时任务,避免错绑旧消息。 */
  live?: boolean;
  streaming?: boolean;
  /** 历史长消息预览的正文预算;缺省显示完整时间线。 */
  maxChars?: number;
}

export function AssistantTimeline({ content, sessionId, live = false, streaming = false, maxChars }: Props) {
  const tasksById = useSubagentsStore((state) =>
    live && sessionId ? state.bySession[sessionId] : undefined,
  );
  const timeline = useMemo(
    () => buildAssistantTimeline(content, Object.values(tasksById ?? {})),
    [content, tasksById],
  );
  const segments = useMemo(
    () => (maxChars == null ? timeline : cutTimelineSegments(timeline, maxChars)),
    [timeline, maxChars],
  );
  const lastText = segments.reduce((last, segment, index) => (segment.kind === 'text' ? index : last), -1);

  return segments.map((segment, index) => {
    if (segment.kind === 'text') {
      return (
        <div className="bubble" key={`m${index}`}>
          <div className="md">
            <MemoMarkdown content={segment.text} withCodeBlock streaming={streaming} />
            {streaming && index === lastText && <span className="stream-cursor" aria-hidden="true" />}
          </div>
        </div>
      );
    }
    if (segment.kind === 'subagent') {
      const key = segment.task ? `s${segment.task.task_id}` : `s${index}`;
      return <SubagentCard key={key} trace={segment.trace} task={segment.task} />;
    }
    return segment.raws.length === 1 ? (
      <ToolTrace key={`t${index}`} raw={segment.raws[0]} />
    ) : (
      <ToolTraceGroup key={`t${index}`} raws={segment.raws} />
    );
  });
}
