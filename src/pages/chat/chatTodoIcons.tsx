import { IconCheck, IconClock, IconPlay, IconStop } from '../../components/icons';

/** 任务状态图标:与文字、语义色同时表达状态,不用文本对勾充当图标。 */
export function TodoStatusIcon({ status, size = 13 }: { status: string; size?: number }) {
  if (status === 'completed') return <IconCheck size={size} />;
  if (status === 'in_progress') return <IconPlay size={size} />;
  if (status === 'cancelled') return <IconStop size={size} />;
  return <IconClock size={size} />;
}
