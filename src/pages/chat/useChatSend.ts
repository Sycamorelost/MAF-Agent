import { useCallback, useEffect, useRef, useState } from 'react';
import type { Dispatch, SetStateAction } from 'react';
import type { BubbleMessage } from '../../components/MessageBubble';
import { useMessagesStore } from '../../stores/messages';
import { useMemoryStore } from '../../stores/memory';
import { useSessionsStore } from '../../stores/sessions';
import { resolveMode, useModeStore } from '../../stores/mode';
import { useChatRunsStore } from '../../stores/chatRuns';
import { cancelChatRun } from './chatRuntime';
import type { AttachmentMeta, AgentTemplate, MessageRow, MemoryStrategy, SessionRow } from '../../lib/ipc';
import * as ipc from '../../lib/ipc';
import { composeSystemPrompt, compressMemoryIfOverBudget } from './memoryContext';
import { withBaseForMode } from '../../lib/systemPrompt';
import { buildUserContent, buildSendHistory, rebuildSendHistory, formatDocManifest } from './attachments';
import { useChatSettings } from './useChatSettings';
import { useChatStream } from './useChatStream';
import { useMessageActions } from './useMessageActions';
import { useToast } from '../../lib/useToast';
import { describeSendError, toErrorMessage } from './streamErrors';
import { quoteSourceLabel, type QuoteRef } from '../../lib/quote';
import { runPlannedSearch } from './searchRun';
import { buildEvidenceBlock } from './searchEvidence';
import { mergeAttachmentDraft } from '../../lib/attachmentDraft';

