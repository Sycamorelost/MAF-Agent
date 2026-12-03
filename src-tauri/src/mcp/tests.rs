use super::*;

/// 旧配置升级:补齐缺失的预置项,且不覆盖用户已改过的同名项。
#[test]
fn merge_presets_keeps_user_entry_and_adds_missing() {
    let mut cfg = McpConfig {
        presets_version: 5,
        ..McpConfig::default()
    };
    let mut mine = config::preset_servers().remove(0);
    mine.is_preset = false;
    mine.enabled = true; // 用户已启用,合并时不能被默认值重置
    cfg.servers.push(mine);

    assert!(merge_presets(&mut cfg));
    assert_eq!(cfg.servers.len(), config::preset_servers().len());
    assert_eq!(cfg.presets_version, config::PRESETS_VERSION);
    let first = cfg.servers.iter().find(|s| s.name == "项目文件").unwrap();
    assert!(first.enabled, "用户已启用的项不应被覆盖");
    assert!(first.is_preset, "v5 旧配置应恢复预置标记");

    // 版本已是最新 → 不再重复合并
    assert!(!merge_presets(&mut cfg));
}

#[test]
fn preset_flag_migration_leaves_custom_command_untouched() {
    let mut custom = config::preset_servers().remove(0);
    custom.command = "node".into();
    custom.args = vec!["custom.js".into()];
    custom.is_preset = false;
    let mut cfg = McpConfig {
        servers: vec![custom],
        presets_version: 5,
        ..McpConfig::default()
    };

    assert!(merge_presets(&mut cfg));
    let kept = cfg.servers.iter().find(|s| s.name == "项目文件").unwrap();
    assert!(!kept.is_preset);
    assert_eq!(kept.command, "node");
    assert_eq!(kept.args, ["custom.js"]);
}

/// SEC-7 回归:审计 detail 中的密钥必须被掩码,普通字段保持原样。
#[test]
fn sanitize_detail_masks_secrets_keeps_plain() {
    // 普通审计字段不应被误伤
    let plain = "ok=true exit=0 ms=123 line=git status cwd=C:\\proj";
    assert_eq!(sanitize_detail(plain), plain);

    // sk- 风格密钥
    assert_eq!(
        sanitize_detail("call with sk-abcdefghijklmnop ok"),
        "call with *** ok"
    );

    // GitHub token
    assert_eq!(
        sanitize_detail("token ghp_abcdefghijklmnopqrstuvwxyz0123456789 end"),
        "token *** end"
    );

    // Bearer token
    assert_eq!(
        sanitize_detail("Authorization: Bearer eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9 payload"),
        "Authorization: *** payload"
    );

    // key=value 形态:保留 key,掩码 value
    assert_eq!(
        sanitize_detail("api_key=sk-secret-value-here mode=full"),
        "api_key=*** mode=full"
    );
    assert_eq!(
        sanitize_detail("password: hunter2hunter2 done"),
        "password: *** done"
    );

    // 太短的 sk- 前缀不掩码(避免误伤 sk-1 之类的短标识)
    assert_eq!(sanitize_detail("flag=sk-123"), "flag=sk-123");
}

/// SEC-3:超过上限的文件应被轮转为 `.1`,新文件可继续写入。
#[test]
fn audit_rotates_when_exceeding_max_size() {
    let dir = std::env::temp_dir().join(format!("maf-audit-{}", uuid::Uuid::new_v4()));
    // 与 audit() 一致:文件位于 <data_dir>/logs/ 下
    let logs = dir.join("logs");
    std::fs::create_dir_all(&logs).unwrap();
    let file = logs.join("mcp-audit.jsonl");
    // 造一个刚好超过上限的文件
    std::fs::write(&file, vec![b'x'; (MAX_AUDIT_BYTES + 1) as usize]).unwrap();

    rotate_audit_if_needed(&file);
    assert!(!file.exists(), "超限文件应被轮转走");
    assert!(audit_backup_path(&file, 1).exists(), "轮转后应存在 .1 分卷");

    // 新文件可正常写入
    audit(&dir, "call_tool", "srv", "tool", "ok");
    assert!(file.exists(), "轮转后应能重新创建日志文件");

    std::fs::remove_dir_all(&dir).ok();
}

/// SEC-3:未达上限时不得轮转,否则会丢日志。
#[test]
fn audit_keeps_file_when_under_limit() {
    let dir = std::env::temp_dir().join(format!("maf-audit-{}", uuid::Uuid::new_v4()));
    let logs = dir.join("logs");
    std::fs::create_dir_all(&logs).unwrap();
    let file = logs.join("mcp-audit.jsonl");
    std::fs::write(&file, b"small").unwrap();

    rotate_audit_if_needed(&file);
    assert!(file.exists(), "未超限文件不应被轮转");
    assert!(!audit_backup_path(&file, 1).exists());

    std::fs::remove_dir_all(&dir).ok();
}
