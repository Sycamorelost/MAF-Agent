//! W2.3 本地 MCP 二进制登记的冻结用例：包规格、缓存版本、哈希变化、缺失与版本不可读。

use super::*;
use crate::mcp::binary_probe::{
    cached_version_in, package_spec, parse_spec, pin_args, sha256_file,
};

fn temp_dir() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("maf-binreg-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).expect("创建临时目录");
    dir
}

fn server(name: &str, command: &str, args: &[&str]) -> McpServerConfig {
    McpServerConfig {
        name: name.into(),
        enabled: true,
        transport: crate::mcp::config::Transport::Stdio,
        command: command.into(),
        args: args.iter().map(|s| s.to_string()).collect(),
        url: String::new(),
        headers: std::collections::HashMap::new(),
        allowed_dirs: Vec::new(),
        env: std::collections::HashMap::new(),
        is_preset: false,
        timeout_secs: 120,
    }
}

fn write_pkg(cache: &Path, hash: &str, pkg: &str, version: &str) {
    let mut dir = cache.join("_npx").join(hash).join("node_modules");
    for seg in pkg.split('/') {
        dir.push(seg);
    }
    std::fs::create_dir_all(&dir).expect("创建缓存目录");
    std::fs::write(
        dir.join("package.json"),
        format!(r#"{{"name":"{pkg}","version":"{version}"}}"#),
    )
    .expect("写入 package.json");
}

#[test]
fn parse_spec_marks_only_exact_versions_as_pinned() {
    let latest = parse_spec("agent-search-mcp@latest").expect("解析 latest");
    assert_eq!(latest.name, "agent-search-mcp");
    assert_eq!(latest.version.as_deref(), Some("latest"));
    assert!(!latest.pinned, "latest 不应视为锁定");

    let exact = parse_spec("@modelcontextprotocol/server-filesystem@1.2.3").expect("解析精确版本");
    assert_eq!(exact.name, "@modelcontextprotocol/server-filesystem");
    assert_eq!(exact.version.as_deref(), Some("1.2.3"));
    assert!(exact.pinned);

    let bare = parse_spec("@playwright/mcp").expect("解析无版本");
    assert_eq!(bare.name, "@playwright/mcp");
    assert!(bare.version.is_none());
    assert!(!bare.pinned);

    assert!(!parse_spec("1.0.0").expect("解析 1.0.0").pinned);
    assert!(!parse_spec("1.2").expect("解析 1.2").pinned);
    assert!(!parse_spec("^1.2.3").expect("解析 ^1.2.3").pinned);
}

#[test]
fn package_spec_only_reads_npx_arguments() {
    let args = vec!["-y".to_string(), "agent-search-mcp@latest".to_string()];
    assert_eq!(
        package_spec("npx", &args).map(|s| s.name),
        Some("agent-search-mcp".to_string())
    );
    assert!(package_spec("C:\\tools\\npx.cmd", &args).is_some());
    assert!(
        package_spec("node", &args).is_none(),
        "非 npx 不应解析包规格"
    );
}

#[test]
fn cached_version_reads_local_npx_cache_only() {
    let cache = temp_dir();
    write_pkg(&cache, "aaaa", "@scope/demo", "0.4.1");
    assert_eq!(
        cached_version_in(&cache, "@scope/demo").as_deref(),
        Some("0.4.1")
    );
    assert!(cached_version_in(&cache, "not-installed").is_none());
    assert!(
        cached_version_in(&cache.join("missing"), "@scope/demo").is_none(),
        "缓存根不存在时应返回 None 而不是 panic"
    );
}

#[test]
fn pin_args_rewrites_to_cached_version_without_network() {
    let cache = temp_dir();
    write_pkg(&cache, "bbbb", "agent-search-mcp", "0.2.7");
    let args = vec!["-y".to_string(), "agent-search-mcp@latest".to_string()];
    let pinned = pin_args(&args, &[cache]).expect("应能锁定");
    assert_eq!(
        pinned,
        vec!["-y".to_string(), "agent-search-mcp@0.2.7".to_string()]
    );
}

#[test]
fn pin_args_rejects_pinned_or_uncached_packages() {
    let cache = temp_dir();
    write_pkg(&cache, "cccc", "known", "1.0.0");
    let already = vec!["-y".to_string(), "known@1.0.0".to_string()];
    assert!(
        pin_args(&already, std::slice::from_ref(&cache)).is_err(),
        "已锁定应拒绝"
    );

    let unknown = vec!["-y".to_string(), "unknown@latest".to_string()];
    let err = pin_args(&unknown, &[cache]).expect_err("缓存缺失应报错");
    assert!(err.contains("本地 npm 缓存"), "实际:{err}");
}

#[test]
fn sha256_file_reports_unreadable_path() {
    let dir = temp_dir();
    assert!(sha256_file(&dir).is_err(), "目录不应被当作可读文件");
}

#[tokio::test]
async fn scan_reports_missing_command_and_never_downloads() {
    let dir = temp_dir();
    let view = scan(&dir, &[server("缺失", "myagent-missing-cmd-xyz", &[])]).await;
    let entry = &view.servers[0];
    assert_eq!(entry.status, BinaryStatus::Missing);
    assert!(entry.path.is_empty());
    assert!(entry.sha256.is_empty());
    assert!(
        entry.message.contains("不会自动下载"),
        "实际:{}",
        entry.message
    );
    assert!(dir.join(REGISTRY_FILE).is_file(), "登记未落盘");
    let log = std::fs::read_to_string(dir.join("logs").join("mcp-audit.jsonl"))
        .expect("审计日志应记录异常");
    assert!(log.contains(AUDIT_EVENT), "实际:{log}");
}

#[tokio::test]
async fn scan_detects_hash_change_and_keeps_previous_hash() {
    let dir = temp_dir();
    let bin = dir.join("fake-tool.bin");
    std::fs::write(&bin, b"version-one").expect("写入假二进制");
    let cfg = server("本地工具", &bin.display().to_string(), &[]);

    let first = scan(&dir, std::slice::from_ref(&cfg)).await;
    let first_entry = &first.servers[0];
    assert_eq!(first_entry.status, BinaryStatus::Ok);
    assert_eq!(first_entry.sha256.len(), 64);
    assert!(
        !first_entry.version_error.is_empty(),
        "非可执行文件应提示版本不可读"
    );

    std::fs::write(&bin, b"version-two").expect("修改假二进制");
    let second = scan(&dir, &[cfg]).await;
    let entry = &second.servers[0];
    assert_eq!(entry.status, BinaryStatus::HashChanged);
    assert!(entry.hash_changed);
    assert_eq!(entry.previous_sha256, first_entry.sha256);
    assert_ne!(entry.sha256, first_entry.sha256);
    assert!(entry.message.contains("哈希"), "实际:{}", entry.message);
}

#[tokio::test]
async fn scan_records_npx_package_and_pin_state() {
    let dir = temp_dir();
    let cfg = server("联网搜索", "npx", &["-y", "agent-search-mcp@latest"]);
    let view = scan(&dir, &[cfg]).await;
    let entry = &view.servers[0];
    assert_eq!(entry.package, "agent-search-mcp");
    assert_eq!(entry.package_spec, "agent-search-mcp@latest");
    assert!(!entry.pinned, "latest 不应视为锁定");
    assert!(
        entry.message.contains("未锁定版本"),
        "实际:{}",
        entry.message
    );
}

#[tokio::test]
async fn view_returns_persisted_entries_sorted() {
    let dir = temp_dir();
    let bin = dir.join("ff.bin");
    std::fs::write(&bin, b"x").expect("写入假二进制");
    let servers = [
        server("乙", &bin.display().to_string(), &[]),
        server("甲", "myagent-missing-cmd-xyz", &[]),
    ];
    let scanned = scan(&dir, &servers).await;
    assert_eq!(scanned.servers.len(), 2);

    let view = super::view(&dir);
    assert_eq!(view.servers.len(), 2);
    assert_eq!(view.servers[0].server, "乙");
    assert_eq!(view.servers[1].server, "甲");
    let raw = std::fs::read_to_string(dir.join(REGISTRY_FILE)).expect("登记文件");
    assert!(
        raw.contains("\"missing\""),
        "状态应序列化为 snake_case:{raw}"
    );
}
