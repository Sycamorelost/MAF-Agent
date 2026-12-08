//! V47:会话需求决策表 —— 请求快照 + 用户/自动结果(决策事实唯一真源)。

/// 建表 + 会话/状态索引;幂等,可安全重复执行。
pub(crate) const MIGRATION_V47_DECISIONS: &str = "
CREATE TABLE IF NOT EXISTS decisions (
  decision_id TEXT PRIMARY KEY,
  session_id  TEXT NOT NULL,
  run_id      TEXT NOT NULL DEFAULT '',
  tool_call_id TEXT NOT NULL DEFAULT '',
  topic       TEXT NOT NULL DEFAULT '',
  stage       TEXT NOT NULL DEFAULT 'planning',
  source      TEXT NOT NULL DEFAULT 'model',
  questions   TEXT NOT NULL DEFAULT '[]',
  answers     TEXT NOT NULL DEFAULT '[]',
  note        TEXT NOT NULL DEFAULT '',
  status      TEXT NOT NULL DEFAULT 'pending',
  resolution  TEXT NOT NULL DEFAULT '',
  summary     TEXT NOT NULL DEFAULT '',
  created     TEXT NOT NULL,
  resolved    TEXT
);
CREATE INDEX IF NOT EXISTS idx_decisions_session ON decisions(session_id, created);
CREATE INDEX IF NOT EXISTS idx_decisions_pending ON decisions(session_id, status);
";

pub(crate) fn migrate_v47(tx: &rusqlite::Transaction<'_>) -> rusqlite::Result<()> {
    tx.execute_batch(MIGRATION_V47_DECISIONS)
}
