//! M5 开发服务器进程监管器(§8.3)。
//!
//! - 从 ProjectProfile 的 dev/start 脚本启动进程,工作目录即项目根
//! - 进程输出写入有界环形缓冲(默认 64KB),前端按需拉取最后 N 行
//! - 状态:running / exited;就绪判定由前端用 dev_http_probe 做 HTTP 健康检查
//! - 禁止固定 sleep 后声称成功;端口冲突由健康检查暴露
//!
//! 安全边界:本监管器只负责用户明确启动的开发服务器,不替 Agent 自动执行任意命令。

use std::collections::HashMap;
use std::io::Read;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;

const OUTPUT_CAP_BYTES: usize = 64 * 1024;

#[derive(Debug, Clone, Serialize)]
pub struct DevServerStatus {
    pub id: String,
    pub cwd: String,
    pub command: String,
    pub expected_port: Option<u16>,
    pub pid: Option<u32>,
    pub running: bool,
    pub exit_code: Option<i32>,
    pub started_at_ms: i64,
    /// 最后 N 行输出(按需拉取)
    pub tail: Vec<String>,
}

struct DevServer {
    child: Mutex<Option<Child>>,
    output: Arc<Mutex<Vec<u8>>>,
    cwd: String,
    command: String,
    expected_port: Option<u16>,
    started_at_ms: i64,
}

static DEV_SERVERS: std::sync::LazyLock<Mutex<HashMap<String, DevServer>>> =
    std::sync::LazyLock::new(|| Mutex::new(HashMap::new()));

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// 终止开发服务器的唯一清理序列:先杀整棵进程树,再兜底 kill/wait。
///
/// 只 kill cmd 会让 node/pnpm 后代变成孤儿继续占端口(实测 EADDRINUSE),
/// 所以停止、同 id 重启、退出兜底都必须走这里。
async fn terminate_child(child: &mut Child) {
    crate::mcp::shell::kill_tree(child.id()).await;
    let _ = child.kill();
    let _ = child.wait();
}

/// 从注册表摘除并终止指定 id 的服务器。
async fn take_and_terminate(id: &str) -> Result<(), String> {
    let existing = {
        let mut servers = DEV_SERVERS.lock().map_err(|e| e.to_string())?;
        servers.remove(id)
    };
    if let Some(server) = existing {
        let child = server.child.lock().map(|mut g| g.take()).unwrap_or(None);
        if let Some(mut c) = child {
            terminate_child(&mut c).await;
        }
    }
    Ok(())
}

/// 启动一个开发服务器。`command` 是完整命令行(如 "pnpm dev" / "npm run dev")。
#[tauri::command]
pub async fn dev_server_start(
    id: String,
    cwd: String,
    command: String,
    expected_port: Option<u16>,
) -> Result<DevServerStatus, String> {
    // 同 id 已在运行则先停掉(避免僵尸重复)。清理序列见 terminate_child。
    take_and_terminate(&id).await?;

    let output_buf: Arc<Mutex<Vec<u8>>> = Arc::new(Mutex::new(Vec::new()));

    let mut cmd = build_shell_command(&command);
    cmd.current_dir(std::path::Path::new(&cwd))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .stdin(Stdio::null());

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("启动开发服务器失败: {e}"))?;
    let pid = child.id();

    // 后台线程收集 stdout/stderr 到有界缓冲(统一为 Box<dyn Read + Send>)
    let streams: Vec<Box<dyn Read + Send>> = vec![
        child
            .stdout
            .take()
            .map(|s| Box::new(s) as Box<dyn Read + Send>),
        child
            .stderr
            .take()
            .map(|s| Box::new(s) as Box<dyn Read + Send>),
    ]
    .into_iter()
    .flatten()
    .collect();
    for stream in streams {
        let buf = Arc::clone(&output_buf);
        std::thread::spawn(move || {
            let mut reader = stream;
            let mut tmp = [0u8; 2048];
            loop {
                match reader.read(&mut tmp) {
                    Ok(0) => break,
                    Ok(n) => {
                        let mut guard = buf.lock().unwrap();
                        guard.extend_from_slice(&tmp[..n]);
                        // 有界截断:保留末尾 OUTPUT_CAP_BYTES
                        if guard.len() > OUTPUT_CAP_BYTES {
                            let drop_n = guard.len() - OUTPUT_CAP_BYTES;
                            guard.drain(0..drop_n);
                        }
                    }
                    Err(_) => break,
                }
            }
        });
    }

    let server = DevServer {
        child: Mutex::new(Some(child)),
        output: output_buf,
        cwd: cwd.clone(),
        command: command.clone(),
        expected_port,
        started_at_ms: now_ms(),
    };

    let mut servers = DEV_SERVERS.lock().map_err(|e| e.to_string())?;
    servers.insert(id.clone(), server);

    Ok(DevServerStatus {
        id,
        cwd,
        command,
        expected_port,
        pid: Some(pid),
        running: true,
        exit_code: None,
        started_at_ms: now_ms(),
        tail: vec![],
    })
}

