import { useMemo } from 'react';

import { IconBug, IconPlus } from '../icons';
import { Dropdown, type DropdownItem } from '../Dropdown';
import { LAYOUTS, type LayoutId } from '../../lib/workspace/layouts';

/** 菜单里的会话项:项目归属用于「项目 / 普通会话」分组。 */
export interface TabSession {
  id: string;
  title: string;
  projectId?: string | null;
}

interface Props {
  /** 布局预设;树被自由拖拽后不再对应预设,传 null 表示无高亮 */
  layout: LayoutId | null;
  sessions: TabSession[];
  projects: { id: string; name: string }[];
  onOpenFromCenter: () => void;
  onOpenFromComputer: () => void;
  onNewSession: () => void;
  onPickSession: (sessionId: string) => void;
  onPreset: (layout: LayoutId) => void;
  /** 可打开检查器的会话面板(文档面板不参与) */
  inspectorItems: { key: string; label: string; hint?: string; checked?: boolean }[];
  onOpenInspector: (paneId: string) => void;
}

/**
 * 工作区顶栏:仅保留「+ 打开/新建」「检查器」「布局预设」三个下拉。
 * 标签条与拖拽排序已移除(拖拽分屏只能改分屏,无法在标签之间重排,易误导)。
 */
export function TabStrip({
  layout,
  sessions,
  projects,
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
