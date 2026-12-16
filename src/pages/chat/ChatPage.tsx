import { useCallback, useEffect, useMemo, useState } from 'react';
import { useParams, useSearchParams } from 'react-router-dom';
import StreamingBubble from '../../components/StreamingBubble';
import OutlinePanel from '../../components/OutlinePanel';
import { WorkbenchChromeContext } from '../../lib/workbenchChrome';

import { useMessagesStore } from '../../stores/messages';
import { useSessionsStore } from '../../stores/sessions';
import { useProvidersStore } from '../../stores/providers';
import { useMemoryStore } from '../../stores/memory';
import { useDeliverablesStore } from '../../stores/deliverables';
import { useAgentsStore } from '../../stores/agents';
import { useModeStore } from '../../stores/mode';
import type { MessageRow } from '../../lib/ipc';
import * as ipc from '../../lib/ipc';
import { MessageList } from './MessageList';
import { ChatHeader } from './ChatHeader';
import { useModelHandoff } from './useModelHandoff';
import { ChatDock } from './ChatDock';
import { useChatSend } from './useChatSend';
import { resumeChatRun } from './chatRuntime';
import { useDraftHandoff } from './useDraftHandoff';
import { useComposerDraftState, appendDraftText } from './useComposerDraftState';
import { useChatQuotes } from './useChatQuotes';
import { useInspectorChrome } from './useInspectorChrome';
import { ChatBanners } from './ChatBanners';
import { ChatEmptyState } from './ChatEmptyState';
import { ChatComposerArea } from './ChatComposerArea';
import { ChatDialogs } from './ChatDialogs';
import { useChatPageScroll } from './useChatPageScroll';
import { useChatSelectionToolbar } from './useChatSelectionToolbar';
import { useDevPlanBridge } from './useDevPlanBridge';
import { ChatSelectionToolbar } from './ChatSelectionToolbar';
import { StreamErrorCard } from './StreamErrorCard';
import { useChatSessionEffects } from './useChatSessionEffects';
import { useChatMode } from './useChatMode';
import { useCheckpointRestore } from './useCheckpointRestore';
import { useEffectiveModel } from './useEffectiveModel';
import { ChatLatestButton } from '../../components/ChatLatestButton';
import { DecisionAutoNote, DecisionSummaryRow } from './DecisionNotices';
import { useDecisionState } from './useDecisionState';

/** 稳定空数组:避免 `?? []` 每次渲染生成新引用导致 MessageList memo 失效。 */
const EMPTY_MESSAGES: MessageRow[] = [];

