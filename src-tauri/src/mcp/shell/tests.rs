use std::path::Path;

use super::*;

#[tokio::test]
async fn unrestricted_executes_without_whitelist() {
    // 信任模式不校验白名单/解释器,直接执行;用 echo 验证执行通路
    let out = run_unrestricted(
        "echo",
        &["trust-ok".to_string()],
        None,
        None,
        ExecCtl::default(),
    )
    .await
    .expect("echo 必须执行成功");
    assert!(out.text.contains("trust-ok"), "实际输出:{}", out.text);
    assert!(out.success());
}

#[tokio::test]
async fn unrestricted_still_rejects_empty_command() {
    assert!(
        run_unrestricted("   ", &[], None, None, ExecCtl::default())
            .await
            .is_err()
    );
}

#[tokio::test]
async fn unrestricted_supports_full_line_command() {
    // 整行命令(含空格)→ cmd /c:此前必然 program not found
    let out = run_unrestricted("echo line-mode-ok", &[], None, None, ExecCtl::default())
        .await
        .expect("整行命令必须可执行");
    assert!(out.text.contains("line-mode-ok"), "实际输出:{}", out.text);
    assert!(out.success());
}

#[tokio::test]
async fn non_zero_exit_is_reported_as_failure() {
    let out = run_unrestricted("cmd /c exit 3", &[], None, None, ExecCtl::default())
        .await
        .expect("进程本身能启动");
    assert_eq!(out.exit_code, Some(3), "实际:{}", out.text);
    assert!(!out.success(), "非零退出必须判失败");
    assert!(out.text.contains("[exit=3"), "实际输出:{}", out.text);
}

#[tokio::test]
async fn empty_output_is_marked_explicitly() {
    let out = run_unrestricted("cmd /c exit 0", &[], None, None, ExecCtl::default())
        .await
        .expect("进程本身能启动");
    assert!(out.text.contains("(无输出)"), "实际输出:{}", out.text);
    assert!(out.success());
}

