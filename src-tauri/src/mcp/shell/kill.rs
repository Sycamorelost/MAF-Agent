//! 终止命令进程树:仅 `child.kill()` 会留下 npm/node 等后代进程,继续占用管道或端口。
//!
//! 全部通过异步子进程执行,避免 taskkill / kill 阻塞 tokio worker。

/// 杀掉整个进程树(总预算耗尽、后台停止与用户取消都走这里)。
#[cfg(windows)]
pub(crate) async fn kill_tree(pid: u32) {
    if pid == 0 {
        return;
    }
    let _ = tokio::process::Command::new("taskkill")
        .args(["/T", "/F", "/PID", &pid.to_string()])
        .creation_flags(0x0800_0000)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .await;
}

#[cfg(not(windows))]
pub(crate) async fn kill_tree(pid: u32) {
    if pid == 0 {
        return;
    }
    let pid = pid.to_string();
    // 先礼后兵:TERM → 50ms → KILL
    let _ = tokio::process::Command::new("kill")
        .args(["-TERM", &pid])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .await;
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    let _ = tokio::process::Command::new("kill")
        .args(["-KILL", &pid])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .await;
}
