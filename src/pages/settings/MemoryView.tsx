//! 设置 · 记忆管理视图:提炼设置 + 记忆策略 + 会话记忆预览。
//! 统一记忆后条目的增删改与图谱编辑在记忆中心(/memory);这里只保留设置与只读入口。

import { useNavigate } from 'react-router-dom';
import * as ipc from '../../lib/ipc';
import { SummarizeCard } from './SummarizeCard';
import { NativeMemoryCard } from './NativeMemoryCard';
import { MemorySettingsCard } from './MemorySettingsCard';
import { EncryptionCard } from './EncryptionCard';

export interface MemoryViewProps {
  settings: ipc.AppSettings | null;
  /** 已配置 Key 的服务商(仅这些可用于提炼) */
  keyedTemplates: ipc.ProviderTemplate[];
  settingsSaved: boolean;
  savingSettings: boolean;
  onPatchSettings: (patch: Partial<ipc.AppSettings>) => void;
  onSaveSettings: () => void;
}

export function MemoryView(props: MemoryViewProps) {
  const nav = useNavigate();
  return (
    <>
      <h2>记忆管理</h2>
      <p className="set-desc">
        记忆以结构化条目为事实源(全局 / 项目 / 会话三层),memory.md 只是渲染副本。
        条目编辑、候选确认、注入预览与知识图谱统一在记忆中心完成。
      </p>

      <SummarizeCard
        settings={props.settings}
        keyedTemplates={props.keyedTemplates}
        settingsSaved={props.settingsSaved}
        savingSettings={props.savingSettings}
        onPatchSettings={props.onPatchSettings}
        onSaveSettings={props.onSaveSettings}
      />
      <MemorySettingsCard />
      <NativeMemoryCard />
      <EncryptionCard />

      <div className="set-card">
        <div className="set-card-h">长期记忆(知识图谱)</div>
        <div className="set-card-b">
          <p className="set-desc" style={{ marginTop: 0 }}>
            原「长期记忆」MCP 已并入内置 memory_* 工具;旧 mcp-memory.jsonl 首次启动自动导入全局条目,
            原文件保留。关系图在记忆中心「知识图谱」视图查看与编辑。
          </p>
          <div style={{ display: 'flex', justifyContent: 'flex-end', gap: 'var(--space-2)' }}>
            <button className="btn-ghost" onClick={() => nav('/memory?tab=graph')}>
              打开知识图谱
            </button>
          </div>
        </div>
      </div>
    </>
  );
}
