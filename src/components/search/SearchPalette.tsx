/**
 * P16:弹出式搜索面板(从 Sidebar 拆出,控制单文件体积)。
 * 空查询时展示最近会话;输入后走后端多源检索(会话/消息/记忆/知识库/附件),
 * 方向键上下移动、Enter 打开,跳转规则与旧 GlobalSearch 保持一致。
 */

import { useEffect, useMemo, useState } from 'react';
import { useNavigate, useParams } from 'react-router-dom';

import { sessionPath } from '../../lib/workbench';
import { sessionOpenPath } from '../../lib/workspace/openSession';
import { useSessionsStore } from '../../stores/sessions';
import type { SessionRow } from '../../lib/ipc';
import { taskCreate } from '../../lib/ipc/task';
import { IconSearch, IconX } from '../icons';
import { useSearchAll } from './useSearchAll';
import SearchResultList, { buildSearchItems, type SearchItem } from './SearchResultList';

export interface SearchPaletteProps {
  query: string;
  onQuery: (v: string) => void;
  sessions: SessionRow[];
  onClose: () => void;
  inputRef: React.MutableRefObject<HTMLInputElement | null>;
}

export default function SearchPalette({
  query, onQuery, sessions, onClose, inputRef,
}: SearchPaletteProps) {
  const nav = useNavigate();
  const { id: routeSessionId } = useParams<{ id: string }>();
  const kw = query.trim();
  const { res, loading, error } = useSearchAll(query);
  const [activeIdx, setActiveIdx] = useState(0);

  // P1-4②:命令面板动作项(空查询时展示)。新建会话/记待办/跳转页面。
  const actions = useMemo(() => {
    const list: { id: string; label: string; hint: string; run: () => void }[] = [
      {
        id: 'new-session',
        label: '新建会话',
        hint: '在当前 workspace 创建新对话',
        run: () => {
          onClose();
          void useSessionsStore.getState().create('新会话', '').then((id) => {
            void nav(sessionOpenPath(id));
          });
        },
      },
      {
        id: 'new-task',
        label: '记待办',
        hint: '在当前会话下创建目标级任务',
        run: () => {
          onClose();
          const sid = routeSessionId || sessions[0]?.id;
          if (!sid) return;
          const title = window.prompt('待办标题:');
          if (!title?.trim()) return;
          void taskCreate(sid, title.trim(), '', 'normal').then(() => {
            void useSessionsStore.getState().refresh();
          });
        },
      },
      {
        id: 'go-tasks',
        label: '前往任务中心',
        hint: '打开任务计划面板',
        run: () => { onClose(); void nav('/tasks'); },
      },
      {
        id: 'go-notes',
        label: '前往记忆库',
        hint: '打开笔记与模板',
        run: () => { onClose(); void nav('/notes'); },
      },
    ];
    return list;
  }, [nav, onClose, routeSessionId, sessions]);

  const items = useMemo(() => (kw ? buildSearchItems(res) : []), [kw, res]);
  const recent = useMemo(() => sessions.slice(0, 20), [sessions]);

  // 关键词变化后回到第一项,避免沿用旧列表的下标
  useEffect(() => {
    setActiveIdx(0);
  }, [kw]);

  const handleBg = (e: React.MouseEvent) => {
    if (e.target === e.currentTarget) onClose();
  };

  const jump = (it: SearchItem) => {
    onClose();
    if (it.kind === 'note') {
      void nav(`/notes?id=${it.noteId}`);
      return;
    }
    if (it.kind === 'task') {
      // 任务中心按 id 锚定高亮:后端按 id 定位,前端 ?task= 参数由 TasksPage 读取
      void nav(`/tasks?task=${encodeURIComponent(it.taskId)}`);
      return;
    }
    if (it.kind === 'decision') {
      // 决策跳回对应会话(decision panel 会按 decision_id 定位到该 run)
      void nav(`${sessionOpenPath(it.sessionId)}?decision=${encodeURIComponent(it.decisionId)}`);
      return;
    }
    if (it.kind === 'deliverable') {
      // 产物跳回对应会话;若绑定了具体消息则锚定到该消息,否则只跳到会话
      const base = sessionOpenPath(it.sessionId);
      void nav(it.messageId ? `${base}?msg=${it.messageId}` : base);
      return;
    }
    if (it.kind === 'message' || it.kind === 'attachment') {
      // 命中消息可能属于非激活分支,先切换再跳转定位,否则目标不可见
      const sess = useSessionsStore.getState().sessions.find((s) => s.id === it.sessionId);
      if (it.branchId && sess && sess.active_branch !== it.branchId) {
        void useSessionsStore
          .getState()
          .setActiveBranch(it.sessionId, it.branchId)
          .catch(() => {});
      }
      void nav(`${sessionPath(it.sessionId)}?msg=${it.messageId}`);
      return;
    }
    void nav(sessionOpenPath(it.sessionId));
  };

  return (
    <div className="palette-mask" onMouseDown={handleBg}>
      <div className="palette-panel" role="dialog" aria-label="全局搜索">
        <div className="palette-head">
          <IconSearch size={15} />
          <input
            ref={inputRef}
            type="text"
            className="palette-input"
            placeholder="搜索会话、消息、记忆、知识库、附件…"
            value={query}
            onChange={(e) => onQuery(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === 'ArrowDown') {
                e.preventDefault();
                setActiveIdx((i) => Math.min(i + 1, items.length - 1));
              } else if (e.key === 'ArrowUp') {
                e.preventDefault();
                setActiveIdx((i) => Math.max(i - 1, 0));
              } else if (e.key === 'Enter' && items[activeIdx]) {
                e.preventDefault();
                jump(items[activeIdx]);
              }
            }}
          />
          <button className="palette-close" onClick={onClose} title="关闭 (Esc)">
            <IconX size={14} />
          </button>
        </div>
        <div className="palette-list">
          {kw ? (
            <SearchResultList
              items={items}
              activeIdx={activeIdx}
              onActive={setActiveIdx}
              onPick={jump}
              loading={loading}
              error={error}
              query={kw}
            />
          ) : (
            <>
              {/* P1-4②:空查询时先展示动作项(新建会话/记待办/跳转) */}
              <div className="palette-section">动作</div>
              {actions.map((a) => (
                <button
                  key={a.id}
                  type="button"
                  className="palette-item"
                  onClick={a.run}
                >
                  <span className="palette-item-title">{a.label}</span>
                  <span className="palette-item-tag">{a.hint}</span>
                </button>
              ))}
              {recent.length > 0 && (
                <>
                  <div className="palette-section">最近会话</div>
                  {recent.map((s) => (
                    <button
                      key={s.id}
                      type="button"
                      className="palette-item"
                      onClick={() => {
                        onClose();
                        void nav(sessionOpenPath(s.id));
                      }}
                    >
                      <span className="palette-item-title">{s.title || '(无标题)'}</span>
                      {s.agent_id && <span className="palette-item-tag">{s.agent_id}</span>}
                    </button>
                  ))}
                </>
              )}
            </>
          )}
        </div>
      </div>
    </div>
  );
}
