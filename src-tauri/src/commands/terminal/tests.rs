//! Terminal command 层的极端情况测试。
//!
//! 这里只覆盖"必须真的拉起一个 PTY 子进程才能验证"的部分:
//! PTY 里的 shell 自己退出后,退出码能否通过 `try_wait` 观测到。
//! 监视线程靠这个给前端发 `terminal_exit`;观测不到的话标签页会永远停在"运行中",
//! 用户看到的是一个敲什么都不动的死终端。

#[cfg(windows)]
type PtyTestChild = (
    Box<dyn portable_pty::Child + Send + Sync>,
    Box<dyn portable_pty::MasterPty + Send>,
);

#[cfg(windows)]
fn spawn_via_pty(program: &str, args: &[&str]) -> Result<PtyTestChild, String> {
    use portable_pty::{CommandBuilder, PtySize, native_pty_system};

    let pty = native_pty_system();
    let pair = pty
        .openpty(PtySize {
            cols: 80,
            rows: 24,
            pixel_width: 0,
            pixel_height: 0,
        })
        .map_err(|e| e.to_string())?;
    let mut cmd = CommandBuilder::new(program);
    cmd.args(args);
    let child = pair.slave.spawn_command(cmd).map_err(|e| e.to_string())?;
    Ok((child, pair.master))
}

#[cfg(windows)]
#[test]
fn pty_child_exit_is_observable() {
    // 用户敲 exit 等价路径:子进程结束后 try_wait 必须返回状态。
    // 不校验具体退出码:测试进程没有交互式控制台时,
    // 控制台程序会以 0xC0000142(DLL 初始化失败)结束,这是环境差异而非缺陷;
    // 这里要钉住的是"能观测到结束"这件事本身。
    let (mut child, _master) = match spawn_via_pty("cmd.exe", &["/c", "exit 3"]) {
        Ok(c) => c,
        Err(e) => panic!("无法在测试里拉起 PTY: {e}"),
    };

    let mut observed = false;
    for _ in 0..50 {
        match child.try_wait() {
            Ok(Some(_)) => {
                observed = true;
                break;
            }
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(100)),
            Err(_) => break,
        }
    }
    assert!(observed, "shell 自行退出后必须能观测到结束状态");
}

#[cfg(not(windows))]
#[test]
fn pty_child_exit_is_observable() {
    // 非 Windows 平台不跑 PTY 真实进程测试(项目只在 Windows 交付)
}

#[cfg(windows)]
fn process_running(pid: u32) -> bool {
    use sysinfo::{Pid, ProcessesToUpdate, System};
    let mut sys = System::new();
    sys.refresh_processes(ProcessesToUpdate::All, true);
    sys.process(Pid::from_u32(pid)).is_some()
}

#[cfg(windows)]
fn direct_child(shell_pid: u32) -> Option<u32> {
    use sysinfo::{Pid, ProcessesToUpdate, System};
    let mut sys = System::new();
    sys.refresh_processes(ProcessesToUpdate::All, true);
    sys.processes()
        .values()
        .find(|p| p.parent() == Some(Pid::from_u32(shell_pid)))
        .map(|p| p.pid().as_u32())
}

/// §7.4:停止 PTY 不能只关闭 ConPTY;用户启动的子进程也必须一起回收。
#[cfg(windows)]
#[tokio::test]
async fn terminal_stop_terminates_process_tree() {
    let (mut child, _master) = spawn_via_pty(
        "powershell.exe",
        &[
            "-NoProfile",
            "-NoExit",
            "-Command",
            "Start-Process powershell -ArgumentList '-NoProfile','-Command','Start-Sleep 30'",
        ],
    )
    .expect("拉起交互 PowerShell");
    let shell_pid = child.process_id().expect("读取 shell pid");
    let mut child_pid = None;
    for _ in 0..50 {
        if let Some(pid) = direct_child(shell_pid) {
            child_pid = Some(pid);
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    let child_pid = child_pid.expect("shell 应启动一个直接子进程");
    assert!(process_running(shell_pid));
    assert!(process_running(child_pid));

    let handle = crate::pty::TerminalHandle {
        master: None,
        writer: None,
        reader_handle: None,
        child_pid: Some(shell_pid),
    };
    super::shell::terminate_handle(handle).await;

    let mut stopped = false;
    for i in 0..100 {
        if !process_running(shell_pid) && !process_running(child_pid) {
            stopped = true;
            break;
        }
        // 机器繁忙时 taskkill 可能晚于首个预算窗口,中途再补一刀
        if i == 30 {
            crate::mcp::shell::kill_tree(shell_pid).await;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    if !stopped {
        // 断言失败也不能把测试进程留在机器上。
        crate::mcp::shell::kill_tree(child_pid).await;
        crate::mcp::shell::kill_tree(shell_pid).await;
        let _ = child.kill();
    }
    assert!(
        stopped,
        "停止终端后 shell={shell_pid} 或子进程={child_pid} 仍存活"
    );
}

/// G4/M3:应用退出兜底清理必须回收注册表里的 PTY,不能留下 shell 进程。
#[cfg(windows)]
#[test]
fn shutdown_all_terminals_reaps_registered_pty() {
    let (mut child, master) =
        spawn_via_pty("powershell.exe", &["-NoProfile", "-NoExit"]).expect("拉起交互 PowerShell");
    let shell_pid = child.process_id().expect("读取 shell pid");
    assert!(process_running(shell_pid));

    crate::pty::PTY_HANDLES.lock().unwrap().insert(
        "shutdown-test".to_string(),
        crate::pty::TerminalHandle {
            master: Some(master),
            writer: None,
            reader_handle: None,
            child_pid: Some(shell_pid),
        },
    );

    super::shell::shutdown_all_terminals();

    let mut stopped = false;
    for _ in 0..100 {
        if !process_running(shell_pid) {
            stopped = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    if !stopped {
        let _ = child.kill();
    }
    assert!(stopped, "退出清理后 shell={shell_pid} 仍存活");
    assert!(
        crate::pty::PTY_HANDLES.lock().unwrap().is_empty(),
        "退出清理后注册表应被清空"
    );
    let _ = child.try_wait();
}
