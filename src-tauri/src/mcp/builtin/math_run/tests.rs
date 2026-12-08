// `math_run` 单测：参数夹紧、工作区越界、runner 生成、输出截断、种子复现、
// 非零退出、超时终止、连续失败上限。需要本机 Python 的用例在缺失时自动跳过。

use super::*;
use serde_json::json;

struct TempRoot(std::path::PathBuf);

impl TempRoot {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "myagent-math-run-{}-{}",
            std::process::id(),
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&path).expect("创建临时工作区");
        Self(path)
    }
    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempRoot {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn raw(args: Value, limits: Limits) -> RawRequest {
    parse_request(&args, limits).expect("参数应合法")
}

/// 输出上限压到 32 字符，用于验证截断落盘；超时仍保持宽松。
fn small_output_limits() -> Limits {
    Limits {
        min_timeout_secs: 5,
        max_timeout_secs: 60,
        min_output_chars: 32,
        max_output_chars: 32,
    }
}

/// 超时压到 1 秒，用于验证超时即终止。
fn fast_timeout_limits() -> Limits {
    Limits {
        min_timeout_secs: 1,
        max_timeout_secs: 1,
        min_output_chars: MIN_OUTPUT_CHARS,
        max_output_chars: MAX_OUTPUT_CHARS,
    }
}

fn run_code(
    root: &Path,
    code: &str,
    seed: u64,
    timeout_secs: u64,
    limits: Limits,
) -> (String, bool) {
    let args = json!({
        "code": code,
        "seed": seed,
        "timeout_secs": timeout_secs,
        "max_output_chars": 20_000,
    });
    let raw = raw(args, limits);
    tokio::runtime::Runtime::new()
        .unwrap()
        .block_on(execute_plan(root, raw, None, ExecCtl::default()))
}

#[test]
fn parse_defaults_and_clamps_to_public_range() {
    let parsed = raw(json!({ "code": "print(1)" }), Limits::default());
    assert_eq!(parsed.language, Language::Python);
    assert_eq!(parsed.seed, 0);
    assert_eq!(parsed.timeout_secs, DEFAULT_TIMEOUT_SECS);
    assert_eq!(parsed.max_output_chars, DEFAULT_MAX_OUTPUT_CHARS);

    let parsed = raw(
        json!({
            "script_path": "a.py",
            "language": "R",
            "seed": 7,
            "timeout_secs": 5,
            "max_output_chars": 1
        }),
        Limits::default(),
    );
    assert_eq!(parsed.language, Language::R);
    assert_eq!(parsed.seed, 7);
    assert_eq!(parsed.timeout_secs, MIN_TIMEOUT_SECS);
    assert_eq!(parsed.max_output_chars, MIN_OUTPUT_CHARS);

    let parsed = raw(
        json!({ "code": "x", "timeout_secs": 9999, "max_output_chars": 99999 }),
        Limits::default(),
    );
    assert_eq!(parsed.timeout_secs, MAX_TIMEOUT_SECS);
    assert_eq!(parsed.max_output_chars, MAX_OUTPUT_CHARS);
}

#[test]
fn parse_rejects_both_or_neither_script_source() {
    let error = parse_request(&json!({}), Limits::default()).unwrap_err();
    assert!(error.contains("script_path 或 code"), "实际错误:{error}");
    let error = parse_request(
        &json!({ "code": "x", "script_path": "a.py" }),
        Limits::default(),
    )
    .unwrap_err();
    assert!(error.contains("二选一"), "实际错误:{error}");
}

#[test]
fn parse_rejects_bad_types_language_and_seed() {
    assert!(parse_request(&json!({ "code": "x", "language": 1 }), Limits::default()).is_err());
    let error = parse_request(
        &json!({ "code": "x", "language": "julia" }),
        Limits::default(),
    )
    .unwrap_err();
    assert!(error.contains("python/r"), "实际错误:{error}");
    assert!(parse_request(&json!({ "code": "x", "seed": -1 }), Limits::default()).is_err());
    let error = parse_request(
        &json!({ "code": "x", "seed": 4_294_967_296u64 }),
        Limits::default(),
    )
    .unwrap_err();
    assert!(error.contains("超出范围"), "实际错误:{error}");
    assert!(
        parse_request(
            &json!({ "code": "x", "inputs": "a.csv" }),
            Limits::default()
        )
        .is_err()
    );
    assert!(
        parse_request(
            &json!({ "code": "x", "timeout_secs": "30" }),
            Limits::default()
        )
        .is_err()
    );
}

#[test]
fn prepare_rejects_paths_outside_workspace() {
    let root = TempRoot::new();
    let outside =
        std::env::temp_dir().join(format!("myagent-math-outside-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&outside).unwrap();
    let script = outside.join("s.py");
    std::fs::write(&script, "print(1)").unwrap();

    let parsed = raw(
        json!({ "script_path": script.display().to_string() }),
        Limits::default(),
    );
    let error = prepare(root.path(), parsed).unwrap_err();
    assert!(error.contains("不在项目工作区"), "实际错误:{error}");

    std::fs::write(root.path().join("in.csv"), "a\n1\n").unwrap();
    let parsed = raw(
        json!({ "code": "print(1)", "inputs": [script.display().to_string()] }),
        Limits::default(),
    );
    let error = prepare(root.path(), parsed).unwrap_err();
    assert!(error.contains("不在项目工作区"), "实际错误:{error}");

    std::fs::remove_dir_all(&outside).ok();
}

#[test]
fn prepare_writes_inline_script_runner_and_config() {
    if find_python().is_none() {
        return;
    }
    let root = TempRoot::new();
    std::fs::write(root.path().join("data.csv"), "x\n1\n").unwrap();
    let parsed = raw(
        json!({ "code": "print('hi')", "seed": 42, "inputs": ["data.csv"] }),
        Limits::default(),
    );
    let plan = prepare(root.path(), parsed).expect("准备应成功");

    assert!(plan.work_dir.starts_with(root.path().join(".math_run")));
    let script = std::fs::read_to_string(plan.work_dir.join("script.py")).unwrap();
    assert_eq!(script, "print('hi')");
    let runner = std::fs::read_to_string(plan.work_dir.join("runner.py")).unwrap();
    assert!(runner.contains("socket.socket"), "runner 需拦截网络");
    assert!(runner.contains("MATH_RUN_OUT_DIR"), "runner 需暴露产物目录");

    let config: Value =
        serde_json::from_str(&std::fs::read_to_string(plan.work_dir.join("config.json")).unwrap())
            .unwrap();
    assert_eq!(config["seed"], 42);
    assert_eq!(config["inputs"].as_array().map(Vec::len), Some(1));
    assert_eq!(plan.seed, 42);
    assert_eq!(plan.language, Language::Python);
}

#[test]
fn truncate_body_keeps_head_tail_and_spills_full_log() {
    let dir = std::env::temp_dir().join(format!("myagent-math-trunc-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    let body = format!("HEAD{}TAIL", "x".repeat(500));
    let echoed = format!("[exit=0 · 1ms · cwd=?] python runner.py\n{body}");

    let (out, note) = truncate_body(&dir, &echoed, 32);
    assert!(out.starts_with("HEAD"), "应保留开头:{out}");
    assert!(out.ends_with("TAIL"), "应保留结尾:{out}");
    assert!(out.contains("省略中间"), "应有省略标记:{out}");
    assert!(note.unwrap().contains("输出已截断"));
    let saved = std::fs::read_to_string(dir.join("output.log")).unwrap();
    assert_eq!(saved, body, "落盘内容必须是完整正文");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn python_runs_are_seed_deterministic() {
    if find_python().is_none() {
        return;
    }
    let root = TempRoot::new();
    let code = "import random\nprint('VALUE=%.10f' % random.random())";
    let (first, ok_first) = run_code(root.path(), code, 42, 30, Limits::default());
    let (second, ok_second) = run_code(root.path(), code, 42, 30, Limits::default());
    assert!(ok_first && ok_second, "运行失败:\n{first}\n{second}");
    assert!(first.contains("status=ok"), "{first}");
    let value = |text: &str| {
        text.lines()
            .find(|line| line.starts_with("VALUE="))
            .map(str::to_string)
    };
    assert!(value(&first).is_some(), "缺少输出:{first}");
    assert_eq!(value(&first), value(&second), "同种子应得到相同结果");
}

#[test]
fn python_non_zero_exit_is_reported_as_failed() {
    if find_python().is_none() {
        return;
    }
    let root = TempRoot::new();
    let (out, ok) = run_code(root.path(), "raise SystemExit(3)", 0, 30, Limits::default());
    assert!(!ok);
    assert!(out.contains("status=failed"), "{out}");
    assert!(out.contains("exit_code=3"), "{out}");
}

#[test]
fn python_output_truncates_and_spills_full_log() {
    if find_python().is_none() {
        return;
    }
    let root = TempRoot::new();
    let (out, ok) = run_code(
        root.path(),
        "print('x' * 4000)",
        0,
        30,
        small_output_limits(),
    );
    assert!(ok, "{out}");
    assert!(out.contains("[输出已截断]"), "{out}");
    let log = std::fs::read_dir(root.path().join(".math_run"))
        .unwrap()
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path().join("output.log"))
        .find(|path| path.is_file())
        .expect("应生成 output.log");
    assert!(
        std::fs::read_to_string(log).unwrap().chars().count() >= 4_000,
        "output.log 必须是完整输出"
    );
}

#[test]
fn python_timeout_kills_the_process_tree() {
    if find_python().is_none() {
        return;
    }
    let root = TempRoot::new();
    let (out, ok) = run_code(
        root.path(),
        "import time\ntime.sleep(20)",
        0,
        1,
        fast_timeout_limits(),
    );
    assert!(!ok);
    assert!(out.contains("status=failed"), "{out}");
    assert!(out.contains("timed_out=true"), "{out}");
    assert!(out.contains("已终止进程树"), "{out}");
}

#[test]
fn same_script_failure_caps_after_three_attempts() {
    if find_python().is_none() {
        return;
    }
    let root = TempRoot::new();
    // 用 uuid 保证脚本标识唯一，避免与其它用例共享失败计数。
    let code = format!("import sys\nsys.exit(7)  # {}", uuid::Uuid::new_v4());
    for _ in 0..3 {
        let (out, ok) = run_code(root.path(), &code, 0, 30, Limits::default());
        assert!(!ok, "脚本应失败:{out}");
        assert!(out.contains("status=failed"), "{out}");
    }
    let (out, ok) = run_code(root.path(), &code, 0, 30, Limits::default());
    assert!(!ok);
    assert!(out.contains("status=rejected"), "{out}");
    assert!(out.contains("连续失败 3 次"), "{out}");
}
