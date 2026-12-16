//! `fs::secret_scan` 单元测试:6 类密钥形态与误报边界。

use super::*;

fn classes(text: &str) -> Vec<&'static str> {
    scan(text).into_iter().map(|f| f.class).collect()
}

#[test]
fn detects_six_classes() {
    let samples = [
        ("openai_key", "key = sk-abcdefghijklmnopqrstuvwxyz0123"),
        ("github_token", "GITHUB=ghp_abcdefghijklmnopqrstuvwxyz0123"),
        (
            "private_key",
            "-----BEGIN RSA PRIVATE KEY-----\nMIIE...\n-----END RSA PRIVATE KEY-----",
        ),
        (
            "conn_string",
            "DATABASE_URL=postgres://user:pa55word@db.local:5432/app",
        ),
        (
            "bearer_token",
            "Authorization: Bearer abcdefghijklmnopqrstuvwxyz0123",
        ),
        (
            "jwt",
            "token=eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0In0.SflKxwRJSMeKKF2QT4fwpMeJf36POk6yJV_adQssw5c",
        ),
    ];
    for (expected, sample) in samples {
        let hit = classes(sample);
        assert!(
            hit.contains(&expected),
            "未命中 {expected}: {sample} -> {hit:?}"
        );
    }
}

#[test]
fn ignores_plain_text() {
    let text = "这是一个普通文档,包含配置说明:host=localhost\nport=8080\n没有密钥。";
    assert!(scan(text).is_empty(), "{:?}", scan(text));
}

#[test]
fn reports_line_and_masks_preview() {
    let text = "第一行\n第二行 key=sk-abcdefghijklmnopqrstuvwxyz0123";
    let findings = scan(text);
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].line, 2);
    assert!(findings[0].preview.starts_with("sk-a"));
    assert!(findings[0].preview.ends_with("***"));
    assert!(!findings[0].preview.contains("abcdefghij"));
}

#[test]
fn summarize_groups_by_class_and_line() {
    let findings = scan("sk-abcdefghijklmnopqrstuvwxyz0123\nghp_abcdefghijklmnopqrstuvwxyz0123");
    let text = summarize(&findings);
    assert!(text.contains("openai_key@1"), "{text}");
    assert!(text.contains("github_token@2"), "{text}");
}

#[test]
fn caps_findings_at_twenty() {
    let text = "sk-abcdefghijklmnopqrstuvwxyz0123\n".repeat(40);
    assert_eq!(scan(&text).len(), 20);
}

/// 1 MB 文档的扫描耗时不进常规跑(debug 构建下波动大),需要时手动 `--ignored`。
#[test]
#[ignore]
fn scans_one_megabyte_fast() {
    let text = "普通正文,没有密钥。\n".repeat(60_000);
    let started = std::time::Instant::now();
    let findings = scan(&text);
    let elapsed = started.elapsed();
    assert!(findings.is_empty());
    assert!(elapsed.as_millis() < 50, "1 MB 扫描耗时 {elapsed:?}");
}

#[test]
fn redact_keeps_plain_text() {
    let text = "这是一个普通文档:host=localhost\nport=8080\n没有密钥。";
    let (out, count) = redact(text);
    assert_eq!(count, 0);
    assert_eq!(out, text);
}

#[test]
fn redact_masks_key_forms_and_counts() {
    let secret = "sk-abcdefghijklmnopqrstuvwxyz0123";
    let text = format!(
        "Authorization: Bearer abcdefghijklmnopqrstuvwxyz0123\nkey = {secret}\napi_key = abcdef123456"
    );
    let (out, count) = redact(&text);
    assert!(!out.contains(secret), "{out}");
    assert!(!out.contains("abcdefghijklmnopqrstuvwxyz0123"), "{out}");
    assert!(!out.contains("abcdef123456"), "{out}");
    assert!(out.contains("key = sk-a***"), "{out}");
    assert!(out.contains("api_key = ***"), "{out}");
    assert!(count >= 3, "替换次数 {count}");
}
