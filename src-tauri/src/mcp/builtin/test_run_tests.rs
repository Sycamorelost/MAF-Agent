use super::*;
use serde_json::json;

struct Project(std::path::PathBuf);
impl Project {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "myagent-test-run-{}-{}", std::process::id(), uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&path).expect("创建临时项目");
        Self(path)
    }
    fn write(&self, name: &str, content: &str) {
        let path = self.0.join(name);
        if let Some(parent) = path.parent() { std::fs::create_dir_all(parent).unwrap(); }
        std::fs::write(path, content).expect("写入测试 manifest");
    }
}
impl Drop for Project {
    fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); }
}

fn strings(items: &[&str]) -> Vec<String> { items.iter().map(|s| s.to_string()).collect() }
fn failure_key(name: &str) -> FailureKey {
    FailureKey {
        session: Some("session-a".into()), cwd: PathBuf::from("project"), runner: Runner::Cargo,
        kind: Kind::Test, args: strings(&[name]),
    }
}

#[test]
fn detects_npm_and_appends_fixed_test_args() {
    let project = Project::new();
    project.write("package.json", r#"{"scripts":{"test":"vitest run","check":"tsc","build":"vite build"}}"#);
    assert_eq!(select_runner(&project.0, Runner::Auto), Ok(Runner::Npm));
    let spec = command_for(&project.0, Runner::Npm, Kind::Test, &strings(&["--", "--runInBand"])).unwrap();
    assert_eq!(spec.program, if cfg!(windows) { "npm.cmd" } else { "npm" });
    assert_eq!(spec.argv, strings(&["test", "--", "--runInBand"]));
    assert!(spec.line().contains("test -- --runInBand"));
}

#[test]
fn npm_missing_script_gives_actionable_error() {
    let project = Project::new();
    project.write("package.json", r#"{"scripts":{"test":"node test.js"}}"#);
    let error = command_for(&project.0, Runner::Npm, Kind::Check, &[]).unwrap_err();
    assert!(error.contains("scripts.check"), "实际错误:{error}");
    assert!(error.contains("test"), "应列出可用脚本:{error}");
    project.write("no-scripts/package.json", r#"{"name":"demo"}"#);
    let error = command_for(&project.0.join("no-scripts"), Runner::Npm, Kind::Test, &[]).unwrap_err();
    assert!(error.contains("scripts.test"));
}

#[test]
fn cargo_detection_and_all_kind_mappings() {
    let project = Project::new();
    project.write("Cargo.toml", "[package]\nname='demo'\nversion='0.1.0'\n");
    assert_eq!(select_runner(&project.0, Runner::Auto), Ok(Runner::Cargo));
    for (kind, subcommand) in [(Kind::Test, "test"), (Kind::Check, "check"), (Kind::Build, "build")] {
        let spec = command_for(&project.0, Runner::Cargo, kind, &[]).unwrap();
        assert_eq!(spec.program, "cargo");
        assert_eq!(spec.argv, strings(&[subcommand]));
    }
}

#[test]
fn pytest_detection_requires_marker_and_python_source() {
    for marker in ["pyproject.toml", "setup.py", "requirements.txt"] {
        let project = Project::new();
        project.write(marker, "");
        if marker != "setup.py" {
            assert!(detected_runners(&project.0).is_empty(), "只有 {marker} 不足以识别 pytest");
        }
        project.write("src/pkg/test_sample.py", "def test_ok(): pass\n");
        assert_eq!(select_runner(&project.0, Runner::Auto), Ok(Runner::Pytest));
        let spec = command_for(&project.0, Runner::Pytest, Kind::Test, &strings(&["-k", "ok"])).unwrap();
        assert_eq!(spec.program, "python");
        assert_eq!(spec.argv, strings(&["-m", "pytest", "-q", "-k", "ok"]));
    }
}

#[test]
fn go_detection_and_all_kind_mappings() {
    let project = Project::new();
    project.write("go.mod", "module example.test/demo\n");
    assert_eq!(select_runner(&project.0, Runner::Auto), Ok(Runner::Go));
    for (kind, subcommand) in [(Kind::Test, "test"), (Kind::Check, "vet"), (Kind::Build, "build")] {
        let spec = command_for(&project.0, Runner::Go, kind, &[]).unwrap();
        assert_eq!(spec.program, "go");
        assert_eq!(spec.argv, strings(&[subcommand, "./..."]));
    }
}

#[test]
fn explicit_runner_wins_and_auto_priority_is_deterministic() {
    let project = Project::new();
    project.write("package.json", r#"{"scripts":{"test":"true"}}"#);
    project.write("Cargo.toml", "");
    project.write("go.mod", "");
    project.write("pyproject.toml", "");
    project.write("main.py", "");
    assert_eq!(detected_runners(&project.0), vec![Runner::Npm, Runner::Cargo, Runner::Pytest, Runner::Go]);
    assert_eq!(select_runner(&project.0, Runner::Auto), Ok(Runner::Npm));
    let spec = command_for(&project.0, select_runner(&project.0, Runner::Cargo).unwrap(), Kind::Test, &[]).unwrap();
    assert_eq!(spec.program, "cargo");
    assert!(command_for(&project.0, Runner::Pytest, Kind::Check, &[]).unwrap_err().contains("不适用"));
}

#[test]
fn request_rejects_arbitrary_command_and_clamps_timeout() {
    let default = parse_request(&json!({})).unwrap();
    assert_eq!(default.timeout_secs, 600);
    assert_eq!(default.kind.resolved(), Kind::Test);
    assert_eq!(parse_request(&json!({"timeout_secs": 9000})).unwrap().timeout_secs, 600);
    assert!(parse_request(&json!({"command": "rm -rf /"})).is_err());
    assert!(parse_request(&json!({"args": "--watch"})).is_err());
    assert!(parse_request(&json!({"args": ["-k", 3]})).is_err());
}

#[test]
fn summary_is_capped_and_keeps_tail_and_saved_path() {
    let raw = format!("[exit=1 · 2ms] cargo test\nHEAD{}\nTAIL\n[完整输出已保存] D:\\tmp\\full.log(9999 字符)", "中".repeat(6000));
    let (clean, hints) = clean_shell_output(&raw);
    let summary = summarize(&clean);
    assert!(summary.chars().count() <= 2048, "实际 {} 字符", summary.chars().count());
    assert!(summary.starts_with("HEAD"));
    assert!(summary.contains("省略中间"));
    assert!(summary.trim_end().ends_with("TAIL"), "必须保留尾部失败");
    assert_eq!(hints.len(), 1);
    let rendered = render("failed", Runner::Cargo, Kind::Test, 2, "cargo test", "exit_code=1", &raw);
    assert!(rendered.contains("D:\\tmp\\full.log"));
    assert!(rendered.chars().count() < 2400, "不得把 shell 长正文直接返回");
}

#[test]
fn outcome_maps_pass_fail_running_and_cancel() {
    let spec = CommandSpec { runner: Runner::Cargo, kind: Kind::Test, program: "cargo", argv: strings(&["test"]) };
    let passed = ShellOutcome { text: "[exit=0] cargo test\nok".into(), exit_code: Some(0), timed_out: false, task_id: None };
    let (text, ok) = format_outcome(passed, &spec, "cargo test", 5);
    assert!(ok && text.starts_with("[test_run] status=passed"));
    assert_eq!(text.lines().nth(1), Some("[command] cargo test"));

    let failed = ShellOutcome { text: "[exit=2] cargo test\nbad".into(), exit_code: Some(2), timed_out: false, task_id: None };
    let (text, ok) = format_outcome(failed, &spec, "cargo test", 5);
    assert!(!ok && text.contains("status=failed") && text.contains("exit_code=2"));

    let running = ShellOutcome { text: "已转后台".into(), exit_code: None, timed_out: true, task_id: Some("shell-123".into()) };
    let (text, ok) = format_outcome(running, &spec, "cargo test", 5);
    assert!(ok && text.contains("status=running"));
    assert!(text.contains("task_id=shell-123") && text.contains("task_output"));
    assert!(is_cancelled_error("命令已取消(用户停止生成)"));
    assert!(is_cancelled_error("本轮总时长预算已用尽,命令未执行"));
    assert!(!is_cancelled_error("启动命令失败"));
}

#[test]
fn failure_tracker_blocks_fourth_attempt_and_success_resets() {
    let mut tracker = FailureTracker::default();
    let same = failure_key("same");
    for expected in [false, false, true] {
        assert!(!tracker.is_blocked(&same), "前三次都应允许执行");
        tracker.note_failure(&same);
        assert_eq!(tracker.is_blocked(&same), expected);
    }
    let different = [
        failure_key("different"),
        FailureKey { session: Some("session-b".into()), ..same.clone() },
        FailureKey { cwd: PathBuf::from("other"), ..same.clone() },
        FailureKey { runner: Runner::Go, ..same.clone() },
        FailureKey { kind: Kind::Check, ..same.clone() },
    ];
    for key in different { assert!(!tracker.is_blocked(&key), "任一 key 字段不同都应独立计数"); }
    tracker.note_success(&same);
    assert!(!tracker.is_blocked(&same), "成功必须清零");
    assert!(!tracker.counts.contains_key(&same));
}

/// 真实跑一个零依赖 Cargo 项目,验证命令生成、进程执行、退出码与结构化结果全链路。
#[tokio::test]
async fn cargo_runner_executes_real_zero_dependency_project() {
    let project = Project::new();
    project.write(
        "Cargo.toml",
        "[package]\nname='test_run_fixture'\nversion='0.0.0'\nedition='2021'\n",
    );
    project.write("src/lib.rs", "#[cfg(test)] mod tests { #[test] fn pass() { assert_eq!(2 + 2, 4); } }\n");
    let (text, ok) = exec(
        &json!({
            "cwd": project.0.to_string_lossy(),
            "runner": "cargo",
            "kind": "test",
            "timeout_secs": 60
        }),
        None,
        crate::mcp::shell::ExecCtl::default(),
    )
    .await;
    assert!(ok, "真实 Cargo 测试应通过:{text}");
    assert!(text.starts_with("[test_run] status=passed"), "{text}");
    assert!(text.contains("[command] cargo test"), "{text}");
}

/// 真实 npm 失败必须保留退出码与错误摘要,供模型据此回修。
#[tokio::test]
async fn npm_runner_returns_actionable_failure_summary() {
    let project = Project::new();
    project.write("package.json", r#"{"scripts":{"test":"node test.js"}}"#);
    project.write(
        "test.js",
        "console.error('ASSERTION_FAILED: expected 2, received 3'); process.exit(7);\n",
    );
    let (text, ok) = exec(
        &json!({
            "cwd": project.0.to_string_lossy(),
            "runner": "npm",
            "kind": "test",
            "timeout_secs": 60
        }),
        None,
        crate::mcp::shell::ExecCtl::default(),
    )
    .await;
    assert!(!ok, "失败测试不得返回成功:{text}");
    assert!(text.starts_with("[test_run] status=failed"), "{text}");
    assert!(text.contains("exit_code=7"), "{text}");
    assert!(text.contains("[summary]"), "{text}");
    assert!(text.contains("ASSERTION_FAILED: expected 2, received 3"), "{text}");
}
