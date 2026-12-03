import { useMemo } from 'react';
import { SortableContext, horizontalListSortingStrategy, useSortable } from '@dnd-kit/sortable';
import { CSS } from '@dnd-kit/utilities';

import { IconBug, IconChat, IconFileText, IconPlus, IconX } from '../icons';
import { Dropdown, type DropdownItem } from '../Dropdown';
import { LAYOUTS, type LayoutId } from '../../lib/workspace/layouts';

export interface TabInfo {
  id: string;
  kind: 'session' | 'doc' | 'inspector';
  title: string;
}

/** 菜单里的会话项:项目归属用于「项目 / 普通会话」分组。 */
export interface TabSession {
  id: string;
  title: string;
  projectId?: string | null;
}

interface Props {
  tabs: TabInfo[];
  activeId: string | null;
  /** 当前预设布局;树被自由拖拽后不再对应预设,传 null 表示无高亮 */
  layout: LayoutId | null;
  sessions: TabSession[];
  projects: { id: string; name: string }[];
  onActivate: (id: string) => void;
  onClose: (id: string) => void;
  onOpenFromCenter: () => void;
  onOpenFromComputer: () => void;
  onNewSession: () => void;
  onPickSession: (sessionId: string) => void;
  onPreset: (layout: LayoutId) => void;
  /** 可打开检查器的会话面板(文档面板不参与) */
  inspectorItems: { key: string; label: string; hint?: string; checked?: boolean }[];
  onOpenInspector: (paneId: string) => void;
}

/** 单个标签:标签主体负责激活,右侧 × 负责关闭;整体作为拖拽把手。 */
function Tab({ tab, active, onActivate, onClose }: {
  tab: TabInfo;
  active: boolean;
  onActivate: () => void;
  onClose: () => void;
}) {
  const { attributes, listeners, setNodeRef, transform, transition, isDragging } = useSortable({
    id: tab.id,
    data: { type: 'tab', paneId: tab.id, label: tab.title },
  });
  return (
    <div
      ref={setNodeRef}
      className={`wsp-tab${active ? ' is-on' : ''}${isDragging ? ' is-dragging' : ''}`}
      style={{ transform: CSS.Transform.toString(transform), transition }}
      {...attributes}
      {...listeners}
      onDoubleClick={onActivate}
    >
      <button
        type="button"
        role="tab"
        aria-selected={active}
        className="wsp-tab-main"
        title={tab.title}
        onClick={onActivate}
      >
        <span className="wsp-tab-icon">
          {tab.kind === 'doc' ? (
            <IconFileText size={13} />
          ) : tab.kind === 'inspector' ? (
            <IconBug size={13} />
          ) : (
            <IconChat size={13} />
          )}
        </span>
        <span className="wsp-tab-name">{tab.title}</span>
      </button>
      <button
        type="button"
        className="wsp-tab-x"
        title="关闭面板"
        aria-label={`关闭 ${tab.title}`}
        onPointerDown={(e) => e.stopPropagation()}
        onClick={(e) => {
          e.stopPropagation();
          onClose();
        }}
      >
        <IconX size={11} />
      </button>
    </div>
  );
}

/** 工作区标签条:标签排序 + 打开文件/新建会话入口 + 布局预设。 */
export function TabStrip({
  tabs,
  activeId,
  layout,
  sessions,
  projects,
  onActivate,
  onClose,
  onOpenFromCenter,
  onOpenFromComputer,
  onNewSession,
  onPickSession,
  onPreset,
  inspectorItems,
  onOpenInspector,
}: Props) {
  const addItems = useMemo(() => {
    const items: DropdownItem[] = [
      { key: 'open-center', label: '从附件中心打开', hint: '已上传的 md / txt' },
      { key: 'open-pc', label: '从电脑打开', hint: 'md / txt,按分屏阅读' },
      { key: 'new', label: '新建会话' },
    ];
    const byProject = new Map<string, TabSession[]>();
    const loose: TabSession[] = [];
    for (const s of sessions) {
      if (!s.projectId) {
        loose.push(s);
        continue;
      }
      const arr = byProject.get(s.projectId) ?? [];
      arr.push(s);
      byProject.set(s.projectId, arr);
    }
    // 项目分组:项目名作为分组标签;没有会话的项目不渲染
    for (const p of projects) {
      const list = byProject.get(p.id);
      if (!list || list.length === 0) continue;
      list.forEach((s, i) => {
        items.push({
          key: `s:${s.id}`,
          label: s.title || '未命名会话',
          hint: '替换当前面板的会话',
          group: i === 0 ? p.name : undefined,
        });
      });
    }
    loose.forEach((s, i) => {
      items.push({
        key: `s:${s.id}`,
        label: s.title || '未命名会话',
        hint: '替换当前面板的会话',
        group: i === 0 ? '普通会话' : undefined,
      });
    });
    return items;
  }, [sessions, projects]);

  const layoutItems = useMemo(
    () => LAYOUTS.map((l) => ({ key: l.id, label: l.label, checked: l.id === layout })),
    [layout],
  );

  return (
    <div className="wsp-tabs">
      <div className="wsp-tab-list" role="tablist" aria-label="工作区面板">
        <SortableContext items={tabs.map((t) => t.id)} strategy={horizontalListSortingStrategy}>
          {tabs.map((tab) => (
            <Tab
              key={tab.id}
              tab={tab}
              active={tab.id === activeId}
              onActivate={() => onActivate(tab.id)}
              onClose={() => onClose(tab.id)}
            />
          ))}
        </SortableContext>
      </div>
      <Dropdown
        label={<IconPlus size={14} />}
        title="打开文件 / 新建会话"
        ariaLabel="添加面板"
        showChevron={false}
        triggerClassName="wsp-icon-btn is-icon"
        minWidth={220}
        className="wsp-add"
        items={addItems}
        onSelect={(key) => {
          if (key === 'open-center') onOpenFromCenter();
          else if (key === 'open-pc') onOpenFromComputer();
          else if (key === 'new') onNewSession();
          else if (key.startsWith('s:')) onPickSession(key.slice(2));
        }}
      />
      <span className="wsp-tabs-gap" aria-hidden="true" />
      <Dropdown
        label={<IconBug size={14} />}
        title="打开检查器(选择面板)"
        ariaLabel="打开检查器"
        showChevron={false}
        align="right"
        minWidth={220}
        className="wsp-insp"
        triggerClassName={`wsp-icon-btn is-icon${inspectorItems.some((i) => i.checked) ? ' is-on' : ''}`}
        emptyText="没有可打开检查器的会话面板"
        items={inspectorItems}
        onSelect={(key) => onOpenInspector(key)}
      />
      <Dropdown
        label="布局"
        title="重置为预设布局(会关闭多余面板)"
        ariaLabel="布局预设"
        align="right"
        minWidth={170}
        items={layoutItems}
        onSelect={(key) => onPreset(key as LayoutId)}
      />
    </div>
  );
}