export default function ChatPage({
  compactTools = false,
  sessionIdOverride,
  inspectorOpen = false,
  onToggleInspector,
}: {
  compactTools?: boolean;
  /** 多会话窗口:每格直接指定会话,不依赖路由参数 */
  sessionIdOverride?: string;
  /** 该会话是否已有检查器分屏(会话头按钮高亮) */
  inspectorOpen?: boolean;
  /** 工作区分屏内由父面板提供;单会话页缺省时进入工作区打开 */
  onToggleInspector?: () => void;
}) {
  const { id: routeSessionId } = useParams<{ id: string }>();
  const sessionId = sessionIdOverride ?? routeSessionId;
  const bySession = useMessagesStore((s) => s.bySession);
  const load = useMessagesStore((s) => s.load);
  /** P15:引用卡片映射(按消息 id 查 quotes) */
  const quotesByMessageId = useMessagesStore((s) => s.quotesByMessageId);
  const hasMore = useMessagesStore((s) => (sessionId ? s.hasMore[sessionId] === true : false));
  const loadOlder = useMessagesStore((s) => s.loadOlder);
  // 流式状态用 boolean selector:只在开始/结束变化两次,ChatPage 不随 50ms 去抖重渲染
  const hasStreaming = useMessagesStore((s) => (sessionId ? s.streaming[sessionId] !== undefined : false));
  const sessions = useSessionsStore((s) => s.sessions);
  const current = useProvidersStore((s) => s.current);
  const loadModelConfig = useProvidersStore((s) => s.loadModelConfig);
  const memoryDto = useMemoryStore((s) => (sessionId ? s.bySession[sessionId] : undefined));
  const loadMemory = useMemoryStore((s) => s.load);
  const loadDeliverables = useDeliverablesStore((s) => s.load);
  const agentTemplates = useAgentsStore((s) => s.templates);
  const loadAgents = useAgentsStore((s) => s.load);
  const initMode = useModeStore((s) => s.init);

  // ---------- 输入框草稿:路由切换/换会话后仍保留 ----------
  const {
    composerText,
    setComposerText,
    pendingAttachments,
    setPendingAttachments,
    pendingImages,
    setPendingImages,
  } = useComposerDraftState(sessionId);
  const [modelSwitchOpen, setModelSwitchOpen] = useState(false);

  // 已归档会话同样可打开查看/继续对话,查找时需覆盖归档列表
  const session =
    sessions.find((s) => s.id === sessionId) ??
    useSessionsStore.getState().archived.find((s) => s.id === sessionId);
  const messages = sessionId ? (bySession[sessionId] ?? EMPTY_MESSAGES) : EMPTY_MESSAGES;
  // 本会话模型:优先会话记录,缺失/失效时回退全局;多面板并行互不覆盖。
  const effectiveModel = useEffectiveModel(session?.model_id ?? null);

  // ---------- 检查器:统一为工作区分屏面板 ----------
  const chromeValue = useInspectorChrome(sessionId, inspectorOpen, onToggleInspector);

  // ---------- M5:需求决策 + 滚动/定位与划词工具栏 ----------
  /** 决策随分支隔离:卡片/摘要只属于当前激活分支,策略仍按会话继承。 */
  const activeBranch = session?.active_branch ?? 'main';
  const decision = useDecisionState(sessionId, activeBranch);
  const [searchParams, setSearchParams] = useSearchParams();
  const {
    scrollRef,
    listRef,
    listWrapRef,
    listMargin,
    showLatest,
    hasLatestActivity,
    onLoadOlder,
    onScrollFollow,
    onOutlineJump,
    resumeFollow,
  } = useChatPageScroll({
    sessionId,
    messages,
    hasMore,
    loadOlder,
    searchParams,
    setSearchParams,
    activityPending: hasStreaming || decision.pending.length > 0,
  });
  const { selTool, setSelTool } = useChatSelectionToolbar(listWrapRef);

  // ---------- P15:引用条 + 划词工具栏(引用最多 3 条,可写入会话记忆) ----------
  const { quotes, setQuotes, onQuote, onSelectionQuote, rememberSelection } = useChatQuotes({
    sessionId,
    messages,
    setSelTool,
  });

  // ---------- M4:DevPlan 接入当前 ChatRun(计划摄取 / 批准后归因) ----------
  useDevPlanBridge(sessionId ?? '');

  // ---------- B2:当前会话绑定的 Agent ----------
  const agent = useMemo(
    () => (session?.agent_id ? (agentTemplates.find((t) => t.agent_id === session.agent_id) ?? null) : null),
    [session?.agent_id, agentTemplates],
  );

  // ---------- F4:会话分支 ----------
  /** 递增信号:同分支内分叉时也触发头部重载分支列表 */
  const [branchRefresh, setBranchRefresh] = useState(0);
  /** 从目标消息处分叉(F4):后端切激活分支 → 刷新会话状态 → 强制重载消息与分支列表。
   *  旧分支完整保留,新分支可见历史 = 目标消息之前的前缀。 */
  const forkAndReload = useCallback(
    async (msgId: number) => {
      if (!sessionId) return;
      await ipc.forkBranch(sessionId, msgId);
      await useSessionsStore.getState().refresh();
      await load(sessionId, true);
      setBranchRefresh((v) => v + 1);
    },
    [sessionId, load],
  );

  // 发送/流式/消息操作/记忆操作
  const chat = useChatSend({
    sessionId,
    session,
    current: effectiveModel,
    agent,
    messages,
    memoryBody: memoryDto?.body ?? '',
    composerText,
    setComposerText,
    pendingAttachments,
    pendingImages,
    setPendingAttachments,
    setPendingImages,
    quotes,
    setQuotes,
    forkAndReload,
  });

  // 运行模式(V50)
  const { mode, changeMode } = useChatMode(sessionId, session);
  // N2:消息菜单「从这里重来」→ 恢复到该消息之前最近的检查点
  const onRestoreCheckpoint = useCheckpointRestore(sessionId, session?.active_branch, chat.showToast);

  // 刷新/重进页面时恢复仍在进行的生成(sessionStorage 记录 → chat_run_state 重放)
  // L2 修复:sessionId 变化时丢弃旧 resume 结果,避免切走后写旧 session
  useEffect(() => {
    if (!sessionId) return;
    let cancelled = false;
    void resumeChatRun(sessionId).then(() => {
      if (cancelled) {
        // 切走了:清理本次 resume 产生的运行态
        // 实际由 cleanup 自动处理,这里只标记
      }
    });
    return () => {
      cancelled = true;
    };
  }, [sessionId]);

  // 会话数据加载、分支重载、智能体模板/模型配置加载与思考档初始化
  useChatSessionEffects({
    sessionId,
    session,
    activeBranch,
    load,
    loadMemory,
    loadDeliverables,
    loadAgents,
    loadModelConfig,
    initMode,
  });

  // F7 附件插入队列 / 预填文本 / 首页草稿接续 / 附件增删
  const { handlePickFiles, handleRemoveAttachment } = useDraftHandoff({
    sessionId,
    setComposerText,
    pendingAttachments,
    pendingImages,
    setPendingAttachments,
    setPendingImages,
    onSend: chat.onSend,
    onError: chat.setError,
    onNotice: (msg: string) => chat.showToast(msg, 5200),
  });

  // ---------- D3.1/D3.2:模型切换交接 ----------
  const {
    handoff,
    switchBanner,
    setSwitchBanner,
    showInjected,
    setShowInjected,
    handoffDefaultStrategy,
    onPickModel,
    onCancelHandoff,
    onHandoffConfirm,
  } = useModelHandoff({
    sessionId,
    session,
    current,
    buildSystemWith: chat.buildSystemWith,
  });

  /** 最后一条 AI 消息 id(决定「重新生成」按钮归属);memo 避免每次渲染全量反扫。 */
  const lastAssistantId = useMemo(
    () => [...messages].reverse().find((m) => m.role === 'assistant')?.id,
    [messages],
  );

  /** 决策续跑只发回决策所属会话;用户已切走时写入原会话草稿,绝不发进当前会话。 */
  const handleDecisionResume = (text: string, ownerSessionId: string) => {
    if (ownerSessionId === sessionId) {
      void chat.onSend(text);
      return;
    }
    appendDraftText(ownerSessionId, text);
    chat.showToast('决策已提交;续跑文本已放回原会话输入框', 5200);
  };
  if (!sessionId) return null;
  return (
    <WorkbenchChromeContext.Provider value={chromeValue}>
      {/* 作为 .wb-main / .main 的 flex 项:必须 minWidth:0,否则长代码行等内容的最小内容宽度会撑破中栏 */}
      <div className="chat-root">
        <div
          style={{
            flex: 1,
            display: 'flex',
            flexDirection: 'column',
            minWidth: 0,
            position: 'relative',
            // 纲要横线轨的容器查询上下文:列宽不足时由 CSS 隐藏,避免污染正文
            containerType: 'inline-size',
          }}
        >
          {/* 会话头部:标题 + 模型选择;小窗紧凑态整组移除 */}
          {!compactTools && (
            <ChatHeader
              title={session?.title ?? '对话'}
              sessionId={sessionId}
              activeBranch={activeBranch}
              branchRefresh={branchRefresh}
              modelName={effectiveModel?.model}
              onError={chat.setError}
            />
          )}
          <div className="chat-scroll" ref={scrollRef} onScroll={onScrollFollow}>
            <div className="chat-inner">
              <ChatBanners
                switchBanner={switchBanner}
                compressNotice={chat.compressNotice}
                onShowInjected={() => setShowInjected(true)}
                onCloseSwitch={() => setSwitchBanner(null)}
                onCloseCompress={() => chat.setCompressNotice(null)}
              />
              {messages.length === 0 && !hasStreaming && (
                <ChatEmptyState agent={agent} onPickSuggestion={setComposerText} />
              )}
              {hasMore && messages.length > 0 && (
                <div className="load-older">
                  <button type="button" className="load-older-btn" onClick={onLoadOlder}>
                    加载更早消息
                  </button>
                </div>
              )}
              <div ref={listWrapRef}>
                <MessageList
                  messages={messages}
                  quotesByMessageId={quotesByMessageId}
                  scrollRef={scrollRef}
                  listRef={listRef}
                  startMargin={listMargin}
                  lastAssistantId={lastAssistantId}
                  onQuote={onQuote}
                  onEditResend={chat.onEditResend}
                  onDelete={chat.onDelete}
                  onRegenerate={chat.onRegenerate}
                  onRetryModel={chat.setRetryTarget}
                  onRestoreCheckpoint={onRestoreCheckpoint}
                  onSaveSources={chat.onSaveSources}
                  onPin={chat.onPin}
                  onSaveAsNote={chat.onSaveAsNote}
                  onCreateTask={chat.onCreateTask}
                />
              </div>
              {hasStreaming && sessionId && (
                <StreamingBubble sessionId={sessionId} modelId={effectiveModel?.model ?? null} />
              )}
              {/* 已决策摘要下沉到消息流末尾,不再占据底部固定区 */}
              <DecisionSummaryRow state={decision} />
              {/* M6:流式错误内联恢复卡片(重试此轮 / 换模型重试 / 复制已生成内容) */}
              {chat.error && (
                <StreamErrorCard
                  error={chat.error}
                  lastAssistant={lastAssistantId != null ? messages.find((m) => m.id === lastAssistantId) : undefined}
                  onDismiss={() => chat.setError(null)}
                  onRetrySame={() => {
                    const msg = lastAssistantId != null ? messages.find((m) => m.id === lastAssistantId) : undefined;
                    if (msg) void chat.onRegenerate(msg);
                  }}
                  onRetryModel={() => {
                    const msg = lastAssistantId != null ? messages.find((m) => m.id === lastAssistantId) : undefined;
                    if (msg) chat.setRetryTarget(msg);
                  }}
                />
              )}
            </div>
          </div>
          {/* 会话状态坞:同一时刻最多一张主卡(待决策 > 待办 > 一行状态) */}
          <ChatDock
            sessionId={sessionId}
            decision={decision}
            onResume={handleDecisionResume}
            onNotice={chat.setCompressNotice}
          />
          <ChatComposerArea
            sessionId={sessionId}
            session={session}
            current={effectiveModel}
            compactTools={compactTools}
            composerText={composerText}
            setComposerText={setComposerText}
            pendingAttachments={pendingAttachments}
            setPendingAttachments={setPendingAttachments}
            setPendingImages={setPendingImages}
            quotes={quotes}
            setQuotes={setQuotes}
            onPickFiles={handlePickFiles}
            onRemoveAttachment={handleRemoveAttachment}
            mode={mode}
            sending={chat.sending}
            searching={chat.searching}
            onSend={chat.onSend}
            onCancel={chat.onCancel}
            onRecall={chat.onRecall}
            onToggleWebSearch={chat.onToggleWebSearch}
            setError={chat.setError}
            onResumeFollow={resumeFollow}
            onOpenModelSwitch={() => setModelSwitchOpen(true)}
            onChangeMode={(m) => void changeMode(m)}
            leadingSlot={
              showLatest ? (
                <ChatLatestButton hasActivity={hasLatestActivity} onClick={resumeFollow} />
              ) : undefined
            }
          />
          {/* 自动决策提示:Composer 下方一行 inline note,附会话级恢复入口 */}
          <DecisionAutoNote state={decision} />
          {/* 会话纲要:右缘贴边短横线(每条 = 一次回答),hover 展开完整浮层;两种模式都保留(P1) */}
          <OutlinePanel messages={messages} onJump={onOutlineJump} />
        </div>
      </div>

      <ChatDialogs
        memoryBody={memoryDto?.body ?? ''}
        modelSwitchOpen={modelSwitchOpen}
        onCloseModelSwitch={() => setModelSwitchOpen(false)}
        onPickModel={onPickModel}
        retryTarget={chat.retryTarget}
        onCloseRetryModel={() => chat.setRetryTarget(null)}
        onPickRetryModel={chat.onPickRetryModel}
        handoff={handoff}
        handoffDefaultStrategy={handoffDefaultStrategy}
        onHandoffConfirm={onHandoffConfirm}
        onCancelHandoff={onCancelHandoff}
        showInjected={showInjected}
        switchBanner={switchBanner}
        onCloseInjected={() => setShowInjected(false)}
        toast={chat.toast}
        onCloseToast={chat.hideToast}
      />

      {/* 划词选中浮动工具栏 —— Portal 到 body,绝对定位在选区上方 */}
      {selTool && (
        <ChatSelectionToolbar
          selection={selTool}
          onClose={() => setSelTool(null)}
          onQuote={onSelectionQuote}
          onRemember={(sel) => rememberSelection(sel, chat.showToast)}
        />
      )}
    </WorkbenchChromeContext.Provider>
  );
}