/// 停止指定开发服务器。
///
/// 走进程树终止:仅 `child.kill()` 只杀 cmd.exe,`node`/`pnpm` 后代仍占用端口。
#[tauri::command]
pub async fn dev_server_stop(id: String) -> Result<(), String> {
    take_and_terminate(&id).await
}

/// 应用退出时的兜底回收:摘除全部开发服务器并终止进程树。
///
/// 由 `lib.rs` 的 `RunEvent::Exit` 调用;不做这一步时退出应用会留下监听端口的
/// node 后代进程。
pub(crate) fn shutdown_all_dev_servers() {
    let servers: Vec<DevServer> = match DEV_SERVERS.lock() {
        Ok(mut m) => m.drain().map(|(_, s)| s).collect(),
        Err(_) => return,
    };
    if servers.is_empty() {
        return;
    }
    tauri::async_runtime::block_on(async {
        for server in servers {
            let child = server.child.lock().map(|mut g| g.take()).unwrap_or(None);
            if let Some(mut c) = child {
                terminate_child(&mut c).await;
            }
        }
    });
}

/// 查询单个服务器状态 + 最后 tail_lines 行输出。
#[tauri::command]
pub fn dev_server_status(id: String, tail_lines: Option<usize>) -> Result<DevServerStatus, String> {
    let servers = DEV_SERVERS.lock().map_err(|e| e.to_string())?;
    let server = servers
        .get(&id)
        .ok_or_else(|| format!("服务器不存在: {id}"))?;
    Ok(snapshot(&id, server, tail_lines.unwrap_or(200)))
}

/// 列出所有已注册服务器状态。
#[tauri::command]
pub fn dev_server_list(tail_lines: Option<usize>) -> Vec<DevServerStatus> {
    let servers = match DEV_SERVERS.lock() {
        Ok(g) => g,
        Err(_) => return vec![],
    };
    let n = tail_lines.unwrap_or(50);
    servers.iter().map(|(id, s)| snapshot(id, s, n)).collect()
}

fn snapshot(id: &str, s: &DevServer, tail_lines: usize) -> DevServerStatus {
    let (running, exit_code, pid) = {
        let mut guard = s.child.lock().unwrap();
        match guard.as_mut() {
            Some(c) => {
                let exited = c.try_wait().ok().flatten();
                match exited {
                    Some(status) => (false, status.code(), Some(c.id())),
                    None => (true, None, Some(c.id())),
                }
            }
            None => (false, None, None),
        }
    };
    let tail = {
        let guard = s.output.lock().unwrap();
        let text = String::from_utf8_lossy(&guard).to_string();
        let mut lines: Vec<String> = text.lines().map(|l| l.to_string()).collect();
        if lines.len() > tail_lines {
            lines.drain(0..lines.len() - tail_lines);
        }
        lines
    };
    DevServerStatus {
        id: id.to_string(),
        cwd: s.cwd.clone(),
        command: s.command.clone(),
        expected_port: s.expected_port,
        pid,
        running,
        exit_code,
        started_at_ms: s.started_at_ms,
        tail,
    }
}

/// 跨平台 shell 命令构造:Windows 走 cmd /C,*nix 走 sh -c。
fn build_shell_command(command: &str) -> Command {
    #[cfg(target_os = "windows")]
    {
        let mut c = Command::new("cmd.exe");
        c.arg("/C").arg(command);
        c
    }
    #[cfg(not(target_os = "windows"))]
    {
        let mut c = Command::new("sh");
        c.arg("-c").arg(command);
        c
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn free_port() -> u16 {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        l.local_addr().unwrap().port()
    }

    fn port_open(port: u16) -> bool {
        std::net::TcpStream::connect(("127.0.0.1", port)).is_ok()
    }

    fn node_available() -> bool {
        Command::new("node")
            .arg("--version")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }

    /// 停止必须杀掉整棵进程树:只 kill cmd 时 node 后代仍会占端口(实测缺陷)。
    #[tokio::test]
    async fn dev_server_stop_kills_grandchild() {
        if !node_available() {
            eprintln!("跳过: 环境没有 node");
            return;
        }
        let port = free_port();
        let script =
            std::env::temp_dir().join(format!("maf-devserver-test-{}.js", std::process::id()));
        {
            let mut f = std::fs::File::create(&script).unwrap();
            writeln!(
                f,
                "require('http').createServer((q,s)=>s.end('ok')).listen(Number(process.argv[2]),'127.0.0.1')"
            )
            .unwrap();
        }
        let cmd = format!("node {} {}", script.display(), port);
        let cwd = std::env::temp_dir().to_string_lossy().to_string();
        dev_server_start("t-tree".into(), cwd, cmd, Some(port))
            .await
            .unwrap();

        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
        while std::time::Instant::now() < deadline && !port_open(port) {
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        }
        assert!(port_open(port), "开发服务器应已监听端口 {port}");

        dev_server_stop("t-tree".into()).await.unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
        while std::time::Instant::now() < deadline && port_open(port) {
            tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        }
        let _ = std::fs::remove_file(&script);
        assert!(!port_open(port), "停止后 node 后代不应继续占用端口 {port}");
    }
}
