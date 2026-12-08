//! 会话决策状态:初始待处理 + 最近摘要,订阅 `session-decision-{id}` 事件,
//! 并封装提交/自动决策/取消动作。只在 ChatPage 订阅一次,避免重复监听。
//!
//! 边界:决策严格属于会话,卡片与摘要还按分支隔离。
//! 初始加载、事件回调与动作回写都按会话/分支再校验一次;
//! 切会话/切分支后旧通道的迟到事件只能被丢弃,不能污染当前视图。

import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import type {
  DecisionAnswer,
  DecisionRecord,
  DecisionRequest,
  DecisionSubmitResult,
} from '../../lib/ipc/decision';
import {
  decisionAuto,
  decisionCancel,
  decisionGetPolicy,
  decisionPending,
  decisionRecent,
  decisionSetPolicy,
  decisionSubmit,
  onDecisionEvent,
} from '../../lib/ipc/decision';

export interface DecisionState {
  pending: DecisionRequest[];
  recent: DecisionRecord[];
  loading: boolean;
  error: string | null;
  /** 当前会话实际处于自动决策(会话覆盖或全局默认),用于提供「恢复询问」入口。 */
  sessionAuto: boolean;
  submit: (decisionId: string, answers: DecisionAnswer[], note: string) => Promise<DecisionSubmitResult>;
  auto: (decisionId: string | null, scope: 'task' | 'session') => Promise<DecisionSubmitResult>;
  cancel: (decisionId: string) => Promise<void>;
  /** 把本会话恢复为询问(覆盖全局 auto,仅当前会话生效)。 */
  restoreAsk: () => Promise<void>;
  refresh: () => Promise<void>;
}

const ERROR_TEXT = (e: unknown) => (e instanceof Error ? e.message : String(e));

