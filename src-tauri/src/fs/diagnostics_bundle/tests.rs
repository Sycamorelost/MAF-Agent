//! W2.6 诊断包单测:白名单收集、脱敏、排除密钥与 MCP 配置。

use super::*;

fn temp(name: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("ma-dg-{name}-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&p).unwrap();
    p
}

fn manifest() -> serde_json::Value {
    serde_json::json!({
        "version": env!("CARGO_PKG_VERSION"),
        "os": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
        "tables": { "sessions": 3 },
    })
}

fn names(path: &Path) -> Vec<String> {
    let f = std::fs::File::open(path).unwrap();
    let mut za = zip::ZipArchive::new(f).unwrap();
    let mut out = Vec::new();
    for i in 0..za.len() {
        out.push(za.by_index(i).unwrap().name().unwrap().to_string());
    }
    out.sort();
    out
}

fn read_entry(path: &Path, name: &str) -> String {
    use std::io::Read;
    let f = std::fs::File::open(path).unwrap();
    let mut za = zip::ZipArchive::new(f).unwrap();
    let mut entry = za.by_name(name).unwrap();
    let mut text = String::new();
    entry.read_to_string(&mut text).unwrap();
    text
}

#[test]
fn bundle_only_includes_whitelisted_redacted_files() {
    let data = temp("whitelist");
    let secret = "sk-abcdefghijklmnopqrstuvwxyz0123";
    std::fs::write(data.join("backup-settings.json"), "{\"enabled\":true}").unwrap();
    std::fs::create_dir_all(data.join("logs")).unwrap();
    std::fs::write(data.join("logs/app.log"), format!("key={secret}\n普通行")).unwrap();
    std::fs::write(data.join("logs/nested.dat"), "binary").unwrap();
    std::fs::create_dir_all(data.join("secrets")).unwrap();
    std::fs::write(data.join("secrets/provider.bin"), secret).unwrap();
    std::fs::write(data.join("mcp-servers.json"), format!("token={secret}")).unwrap();

    let report = create_in(&data, &manifest(), Local::now()).unwrap();
    assert_eq!(report.files, 3, "manifest + 设置 + 1 个日志");
    assert!(report.bytes > 0);
    assert!(report.redactions >= 1);

    let path = PathBuf::from(&report.path);
    let list = names(&path);
    assert!(list.contains(&"manifest.json".to_string()), "{list:?}");
    assert!(
        list.contains(&"backup-settings.json".to_string()),
        "{list:?}"
    );
    assert!(list.contains(&"logs/app.log".to_string()), "{list:?}");
    assert!(!list.iter().any(|n| n.contains("secrets")), "{list:?}");
    assert!(!list.iter().any(|n| n.ends_with(".bin")), "{list:?}");
    assert!(!list.iter().any(|n| n.contains("mcp-servers")), "{list:?}");

    let log = read_entry(&path, "logs/app.log");
    assert!(!log.contains(secret), "{log}");
    assert!(log.contains("普通行"), "{log}");
}

#[test]
fn log_tail_is_capped_and_missing_settings_skipped() {
    let data = temp("tail");
    std::fs::create_dir_all(data.join("logs")).unwrap();
    let mut text = "A".repeat(MAX_LOG_BYTES);
    text.push_str("TAIL-MARKER");
    std::fs::write(data.join("logs/big.log"), text).unwrap();

    let report = create_in(&data, &manifest(), Local::now()).unwrap();
    assert_eq!(report.files, 2, "manifest + 1 个日志");
    let log = read_entry(Path::new(&report.path), "logs/big.log");
    assert!(log.contains("TAIL-MARKER"), "保留尾部");
    assert!(
        log.len() <= MAX_LOG_BYTES + 32,
        "日志尾部被截断:{}",
        log.len()
    );
}