/// C2:仅单命令超时时保留进程,日志可从 0 轮询到终态。
#[cfg(windows)]
#[tokio::test]
async fn timeout_moves_command_to_background_and_polls_to_completion() {
    let ctl = ExecCtl {
        timeout_secs: Some(1),
        deadline: Some(std::time::Instant::now() + std::time::Duration::from_secs(20)),
        ..Default::default()
    };
    let out = run_unrestricted(
        "echo before & ping -n 4 127.0.0.1 > nul & echo after",
        &[],
        None,
        None,
        ctl,
    )
    .await
    .expect("前台超时必须成功移交后台");
    let task_id = out.task_id.clone().expect("转后台必须返回 task_id");
    assert!(out.timed_out && out.success(), "实际:{out:?}");
    assert!(out.text.contains("task_output") && out.text.contains("task_stop"));

    let mut cursor = 0;
    let mut collected = String::new();
    let mut status = TaskStatus::Running;
    let mut output_path = None;
    for _ in 0..100 {
        let page =
            super::background::output(&task_id, cursor, Some(1000)).expect("已注册任务必须可轮询");
        cursor = page.next_cursor;
        collected.push_str(&page.content);
        status = page.status;
        output_path = Some(page.output_path);
        if status != TaskStatus::Running {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    assert_eq!(status, TaskStatus::Exited(Some(0)), "后台任务未正常结束");
    assert!(
        collected.contains("before") && collected.contains("after"),
        "日志:{collected}"
    );
    if let Some(path) = output_path {
        std::fs::remove_file(path).ok();
    }
}

/// C2:task_stop 必须终止整个后台进程树,而不是仅修改任务状态。
#[cfg(windows)]
#[tokio::test]
async fn task_stop_terminates_background_process_tree() {
    let ctl = ExecCtl {
        timeout_secs: Some(1),
        deadline: Some(std::time::Instant::now() + std::time::Duration::from_secs(20)),
        ..Default::default()
    };
    let out = run_unrestricted(
        "echo before-stop & ping -n 30 127.0.0.1 > nul & echo after-stop",
        &[],
        None,
        None,
        ctl,
    )
    .await
    .expect("命令应先转入后台");
    let task_id = out.task_id.expect("缺少后台 task_id");
    let stopped = super::background::stop(&task_id)
        .await
        .expect("停止运行中任务");
    assert!(stopped.was_running);
    assert_eq!(stopped.status, TaskStatus::Stopped);

    // 若 cmd 或 ping 孙进程仍在运行,等待后会出现 after-stop 或任务终态被覆盖。
    tokio::time::sleep(std::time::Duration::from_millis(2500)).await;
    let page = super::background::output(&task_id, 0, None).expect("读取停止后的日志");
    assert_eq!(page.status, TaskStatus::Stopped);
    assert!(page.content.contains("before-stop"));
    assert!(
        !page.content.contains("after-stop"),
        "进程树未被停止: {}",
        page.content
    );
    std::fs::remove_file(page.output_path).ok();
}

/// C2:若超时来自本轮总预算耗尽,仍按原逻辑终止而非泄漏为后台任务。
#[cfg(windows)]
#[tokio::test]
async fn exhausted_budget_still_terminates_instead_of_backgrounding() {
    let ctl = ExecCtl {
        timeout_secs: Some(30),
        deadline: Some(std::time::Instant::now() + std::time::Duration::from_millis(100)),
        ..Default::default()
    };
    let err = run_unrestricted("ping -n 10 127.0.0.1 > nul", &[], None, None, ctl)
        .await
        .expect_err("预算耗尽必须终止命令");
    assert!(err.contains("总时长预算已耗尽"), "实际错误:{err}");
}

/// 交互式/常驻命令必须在启动前拒绝 —— 否则 GUI 子进程会永久挂死。
#[tokio::test]
async fn rejects_interactive_command() {
    for cmd in ["vim", "nano", "top", "gdb", "nohup", "tail -f x.log"] {
        let err = run_unrestricted(cmd, &[], None, None, ExecCtl::default())
            .await
            .expect_err("交互式命令必须被拒绝");
        assert!(err.contains("交互"), "`{cmd}` 实际错误:{err}");
    }
}

/// P0-B:用户取消必须在数秒内终止正在运行的命令(含进程树)。
#[cfg(windows)]
#[tokio::test]
async fn cancel_stops_running_command() {
    let flag = crate::cancel::CancelFlag::new();
    let f = flag.clone();
    tokio::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(150)).await;
        f.cancel();
    });
    let ctl = ExecCtl {
        cancel: Some(&flag),
        ..Default::default()
    };
    let started = std::time::Instant::now();
    // ping 不读 stdin(桌面 GUI 下 stdin 为 null,timeout 会立即退出)
    let r = run_unrestricted("cmd /c ping -n 10 127.0.0.1 > nul", &[], None, None, ctl).await;
    assert!(r.is_err(), "取消后必须返回错误");
    assert!(
        started.elapsed() < std::time::Duration::from_secs(3),
        "取消必须在 3s 内生效,实际 {:?}",
        started.elapsed()
    );
}

/// P0-B:本轮总预算已用尽时不再启动命令。
#[tokio::test]
async fn expired_deadline_skips_command() {
    let ctl = ExecCtl {
        deadline: Some(std::time::Instant::now() - std::time::Duration::from_secs(1)),
        ..Default::default()
    };
    let err = run_unrestricted("echo x", &[], None, None, ctl)
        .await
        .expect_err("预算用尽必须拒绝执行");
    assert!(err.contains("预算"), "实际错误:{err}");
}

#[tokio::test]
async fn huge_output_keeps_head_and_tail() {
    // 约 80KB 输出:必须保留头尾(尾部的错误/结果不能丢),中间标注省略
    let out = run_unrestricted(
        "cmd /c for /L %i in (1,1,8000) do @echo line%i",
        &[],
        None,
        None,
        ExecCtl::default(),
    )
    .await
    .expect("批量输出命令必须可执行");
    assert!(out.success(), "实际:{}", out.text);
    assert!(
        out.text.contains("line1"),
        "头部丢失:{}",
        out.text.chars().take(40).collect::<String>()
    );
    assert!(
        out.text.contains("line8000"),
        "尾部丢失(只保留头部会看不到最终结果)"
    );
    assert!(out.text.contains("省略中间"), "超限输出应显式标注省略");
    // P9:完整输出落盘,提示中给出可续读路径
    assert!(out.text.contains("[完整输出已保存]"), "实际:{}", out.text);
    let saved = out
        .text
        .lines()
        .find(|l| l.contains("[完整输出已保存]"))
        .and_then(|l| l.split("] ").nth(1))
        .map(|s| s.split('(').next().unwrap_or("").trim().to_string());
    if let Some(p) = saved {
        assert!(std::path::Path::new(&p).exists(), "落盘文件不存在: {p}");
    }
    // 正文本体受 MAX_OUTPUT_CHARS 约束;额外允许落盘路径提示(绝对路径长度)
    assert!(
        out.text.chars().count() <= MAX_OUTPUT_CHARS + 400,
        "输出必须被截断到上限附近,实际 {} 字符",
        out.text.chars().count()
    );
}

