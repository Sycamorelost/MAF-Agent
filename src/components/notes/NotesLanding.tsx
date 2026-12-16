import { IconNote, IconPlus, IconRefresh, IconDoc } from '../icons';

/** 知识库空态(未选中笔记):新建、导入预置、模板入口。 */
export interface NotesLandingProps {
  busy: boolean;
  importing: boolean;
  onCreate: () => void;
  onImport: () => void;
  onTemplates: () => void;
}

export function NotesLanding({ busy, importing, onCreate, onImport, onTemplates }: NotesLandingProps) {
  return (
    <div className="notes-landing">
      <div className="notes-landing-inner">
        <div className="notes-landing-hero">
          <div className="notes-landing-icon">
            <IconNote size={26} strokeWidth={1.2} />
          </div>
          <h2>知识库</h2>
          <p>从左侧列表选择一篇笔记,或新建一条开始记录</p>
          <div className="notes-landing-actions">
            <button className="notes-cta primary" onClick={onCreate} disabled={busy}>
              <IconPlus size={15} />
              新建笔记
            </button>
            <button
              className="notes-cta"
              onClick={onTemplates}
              disabled={busy}
              title="模板:从模板新建、编辑模板、周期笔记"
            >
              <IconDoc size={14} />
              模板
            </button>
            <button
              className="notes-cta"
              onClick={onImport}
              disabled={busy || importing}
              title="重新导入预置内容:恢复缺失、合并重复,不覆盖现有数据"
            >
              <IconRefresh size={14} />
              {importing ? '导入中…' : '导入预置'}
            </button>
          </div>
        </div>
        <div className="notes-landing-tip">
          支持 Markdown;笔记以文件形式保存在本机 data/notes/ 目录,可随时用其他编辑器打开。
        </div>
      </div>
    </div>
  );
}
