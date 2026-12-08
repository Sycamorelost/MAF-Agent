import type { ProjectRow } from '../../lib/ipc';
import { whenLabel } from '../../components/sidebar/utils';

/** 项目归档只提供恢复能力:清空语义与后端契约保持一致,不虚构删除。 */
export function ArchiveProjectList({
  items,
  onRestore,
}: {
  items: ProjectRow[];
  onRestore: (project: ProjectRow) => void;
}) {
  return (
    <div className="arc-list">
      {items.map((project) => (
        <div key={project.id} className="arc-row">
          <span className="arc-row-title is-static" title={project.path}>
            {project.name || '未命名项目'}
          </span>
          <span className="arc-row-project" title={project.path}>
            {project.path}
          </span>
          <span className="arc-row-time">{whenLabel(project.updated)}</span>
          <div className="arc-row-actions">
            <button type="button" className="arc-btn" onClick={() => onRestore(project)}>
              恢复
            </button>
          </div>
        </div>
      ))}
    </div>
  );
}
