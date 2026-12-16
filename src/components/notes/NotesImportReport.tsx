/** 预置知识库导入报告弹窗:恢复 / 合并 / 完全重复 三组明细。 */

import * as ipc from '../../lib/ipc';
import { IconX } from '../icons';

export interface NotesImportReportProps {
  report: ipc.ReimportReport;
  onClose: () => void;
}

export function NotesImportReport({ report, onClose }: NotesImportReportProps) {
  return (
    <div
      className="att-modal-mask"
      role="presentation"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div className="att-modal" role="dialog" aria-modal="true" aria-label="预置内容导入结果">
        <div className="att-modal-head">
          <span className="t">预置内容导入结果</span>
          <span className="att-modal-sub">
            恢复 {report.added.length} · 合并 {report.merged.length} · 完全重复 {report.skipped.length}
          </span>
          <button onClick={onClose} title="关闭">
            <IconX size={14} />
          </button>
        </div>
        <div className="att-modal-body notes-import-report">
          {report.merged.length > 0 && (
            <section>
              <h4>已合并({report.merged.length})——预置缺漏内容已并入,你的内容零改动</h4>
              <ul>
                {report.merged.map((it) => (
                  <li key={it.id}>
                    <span className="r-title">{it.title}</span>
                    <span className="r-detail">{it.detail}</span>
                  </li>
                ))}
              </ul>
            </section>
          )}
          {report.added.length > 0 && (
            <section>
              <h4>新恢复({report.added.length})</h4>
              <ul>
                {report.added.map((it) => (
                  <li key={it.id}>
                    <span className="r-title">{it.title}</span>
                    <span className="r-detail">{it.detail}</span>
                  </li>
                ))}
              </ul>
            </section>
          )}
          {report.skipped.length > 0 && (
            <section>
              <h4>完全重复({report.skipped.length})——未做任何改动</h4>
              <ul>
                {report.skipped.map((it) => (
                  <li key={it.id}>
                    <span className="r-title">{it.title}</span>
                    <span className="r-detail">{it.detail}</span>
                  </li>
                ))}
              </ul>
            </section>
          )}
          {report.added.length === 0 && report.merged.length === 0 && report.skipped.length === 0 && (
            <p>没有可导入的预置内容。</p>
          )}
        </div>
      </div>
    </div>
  );
}
