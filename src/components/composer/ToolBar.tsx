import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from 'react';
import { createPortal } from 'react-dom';
import type { ChatMode } from '../../lib/ipc';
import { usePinMenu } from './usePinMenu';
import {
  IconAttach,
  IconChat,
  IconChevronDown,
  IconDoc,
  IconGlobe,
  IconPlus,
  IconSend,
  IconStop,
  IconTerminal,
  IconUpload,
} from '../icons';

// 刻意不设 accept 过滤:拖入/粘贴/附件中心导入都允许任意格式,
// 权威拦截在后端 attachment_guard(黑名单 + 可执行魔数)。
// 按扩展名写死 accept 曾把 pptx/zip/7z/音频挡在选择框外,导致预览能力不可达。

/** 运行模式控件(V50):Chat 不接触本机,Task 放开全量能力。 */
export interface ModeControl {
  value: ChatMode;
  onChange: (mode: ChatMode) => void;
}

/** 计划模式控件(D-05):开启后写/执行类工具被拒绝。 */
export interface PlanControl {
  value: boolean;
  onChange: (enabled: boolean) => void;
}

interface Props {
  disabled?: boolean;
  onPickFiles?: (files: File[]) => void;
  webSearch?: boolean;
  onToggleWebSearch?: () => void;
  /** 运行模式(Chat / Task);null 不渲染 */
  mode?: ModeControl | null;
  /** 计划模式(D-05);仅在 Task 下渲染 */
  plan?: PlanControl | null;
  sending?: boolean;
  onStop?: () => void;
  /** 发送按钮是否可用(原文非空或有附件,且未 disabled) */
  canSend: boolean;
  onSend: () => void;
  /** 本会话模型选择器:置于工具条右端、发送按钮之前 */
  model?: { name: string; full: string; ready: boolean; onOpen: () => void } | null;
  /** 芯片只保留图标(小窗紧凑模式) */
  iconOnly?: boolean;
  /** 追加到工具条的自定义 chip(智能体 / 会话设置等) */
  children?: ReactNode;
  /** 打开「从附件中心导入」选择器;未提供时附件按钮保持直接选文件 */
  onOpenAttachmentCenter?: () => void;
  /** 发送区前置槽(置于模型选择器左侧,如「回到最新进度」) */
  leadingSlot?: ReactNode;
}

