use super::*;

fn d(p: &str) -> PathBuf {
    PathBuf::from(p)
}

#[test]
fn rejects_nul_byte() {
    let e = resolve_safe_path(&[d("C:\\tmp")], "C:\\tmp\\a\0b.txt");
    assert!(e.is_err_and(|s| s.contains("NUL")));
}
#[test]
fn rejects_path_traversal() {
    // 用真实路径测试(canonicalize 要求文件存在),这里只测字节防御:
    assert!(resolve_safe_path(&[d("C:\\tmp")], "C:\\tmp\\..\\windows").is_err());
}
#[test]
fn rejects_device_name() {
    let e = resolve_safe_path(&[d("C:\\tmp")], "C:\\tmp\\CON");
    assert!(e.is_err_and(|s| s.contains("CON")));
}
#[test]
fn rejects_shell_injection_chars() {
    let e = resolve_safe_path(&[d("C:\\tmp")], "C:\\tmp\\a.txt; calc.exe");
    assert!(e.is_err());
}
#[test]
fn validate_command_checks_whitelist() {
    let ok = validate_command(&["ls".into(), "pwd".into()], "ls");
    assert!(ok.is_ok());
    let bad = validate_command(&["ls".into()], "rm -rf /");
    assert!(bad.is_err());
}

/// 回归:中文长输出按字符截断,不得 panic(H-4)。
#[test]
fn truncate_chars_handles_multibyte_boundary() {
    let s = "中文".repeat(2000); // 4000 字符 / 12000 字节
    let out = truncate_chars(&s, 100);
    assert!(out.starts_with(&"中文".repeat(50)));
    assert!(out.contains("已截断"));
    assert_eq!(truncate_chars("短", 10), "短");
}

/// 首尾截断:头部与尾部都要保留(报错信息通常在最末尾)。
#[test]
fn truncate_head_tail_keeps_both_ends() {
    let s = format!("HEAD{}TAIL", "中".repeat(1000));
    let out = truncate_head_tail(&s, 100);
    assert!(
        out.starts_with("HEAD"),
        "头部丢失:{}",
        &out[..20.min(out.len())]
    );
    assert!(out.trim_end().ends_with("TAIL"), "尾部丢失");
    assert!(out.contains("省略中间"));
    assert_eq!(truncate_head_tail("短", 10), "短");
}

#[test]
fn rejects_shell_as_mcp_server_command() {
    for cmd in [
        "cmd",
        "cmd.exe",
        "C:\\Windows\\System32\\WindowsPowerShell\\v1.0\\powershell.exe",
        "bash",
    ] {
        assert!(validate_server_command(cmd).is_err(), "`{cmd}` 应被拒绝");
    }
    assert!(validate_server_command("npx").is_ok());
    assert!(validate_server_command("C:\\Program Files\\nodejs\\node.exe").is_ok());
}

#[test]
fn tool_paths_enforce_scope_only_when_configured() {
    use serde_json::json;
    // 未配置允许目录:不限制位置,`.env` 等文件名也不再拦截
    assert!(validate_tool_paths(&json!({ "path": ".env" }), &[]).is_ok());
    assert!(validate_tool_paths(&json!({ "path": "a.key.pem" }), &[]).is_ok());
    // 越界绝对路径(允许目录取系统临时目录,越界目标取系统自带文件)
    let allowed = std::env::temp_dir();
    let outside = if cfg!(windows) {
        "C:\\Windows\\win.ini"
    } else {
        "/etc/hosts"
    };
    assert!(
        validate_tool_paths(&json!({ "path": outside }), std::slice::from_ref(&allowed)).is_err()
    );
    // 允许目录内的相对路径
    let cwd = std::env::current_dir().unwrap();
    assert!(validate_tool_paths(&json!({ "path": "." }), std::slice::from_ref(&cwd)).is_ok());
}

/// HTTP 端点:https 放行;明文 http 只允许回环;其它协议与非回环明文一律拒绝。
#[test]
fn http_endpoint_requires_tls_or_loopback() {
    assert!(validate_server_url("https://mcp.example.com/mcp").is_ok());
    assert!(validate_server_url("http://127.0.0.1:8931/mcp").is_ok());
    assert!(validate_server_url("http://localhost:3000").is_ok());
    assert!(validate_server_url("http://[::1]:8899/mcp").is_ok());

    assert!(validate_server_url("http://mcp.example.com/mcp").is_err());
    assert!(validate_server_url("http://192.168.1.10:8080/mcp").is_err());
    assert!(validate_server_url("http://0.0.0.0:8080").is_err());
    assert!(validate_server_url("ftp://example.com/mcp").is_err());
    assert!(validate_server_url("file:///c:/x").is_err());
    assert!(validate_server_url("").is_err());
    // URL 内嵌凭据:拒绝,避免令牌进入日志与审计
    assert!(validate_server_url("https://user:pass@mcp.example.com/mcp").is_err());
}

/// 自定义请求头:合法头放行;保留头、换行注入、非法名称一律拒绝。
#[test]
fn http_headers_reject_reserved_and_injection() {
    let mut ok = std::collections::HashMap::new();
    ok.insert("Authorization".to_string(), "Bearer abc".to_string());
    ok.insert("X-API-Key".to_string(), "k-1".to_string());
    assert!(validate_headers(&ok).is_ok());

    let mut reserved = std::collections::HashMap::new();
    reserved.insert("Content-Length".to_string(), "10".to_string());
    assert!(validate_headers(&reserved).is_err());

    let mut injected = std::collections::HashMap::new();
    injected.insert("X-A".to_string(), "a\r\nX-Evil: 1".to_string());
    assert!(validate_headers(&injected).is_err());

    let mut bad_name = std::collections::HashMap::new();
    bad_name.insert("Bad Header".to_string(), "v".to_string());
    assert!(validate_headers(&bad_name).is_err());
}
