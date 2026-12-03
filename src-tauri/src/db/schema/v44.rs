/// V44(M1):附件资产与消息引用分离；消息 JSON 仅保留展示快照。
pub(super) const MIGRATION_V44_ATTACHMENTS: &str = "
CREATE TABLE IF NOT EXISTS attachment_assets (
  id TEXT PRIMARY KEY,
  sha256 TEXT,
  stored_path TEXT NOT NULL,
  display_name TEXT NOT NULL,
  kind TEXT NOT NULL,
  mime TEXT,
  size INTEGER NOT NULL,
  created TEXT NOT NULL,
  last_verified TEXT,
  available INTEGER NOT NULL DEFAULT 1
);
CREATE UNIQUE INDEX IF NOT EXISTS idx_attachment_assets_sha ON attachment_assets(sha256)
  WHERE sha256 IS NOT NULL;
CREATE TABLE IF NOT EXISTS attachment_references (
  id TEXT PRIMARY KEY,
  asset_id TEXT NOT NULL REFERENCES attachment_assets(id) ON DELETE CASCADE,
  session_id TEXT NOT NULL REFERENCES sessions(id) ON DELETE CASCADE,
  message_id INTEGER NOT NULL REFERENCES messages(id) ON DELETE CASCADE,
  display_name TEXT NOT NULL,
  created TEXT NOT NULL,
  UNIQUE(message_id, asset_id)
);
CREATE INDEX IF NOT EXISTS idx_attachment_refs_asset ON attachment_references(asset_id, created);
CREATE INDEX IF NOT EXISTS idx_attachment_refs_session ON attachment_references(session_id, asset_id);
";
