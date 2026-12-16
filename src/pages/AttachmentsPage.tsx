/**
 * 附件中心：只保留「附件」一条记录路径（会话附件）。
 *
 * 这里只展示会话附件，不涉及其它来源（开发书 §8.10）。
 */

import { AttachmentsFilesView } from './attachments/AttachmentsFilesView';

export default function AttachmentsPage() {
  return (
    <div className="att-shell">
      <AttachmentsFilesView />
    </div>
  );
}