export function useDecisionState(
  sessionId: string | undefined,
  branchId: string = 'main',
): DecisionState {
  const [pending, setPending] = useState<DecisionRequest[]>([]);
  const [recent, setRecent] = useState<DecisionRecord[]>([]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [sessionAuto, setSessionAuto] = useState(false);
  /** 当前会话 id 的实时快照:切会话后,旧会话的在途请求与事件都不能再写入。 */
  const sidRef = useRef(sessionId);
  /** 当前分支快照:决策卡/摘要只展示本分支。 */
  const branchRef = useRef(branchId);
  const inBranch = useCallback(
    (rec: { branch_id?: string | null }) => (rec.branch_id ?? 'main') === branchId,
    [branchId],
  );

  const refresh = useCallback(async () => {
    if (!sessionId) {
      setPending([]);
      setRecent([]);
      setSessionAuto(false);
      return;
    }
    const sid = sessionId;
    const [p, r, policy] = await Promise.all([
      decisionPending(sid, branchId),
      decisionRecent(sid, 3, branchId),
      decisionGetPolicy(sid).catch(() => null),
    ]);
    // 已切会话/切分支:本轮结果作废,避免把上一视图的卡片写进新视图。
    if (sidRef.current !== sid || branchRef.current !== branchId) return;
    setPending(p.filter((req) => req.session_id === sid && inBranch(req)));
    setRecent(r.filter((rec) => rec.session_id === sid && inBranch(rec)));
    if (policy) {
      setSessionAuto(policy.session === 'auto' || (policy.session === null && policy.global === 'auto'));
    }
  }, [sessionId, branchId, inBranch]);

  useEffect(() => {
    sidRef.current = sessionId;
    branchRef.current = branchId;
    // 切会话/切分支先清空:上一视图的卡片/摘要不得在任何一帧里出现。
    setPending([]);
    setRecent([]);
    setError(null);
    setSessionAuto(false);
    if (!sessionId) return;
    const sid = sessionId;
    const branch = branchId;
    /** 本代订阅专属标记:切走后旧的监听即使还没解除,也不能再写状态。 */
    let disposed = false;
    setLoading(true);
    void refresh()
      .catch((e) => {
        if (!disposed && sidRef.current === sid && branchRef.current === branch) {
          setError(`加载待处理决策失败:${ERROR_TEXT(e)}`);
        }
      })
      .finally(() => {
        if (!disposed) setLoading(false);
      });
    // 事件是唯一实时来源:待决策出现/解决都从同一 decision_id 更新,不重复追加消息。
    const un = onDecisionEvent(sid, (payload) => {
      if (disposed || sidRef.current !== sid || branchRef.current !== branch) return;
      const request = payload.request;
      // 旧通道的迟到事件、其他分支的事件都不能污染当前视图。
      if (request && (request.session_id !== sid || !inBranch(request))) return;
      if (payload.kind === 'pending' && request) {
        setPending((prev) =>
          prev.some((p) => p.decision_id === request.decision_id) ? prev : [...prev, request],
        );
        return;
      }
      if (payload.kind === 'resolved') {
        if (payload.record && (payload.record.session_id !== sid || !inBranch(payload.record))) {
          return;
        }
        const id = request?.decision_id ?? payload.record?.decision_id;
        if (id) setPending((prev) => prev.filter((p) => p.decision_id !== id));
        if (payload.record) {
          const record = payload.record;
          setRecent((prev) =>
            [record, ...prev.filter((r) => r.decision_id !== record.decision_id)].slice(0, 3),
          );
        }
      }
    });
    return () => {
      disposed = true;
      void un.then((f) => f()).catch(() => {});
    };
  }, [sessionId, branchId, refresh, inBranch]);

  const submit = useCallback(
    async (decisionId: string, answers: DecisionAnswer[], note: string) => {
      const sid = sessionId;
      setError(null);
      try {
        const result = await decisionSubmit(decisionId, answers, note, sid);
        if (sidRef.current === sid) {
          setPending((prev) => prev.filter((p) => p.decision_id !== decisionId));
        }
        void refresh().catch(() => {});
        return result;
      } catch (e) {
        if (sidRef.current === sid) setError(`提交决策失败:${ERROR_TEXT(e)}`);
        throw e;
      }
    },
    [sessionId, refresh],
  );

  const auto = useCallback(
    async (decisionId: string | null, scope: 'task' | 'session') => {
      if (!sessionId) throw new Error('会话不存在');
      const sid = sessionId;
      setError(null);
      try {
        const result = await decisionAuto(sid, decisionId, scope);
        if (decisionId && sidRef.current === sid) {
          setPending((prev) => prev.filter((p) => p.decision_id !== decisionId));
        }
        void refresh().catch(() => {});
        return result;
      } catch (e) {
        if (sidRef.current === sid) setError(`设置自动决策失败:${ERROR_TEXT(e)}`);
        throw e;
      }
    },
    [sessionId, refresh],
  );

  const cancel = useCallback(
    async (decisionId: string) => {
      const sid = sessionId;
      setError(null);
      try {
        await decisionCancel(decisionId, sid);
        if (sidRef.current === sid) {
          setPending((prev) => prev.filter((p) => p.decision_id !== decisionId));
        }
        void refresh().catch(() => {});
      } catch (e) {
        if (sidRef.current === sid) setError(`取消决策失败:${ERROR_TEXT(e)}`);
        throw e;
      }
    },
    [sessionId, refresh],
  );

  const restoreAsk = useCallback(async () => {
    if (!sessionId) return;
    setError(null);
    try {
      // smart + sessionId = 删除该会话覆盖,恢复为「询问」。
      await decisionSetPolicy('smart', sessionId);
      await refresh();
    } catch (e) {
      setError(`恢复询问失败:${ERROR_TEXT(e)}`);
      throw e;
    }
  }, [sessionId, refresh]);

  // 渲染层再兜底一次:即便上游状态因任何原因滞后,也只展示属于本会话本分支的决策。
  const visiblePending = useMemo(
    () =>
      sessionId
        ? pending.filter((p) => p.session_id === sessionId && (p.branch_id ?? 'main') === branchId)
        : [],
    [pending, sessionId, branchId],
  );
  const visibleRecent = useMemo(
    () =>
      sessionId
        ? recent.filter((r) => r.session_id === sessionId && (r.branch_id ?? 'main') === branchId)
        : [],
    [recent, sessionId, branchId],
  );

  return {
    pending: visiblePending,
    recent: visibleRecent,
    loading,
    error,
    sessionAuto,
    submit,
    auto,
    cancel,
    restoreAsk,
    refresh,
  };
}