/** 输入框底部工具条:附件 / 联网 / 运行模式 / 自定义 chip / 发送或停止。 */
export default function ToolBar({
  disabled,
  onPickFiles,
  webSearch,
  onToggleWebSearch,
  mode,
  plan,
  sending,
  onStop,
  canSend,
  onSend,
  model,
  iconOnly,
  children,
  onOpenAttachmentCenter,
  leadingSlot,
}: Props) {
  const fileRef = useRef<HTMLInputElement>(null);
  /** 附件来源浮层:本地上传 / 附件中心 */
  const [srcMenu, setSrcMenu] = useState(false);
  /**
   * 浮层定位:实测锚点矩形,换算 fixed 坐标与可用高度(见 usePinMenu)。
   * 浮层渲染到 document.body,避免被顶部任务条或输入区容器裁切。
   */
  const srcBtnRef = useRef<HTMLButtonElement>(null);
  const srcMenuRef = useRef<HTMLDivElement>(null);
  const src = usePinMenu(srcMenu, srcBtnRef, srcMenuRef, {
    minHeight: 120,
    fallbackWidth: 176,
  });
  /**
   * 工具条紧凑态:工作台态 chip 变多(联网/模式/权限/智能体),再加上右侧
   * 「模型 + 发送」,输入条可用宽度不足时会把 chip 挤到第二行。
   * 这里按 chip 实测宽度(而非视口宽度)切换 compact:CSS 里收掉模型名,
   * 保证「模型 + 发送」与 chip 始终同一行(plan 5.2 回归修复)。
   */
  const barRef = useRef<HTMLDivElement>(null);
  const chipsRef = useRef<HTMLDivElement>(null);
  const [compact, setCompact] = useState(false);

  /**
   * 紧凑态判定:按 chip 实测总宽 + 右侧「模型(带名) + 发送」预留 200px 与工具条宽比较。
   * chip 总宽不受紧凑态影响(只收模型名),所以判定是稳定的,不会反复切换。
   * [注意] 不能用视口媒体查询:composer 自身有 720px 上限,窄视口下窗口宽度与输入条宽度无关。
   */
  const measureCompact = () => {
    const bar = barRef.current;
    const chips = chipsRef.current;
    if (!bar || !chips) return;
    const scale = Number.parseFloat(getComputedStyle(bar).getPropertyValue('--ui-scale').trim() || '1') || 1;
    const gap = Number.parseFloat(getComputedStyle(chips).columnGap) || 0;
    let need = gap * Math.max(0, chips.children.length - 1);
    for (const el of Array.from(chips.children)) need += (el as HTMLElement).offsetWidth;
    const on = need + 230 * scale > bar.clientWidth;
    setCompact(on);
  };
  useLayoutEffect(() => measureCompact);
  useEffect(() => {
    const bar = barRef.current;
    if (!bar) return;
    const ro = new ResizeObserver(() => measureCompact());
    ro.observe(bar);
    return () => ro.disconnect();
  }, []);

  return (
    <div ref={barRef} className={`composer-bar${compact ? ' compact' : ''}`}>
      <div className="toolbar-chips" ref={chipsRef}>
        {onPickFiles && (
          <>
            <span className="attach-src-wrap">
              <button
                ref={srcBtnRef}
                type="button"
                className="tool-plus"
                onClick={() => {
                  // 提供了来源入口才展开来源选择;否则保持原有直接选文件行为
                  if (onOpenAttachmentCenter) setSrcMenu((v) => !v);
                  else fileRef.current?.click();
                }}
                disabled={disabled}
                title="添加附件(docx / xlsx / pdf / 图片 / 附件中心)"
                aria-label="添加附件"
              >
                <IconPlus size={15} />
              </button>
              {srcMenu &&
                onOpenAttachmentCenter &&
                createPortal(
                  <>
                    <div className="pin-backdrop" onClick={() => setSrcMenu(false)} />
                    <div
                      ref={srcMenuRef}
                      className={`pin-menu pin-menu-portal attach-src-menu ${src.pos.placement}`}
                      style={{
                        top: src.pos.top,
                        bottom: src.pos.bottom,
                        left: src.pos.left,
                        maxHeight: src.pos.maxHeight,
                      }}
                    >
                      <div className="pin-menu-title">添加附件</div>
                      <button
                        type="button"
                        className="attach-src-item"
                        onClick={() => {
                          setSrcMenu(false);
                          fileRef.current?.click();
                        }}
                      >
                        <IconUpload size={14} />
                        <span>从电脑上传</span>
                      </button>
                      {onOpenAttachmentCenter && (
                        <button
                          type="button"
                          className="attach-src-item"
                          onClick={() => {
                            setSrcMenu(false);
                            onOpenAttachmentCenter();
                          }}
                        >
                          <IconAttach size={14} />
                          <span>从附件中心导入</span>
                        </button>
                      )}
                    </div>
                  </>,
                  document.body,
                )}
            </span>
            <input
              ref={fileRef}
              type="file"
              multiple
              style={{ display: 'none' }}
              onChange={(e) => {
                const list = e.target.files;
                if (list?.length) onPickFiles(Array.from(list));
                e.target.value = '';
              }}
            />
          </>
        )}
        {onToggleWebSearch && (
          <button
            type="button"
            className={`tool-chip ${webSearch ? 'on' : ''}`}
            onClick={onToggleWebSearch}
            disabled={disabled}
            title={webSearch ? '联网搜索已开启(点击关闭)' : '开启联网搜索'}
          >
            <IconGlobe size={13} />
            {!iconOnly && <span>联网</span>}
          </button>
        )}
        {mode && !iconOnly && (
          <span
            className="mode-switch"
            role="group"
            aria-label="运行模式"
            title={
              mode.value === 'task'
                ? 'Task 模式:可读写本机文件、执行命令'
                : 'Chat 模式:只对话与联网,不接触本机文件与命令'
            }
          >
            <button
              type="button"
              className={`mode-btn ${mode.value === 'chat' ? 'active' : ''}`}
              onClick={() => mode.onChange('chat')}
              disabled={disabled}
              title="Chat 模式:只对话与联网,不接触本机"
            >
              <IconChat size={13} />
              <span>Chat</span>
            </button>
            <button
              type="button"
              className={`mode-btn ${mode.value === 'task' ? 'active' : ''}`}
              onClick={() => mode.onChange('task')}
              disabled={disabled}
              title="Task 模式:可读写工作区文件、执行命令、调用子代理"
            >
              <IconTerminal size={13} />
              <span>Task</span>
            </button>
          </span>
        )}
        {plan && mode?.value === 'task' && (
          <button
            type="button"
            className={`tool-chip ${plan.value ? 'on' : ''}`}
            onClick={() => plan.onChange(!plan.value)}
            disabled={disabled}
            aria-pressed={plan.value}
            title={
              plan.value
                ? '计划模式:只读调研,写文件/执行命令会被拒绝(点击转为执行)'
                : '开启计划模式:只读调研,不改文件、不执行命令'
            }
          >
            <IconDoc size={13} />
            {!iconOnly && <span>计划</span>}
          </button>
        )}
        {mode && iconOnly && (
          // 紧凑态(小窗)只留一个模式徽标,点击在本会话内切换模式
          <button
            type="button"
            className={`mode-btn mode-badge ${mode.value}`}
            onClick={() => mode.onChange(mode.value === 'task' ? 'chat' : 'task')}
            disabled={disabled}
            aria-label={
              mode.value === 'task' ? '当前 Task 模式,点击切到 Chat' : '当前 Chat 模式,点击切到 Task'
            }
            title={
              mode.value === 'task'
                ? 'Task 模式(点击切回 Chat):可读写工作区文件、执行命令'
                : 'Chat 模式(点击切到 Task):只对话与联网,不接触本机'
            }
          >
            {mode.value === 'task' ? <IconTerminal size={13} /> : <IconChat size={13} />}
          </button>
        )}
        {children}
      </div>
      <div className="toolbar-actions">
        {leadingSlot}
        {model && (
          <button
            type="button"
            className="composer-model"
            onClick={model.onOpen}
            disabled={disabled}
            title={`切换本会话使用的模型（${model.full}${model.ready ? '' : '，未就绪'}）`}
          >
            <span className={`stat-dot ${model.ready ? 'ok' : 'warn'}`} />
            <span className="model-name">{model.name}</span>
            <IconChevronDown size={12} />
          </button>
        )}
        {sending && onStop ? (
          <button type="button" className="stop-btn" onClick={onStop} title="停止">
            <IconStop size={14} />
          </button>
        ) : (
          <button className="send" onClick={onSend} disabled={!canSend} title="发送">
            <IconSend size={18} />
          </button>
        )}
      </div>
    </div>
  );
}
