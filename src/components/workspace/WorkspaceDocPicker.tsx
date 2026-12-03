import type { AttachmentEntry } from '../../lib/ipc';
import AttachmentCenterPicker from '../composer/AttachmentCenterPicker';

interface Props {
  sessionId: string;
  onClose: () => void;
  onOpen: (entry: AttachmentEntry) => void;
  onError: (msg: string) => void;
}

/** 工作区「从附件中心打开」:doc 模式,选中后直接进阅读面板。 */
export function WorkspaceDocPicker({ sessionId, onClose, onOpen, onError }: Props) {
  return (
    <AttachmentCenterPicker
      sessionId={sessionId}
      mode="doc"
      onClose={onClose}
      onImported={() => {}}
      onOpenDoc={(entry) => {
        onClose();
        onOpen(entry);
      }}
      onError={onError}
    />
  );
}
