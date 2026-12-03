/// V45：共享资产与显式独立副本允许具有相同内容散列；身份唯一性仍由主键保证。
pub(super) const MIGRATION_V45_COPY_ASSETS: &str = "
DROP INDEX IF EXISTS idx_attachment_assets_sha;
CREATE INDEX IF NOT EXISTS idx_attachment_assets_sha ON attachment_assets(sha256)
  WHERE sha256 IS NOT NULL;
";