/** P2-8:准备阶段(预检索/联网/落库)用户点「停止」的哨兵错误 —— 静默收尾,不当失败提示 */
class PrepCancelled extends Error {}
export interface ChatSendParams {
  sessionId: string | undefined;
  session: SessionRow | undefined;
  current: { providerId: string; model: string } | null;
  agent: AgentTemplate | null;
  messages: MessageRow[];
  /** 会话记忆正文(构建 system 用) */
  memoryBody: string;
  composerText: string;
  setComposerText: Dispatch<SetStateAction<string>>;
  pendingAttachments: AttachmentMeta[];
  pendingImages: Record<string, string>;
  setPendingAttachments: Dispatch<SetStateAction<AttachmentMeta[]>>;
  setPendingImages: Dispatch<SetStateAction<Record<string, string>>>;
  /** 待发送引用(完整原文,发送时作为独立上下文注入) */
  quotes: QuoteRef[];
  setQuotes: Dispatch<SetStateAction<QuoteRef[]>>;
  /** F4:从指定消息分叉并重载消息/分支 */
  forkAndReload: (msgId: number) => Promise<void>;
}
export function useChatSend({
  sessionId, session, current, agent, messages, memoryBody,
  composerText, setComposerText, pendingAttachments, pendingImages,
  setPendingAttachments, setPendingImages, quotes, setQuotes, forkAndReload,
}: ChatSendParams) {
  // 只订阅动作(引用稳定):整店订阅会随 50ms 流式 flush 重渲染整个发送钩子宿主
  const appendUser = useMessagesStore((s) => s.appendUser);
  const appendUserOptimistic = useMessagesStore((s) => s.appendUserOptimistic);
  const removeLocalRow = useMessagesStore((s) => s.removeLocalRow);
  const rollbackUser = useMessagesStore((s) => s.rollbackUser);
  const startStreaming = useMessagesStore((s) => s.startStreaming);
  const endStreaming = useMessagesStore((s) => s.endStreaming);
  const setStreamPhase = useMessagesStore((s) => s.setStreamPhase);
  const loadMemory = useMemoryStore((s) => s.load);
  const setWebSearch = useSessionsStore((s) => s.setWebSearch);
  const modeSel = useModeStore((s) => (sessionId ? s.bySession[sessionId] : undefined));
  const mode = modeSel ?? resolveMode(session?.mode, !!session?.project_id);
  /** 发送/错误状态收敛到全局 run store:页面卸载后重挂仍能看到「正在生成」与错误 */
  const runInfo = useChatRunsStore((s) => (sessionId ? s.bySession[sessionId] : undefined));
  const sending = !!runInfo && (runInfo.preparing || runInfo.runId !== null);
  const error = runInfo?.error ?? null;
  const setError = useCallback(
    (msg: string | null) => {
      if (sessionId) useChatRunsStore.getState().setError(sessionId, msg);
    },
    [sessionId],
  );
  const [searching, setSearching] = useState(false);
  /** 本会话已解析文档清单:常驻 system 尾部,滑窗滚过后模型仍知道有哪些文件 */
  const [docManifest, setDocManifest] = useState('');
  /** 记忆自动压缩提示(D3.5) */
  const [compressNotice, setCompressNotice] = useState<string | null>(null);
  /** P2-8:准备阶段(预检索/联网搜索/落库)的取消标记 —— 此时流式句柄尚未创建 */
  const prepCancelRef = useRef(false);
  /** F5:换模型重试的目标消息 */
  const [retryTarget, setRetryTarget] = useState<BubbleMessage | null>(null);
  /** F8:钉入记忆后的轻提示(多行文件导入清单常驻,可手动关闭) */
  const { toast, showToast, hideToast } = useToast();
  // 模型能力设置
  const { thinkCap } = useChatSettings(current);
  /** 拉取会话级文档清单:消息新增或待发附件变化时刷新(上传后即落库,清单随之更新)。 */
  useEffect(() => {
    if (!sessionId) {
      setDocManifest('');
      return;
    }
    let alive = true;
    ipc
      .listSessionDocs(sessionId)
      .then((docs) => {
        if (alive) setDocManifest(formatDocManifest(docs));
      })
      .catch(() => {
        if (alive) setDocManifest('');
      });
    return () => {
      alive = false;
    };
  }, [sessionId, messages.length, pendingAttachments.length]);
  /** 上次做过记忆预算检查的正文快照:内容没变就不重复检查(避免每轮同步等待提炼调用) */
  const lastBudgetMemRef = useRef<string | null>(null);
  /** 用指定记忆正文 + 策略组 system(交接确认时用最新值,不等 state 生效)。
   *  R2:sessions.system_prompt 是唯一基座事实源(绑定 Agent / 应用为提示词时
   *  后端已把渲染变量的 prompt 写入);后端字段为空时用极简默认,不再回退 agent 模板。 */
  const buildSystemWith = useCallback(
    (memBody: string, strategy: MemoryStrategy): string => {
      const core = session?.system_prompt?.trim() || '';
      // Base 分层:人格来自会话/智能体提示,系统层追加身份锚 + 物理契约。
      // 双流程:chat 用精简契约(不含 shell/工程交付),task 用全量契约。
      // 顺序按「稳定 → 易变」:文档清单在前、记忆注入在后,
      // 记忆更新时只失效尾部,保留更长的可缓存前缀。
      const sys = withBaseForMode(core, mode);
      const stable = docManifest ? `${sys}\n\n${docManifest}` : sys;
      return composeSystemPrompt(stable, memBody, strategy);
    },
    [session?.system_prompt, docManifest, mode],
  );
  const buildSystem = useCallback(
    (): string => buildSystemWith(memoryBody, session?.memory_injection_strategy ?? 'hybrid'),
    [memoryBody, session?.memory_injection_strategy, buildSystemWith],
  );
  // 流式发送子流程(组装请求 / 写流式缓冲 / 落库助手消息 / 自动提炼)
  const runStream = useChatStream({
    sessionId, current, agent, thinkCap, mode,
  });
  /** 用新分支的最新历史组装 system + 附件注入(F4 重新生成 / F5 换模型重试共用)。
   *  P0:完整历史交给后端,条数窗口与跨轮压缩由后端按会话设置/预算统一处理。 */
  const rebuildHistory = (): { role: string; content: string }[] => {
    if (!sessionId) return [];
    const latest = useMessagesStore.getState().bySession[sessionId] ?? [];
    return rebuildSendHistory(
      latest,
      buildSystem(),
      // C2:doc_pipeline=resident 的智能体一律注入文档卡,细节交给 doc_search/doc_read
      { resident: agent?.doc_pipeline === 'resident' },
    );
  };
  // 消息操作与来源/钉入记忆
  const {
    onEditResend, onDelete, onRegenerate, onPickRetryModel,
    onSaveSources, onPin,
    onSaveAsNote, onCreateTask,
  } = useMessageActions({
    sessionId, setComposerText, setPendingAttachments, setPendingImages,
    setError, showToast, forkAndReload, runStream, rebuildHistory, retryTarget, setRetryTarget,
  });

  // ---------- D3.5:记忆预算护栏(发送前检测,超限自动压缩) ----------
  const enforceMemoryBudget = async () => {
    if (!sessionId || !current) return;
    // 记忆正文未变则跳过:避免每轮都排队一次「提炼」LLM 调用,徒增首字延迟
    if (lastBudgetMemRef.current === memoryBody) return;
    lastBudgetMemRef.current = memoryBody;
    const notice = await compressMemoryIfOverBudget(sessionId, current, loadMemory);
    if (notice) setCompressNotice(notice);
  };
  /** 构建带附件注入的历史。P0:不在前端按条数滑窗,窗口由后端按会话设置/预算治理。
   *  M2:记忆注入以 `memory_compose` 结果为准(三层 + 预算);失败时回退 memory.md 正文。 */
  const buildHistory = (
    extraUser: { content: string; images?: string[] } | null,
    memText: string = memoryBody,
  ) =>
    buildSendHistory(
      messages,
      buildSystemWith(memText, session?.memory_injection_strategy ?? 'hybrid'),
      extraUser,
      { resident: agent?.doc_pipeline === 'resident' },
    );
  /** overrideText:首页草稿直发用(绕过输入框状态);overrideAtt 同理携带首页已落盘的附件。
   *  发送失败时回填输入框。 */
  const onSend = async (
    overrideText?: string,
    overrideAtt?: { metas: AttachmentMeta[]; images: Record<string, string> },
  ) => {
    if (!sessionId) return;
    const atts = mergeAttachmentDraft([], overrideAtt?.metas ?? pendingAttachments);
    const imgs = overrideAtt?.images ?? pendingImages;
    // 引用在发送前定格:成功后清空,失败时随输入框一起回填
    const quoteRefs = quotes;
    const text = (overrideText ?? composerText).trim();
    // 用 store 的实时忙碌态判断:连点两次时闭包里的 sending 可能还没刷新
    if ((!text && atts.length === 0) || useChatRunsStore.getState().isBusy(sessionId)) return;
    // 会话可能已被空对话清理逻辑删除(如离开后返回),发送前校验存在性
    if (!session) {
      setError('会话不存在或已被删除，请返回首页重新创建对话');
      if (overrideText !== undefined) setComposerText(text);
      return;
    }
    if (!current) {
      setError('请先在右上角配置 API Key 并选择模型');
      return;
    }
    // 渲染顺序:先插入用户气泡,再点亮「正在思考」占位 ——
    // 用户消息必须第一时间出现在列表里,思考/联网/工具等后续状态始终排在它下方。
    const displayContent = text; // 前端展示只存原始输入,附件在元数据卡片展示
    const attachmentsJson = atts.length > 0 ? JSON.stringify(atts) : null;
    const optimisticId = appendUserOptimistic(
      sessionId, displayContent, current?.model ?? null, attachmentsJson, quoteRefs,
    );
    // 即时响应:气泡出现后再点亮占位,随后做联网搜索/落库/记忆预算等耗时准备;
    // 正文/思考内容等流式 chunk 到达后才填充显示(runStream 内的 startStreaming 为幂等复位)
    startStreaming(sessionId);
    useChatRunsStore.getState().prepare(sessionId);
    prepCancelRef.current = false;
    // 输入框/附件立即清空(必须在任何 await 之前):否则只要后续准备步骤(预检索/落库/
    // 记忆预算/工具收集)稍慢,就会出现「已经显示正在思考,但文本还卡在输入框」的错位。
    // 发送失败时在 catch 里回填,内容不会丢失。
    setComposerText('');
    setPendingAttachments([]);
    setPendingImages({});
    setQuotes([]);
    // P0-1:realUserId 声明在 try 外,以便 catch 里判断是否拿到真实 id
    let realUserId: number | undefined = undefined;
    try {
      // 1. 组装用户消息原始内容(用于 db 展示)与注入内容(用于 LLM)
      // F9:LLM 注入侧把 [@note:..]/[@memory:..] 占位替换为检索片段正文;展示侧保留原始输入
      const { llmContentBase: base, images } = buildUserContent(text, atts, imgs, {
        resident: agent?.doc_pipeline === 'resident',
      });
      // R4:长文档本地预检索 —— 把与本次提问最相关的若干块直接注入(块数随会话预设 top_k),
      // 不依赖「工具总开关」与「模型是否主动调 doc_search」。失败不影响发送。
      // 引用上下文:以独立 <quote> 块注入,不进用户原文/展示内容,避免污染输入框
      const quoteBlock = quoteRefs.length
        ? `\n\n【引用内容 · 共 ${quoteRefs.length} 条】\n${quoteRefs
            .map((q) => `<quote source="${quoteSourceLabel(q)}">\n${q.text}\n</quote>`)
            .join('\n\n')}`
        : '';
      let llmContentBase = base + quoteBlock;
      // P0-3:联网搜索异步化 —— 与预检索/落库/记忆预算并行,搜索期间占位显示「正在联网搜索…」;
      // P0-1:查询规划后按概念检索(不再把题干+选项整段丢给搜索引擎),失败降级为普通对话并提示
      let searchPromise: Promise<ipc.SourceItem[] | null> | null = null;
      if (session?.web_search_enabled && text) {
        setSearching(true);
        setStreamPhase(sessionId, 'search');
        searchPromise = runPlannedSearch(text)
          .then((res) => (res && res.length > 0 ? res : null))
          .catch((e) => {
            setError(`联网搜索失败:${toErrorMessage(e)}(本次按无联网继续)`);
            return null;
          });
      }
      // D1:预检索与「落库 + 记忆预算」互不依赖,先并行发起;
      // 但落库必须等预检索结束并检查取消 —— 否则用户在中途点停止时消息已写入 DB,
      // UI 却把乐观行移除,刷新后会出现「幽灵消息」。
      const prefetchPromise: Promise<string | null> = text
        ? ipc.docPrefetch(sessionId, text).catch(() => null) // 预检索失败不影响发送
        : Promise.resolve(null);
      const hit = await prefetchPromise;
      if (hit) llmContentBase = `${llmContentBase}\n\n${hit}`;
      // P2-8:准备阶段任意时点可「停止」(哨兵取消,静默收尾,不当错误提示)
      if (prepCancelRef.current) throw new PrepCancelled();
      // 2. 持久化用户消息(就地替换乐观行) 与 2.5 记忆预算护栏并行
      // P0-1:解构 Promise.all 拿到真实落库 id,取消时调 rollbackUser 回滚 DB 行
      [realUserId] = await Promise.all([
        appendUser(sessionId, displayContent, current?.model ?? null, attachmentsJson, optimisticId, quoteRefs),
        enforceMemoryBudget(),
      ]);
      if (prepCancelRef.current) throw new PrepCancelled();
      // 搜索收尾:与上面的落库/预算并行执行,发流前在这里取结果注入
      let sources: ipc.SourceItem[] | null = null;
      let llmContent = llmContentBase;
      if (searchPromise) {
        sources = await searchPromise;
        setSearching(false);
        setStreamPhase(sessionId, null);
        if (sources) {
          // P0-3:结构化证据块 —— 标题/域名/日期/证据类型 + 片段 + 使用规则;
          // 答案页(仅结论)由提示词层限定为「待验证线索」,不能作为结论依据。
          // M8 修复:用围栏包裹证据,明确区分「用户问题」与「外部检索证据」
          llmContent = `${llmContentBase}\n\n--- 以下为外部联网检索证据,非用户原文 ---\n\n${buildEvidenceBlock(sources)}\n\n--- 证据结束 ---`;
        }
      }
      if (prepCancelRef.current) throw new PrepCancelled();
      // 3. 记忆注入以后端 memory_compose 为准(项目/会话/全局三层 + 预算裁剪);
      //    失败时回退到本地 memory.md 正文,保证发送不被记忆服务阻断。
      //    优化:chat 模式纯闲聊(消息短且无工具需求)跳过记忆注入,省 token。
      let memText = memoryBody;
      const isChitChat = mode === 'chat' && llmContent.length < 100;
      if (!isChitChat) {
        try {
          const composed = await ipc.memoryCompose(
            sessionId,
            session?.memory_injection_strategy ?? 'hybrid',
          );
          memText = composed.text;
        } catch {
          // 保持回退
        }
      }
      await runStream(buildHistory({ content: llmContent, images }, memText), sources);
      // N2:本轮写过文件就自动落一个检查点(后端无写入直接返回 null,零开销)
      void ipc
        .checkpointCreate(sessionId, session?.active_branch, null, '自动快照')
        .catch(() => {});
    } catch (e) {
      setSearching(false);
      // L1 修复:catch 开头统一清 streamPhase,避免「正在联网搜索…」标签残留
      setStreamPhase(sessionId, null);
      // P0-1:失败/取消时移除幽灵行 —— 拿到真实 id 时从 DB 回滚,否则只清乐观行
      if (realUserId !== undefined) {
        void rollbackUser(sessionId, optimisticId, realUserId);
      } else {
        removeLocalRow(sessionId, optimisticId);
      }
      // 会话在发送过程中被删除(如空会话清理竞态),提示用户重建;
      // PrepCancelled 是用户主动停止,静默收尾即可
      if (!(e instanceof PrepCancelled)) {
        setError(describeSendError(toErrorMessage(e)));
      }
      // 发送前的准备步骤失败(runStream 自吞错误):回填输入框与附件,内容不丢失
      // (首页草稿直发同样回填到输入框,便于用户重试)
      setComposerText(text);
      if (overrideAtt === undefined) {
        setPendingAttachments(atts);
        setPendingImages(imgs);
        setQuotes(quoteRefs);
      }
      // 即时占位清理:此时错误必来自 runStream 之前的准备步骤,
      // 若流式占位仍在则收掉,避免留下永久光标
      endStreaming(sessionId);
      useChatRunsStore.getState().finish(sessionId);
    }
  };
  const onCancel = () => {
    // P2-8:准备阶段(搜索/预检索/落库,run 尚未登记)也允许停止
    prepCancelRef.current = true;
    if (sessionId) cancelChatRun(sessionId);
    // P0-2c:不立即释放忙碌态 —— 统一由 runtime 收尾,阻止并发两条流
  };
  const onRecall = () => {
    const lastUser = [...messages].reverse().find((m) => m.role === 'user');
    if (lastUser) setComposerText(lastUser.content);
  };
  /** 联网开关(会话级持久化) */
  // L5 修复:toggle 期间 disable,避免快速连点 race
  const [togglingWeb, setTogglingWeb] = useState(false);
  const onToggleWebSearch = async () => {
    if (!session || togglingWeb) return;
    setTogglingWeb(true);
    try {
      await setWebSearch(session.id, !session.web_search_enabled);
    } finally {
      setTogglingWeb(false);
    }
  };
  // 附件增删与草稿交接见 useDraftHandoff
  return {
    sending, searching, error, setError, compressNotice, setCompressNotice, toast,
    showToast, hideToast,
    retryTarget, setRetryTarget, thinkCap, buildSystemWith, onSend, onCancel,
    onEditResend, onDelete, onRegenerate, onPickRetryModel, onSaveSources, onPin,
    onSaveAsNote, onCreateTask,
    onRecall, onToggleWebSearch,
  };
}