#[test]
fn parse_shell_args_coerces_types() {
    use serde_json::json;
    let (a, w) = parse_shell_args(Some(&json!(["status", "-s"])));
    assert_eq!(a, vec!["status", "-s"]);
    assert!(w.is_none());

    // 字符串形式不再静默丢弃
    let (a, w) = parse_shell_args(Some(&json!("status --short")));
    assert_eq!(a, vec!["status --short"]);
    assert!(w.is_some());

    // 数字按字符串接收
    let (a, _) = parse_shell_args(Some(&json!(["head", 20])));
    assert_eq!(a, vec!["head", "20"]);

    let (a, w) = parse_shell_args(None);
    assert!(a.is_empty() && w.is_none());
}

#[test]
fn cwd_defaults_to_workspace_and_allows_any_existing_dir() {
    let root = crate::fs::paths::default_workspace_root().expect("工作区根可用");
    // 缺省 → 工作区根(与 fs_* 对齐)
    let dir = resolve_cwd(None, &root).expect("默认 cwd 必须是工作区根");
    assert_eq!(dir, root);

    // 工作区内子目录
    let sub = root.join("cwd-test");
    std::fs::create_dir_all(&sub).expect("创建测试子目录");
    let dir = resolve_cwd(Some("cwd-test"), &root).expect("工作区内子目录应允许");
    assert!(dir.ends_with("cwd-test"));
    std::fs::remove_dir_all(&sub).ok();

    // 工作区外:不再设沙箱,任意已存在目录都允许
    let outside = std::env::temp_dir();
    let outside = outside.to_str().expect("临时目录可转字符串");
    assert!(
        resolve_cwd(Some(outside), &root).is_ok(),
        "无沙箱后工作区外 cwd 应允许"
    );
}

#[test]
fn decode_output_falls_back_to_gbk() {
    // UTF-8 优先:中文 UTF-8 必须原样解出
    assert_eq!(decode_output("中文".as_bytes()), "中文");
    // GBK(CP936):中 = D6 D0,文 = CE C4
    assert_eq!(decode_output(&[0xD6, 0xD0, 0xCE, 0xC4]), "中文");
}

fn args(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

#[test]
fn rejects_interpreters_even_without_metachars() {
    for cmd in ["python", "node", "pwsh", "cmd"] {
        let err = validate(cmd, &args(&["-c", "print(1)"]), Path::new("."))
            .expect_err("解释器必须被拒绝");
        assert!(err.contains("解释器"), "实际错误:{err}");
    }
}

#[test]
fn rejects_non_whitelisted() {
    assert!(validate("rm", &args(&["-rf", "/"]), Path::new(".")).is_err());
    assert!(validate("git", &args(&["push"]), Path::new(".")).is_err());
    assert!(validate("git", &args(&["status"]), Path::new(".")).is_ok());
}

#[test]
fn rejects_metachars() {
    assert!(validate("dir", &args(&["&", "calc"]), Path::new(".")).is_err());
    assert!(validate("echo", &args(&["a > b"]), Path::new(".")).is_err());
}

#[test]
fn allows_path_outside_root() {
    let root = std::env::current_dir().unwrap();
    let outside = if cfg!(windows) {
        "C:\\Windows\\win.ini"
    } else {
        "/etc/passwd"
    };
    // 无沙箱:工作区外的路径参数不再被拒绝
    assert!(validate("type", &args(&[outside]), &root).is_ok());
}

#[test]
fn allows_dotenv_and_any_path_inside_root() {
    let root = std::env::current_dir().unwrap();
    // 已取消敏感文件黑名单:`.env` 等文件名不再被拦截
    assert!(validate("type", &args(&[".env"]), &root).is_ok());
}

#[test]
fn allows_relative_path_inside_root() {
    let root = std::env::current_dir().unwrap();
    assert!(validate("ls", &args(&["."]), &root).is_ok());
    assert!(validate("grep", &args(&["TODO", "."]), &root).is_ok());
}
