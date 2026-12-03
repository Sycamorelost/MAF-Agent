//! PTY Tauri commands —— 用户交互终端的唯一通道。
//!
//! 底层 PTY 实现在 crate::pty,这里只做参数解析 → 调用底层 → 返回结果。
//!
//! 安全(§7.1):
//! - 所有命令必须在 Tauri 权限系统里注册 terminal:* scope
//! - Agent shell_exec 走 commands::mcp::tools(另一条路径),完全不经过这里
//! - 前端只有 Terminal 面板组件能调用这些命令

use serde::{Deserialize, Serialize};
use tauri::Emitter;

use crate::pty::{
    PTY_HANDLES, ShellKind, TERMINAL_REGISTRY, TerminalExitEvent, TerminalHandle,
    TerminalOutputEvent, detect_windows_shells, resolve_shell_path,
};

// ============ Shell 探测 ============

#[derive(Debug, Clone, Serialize)]
pub struct ShellProfile {
    pub kind: String,
    pub path: String,
    pub available: bool,
}

#[tauri::command]
pub fn terminal_list_shells() -> Vec<ShellProfile> {
    // detect 只返回真实可用的 shell(含 WSL 发行版校验),这里不再二次探测
    detect_windows_shells()
        .into_iter()
        .map(|(kind, path)| ShellProfile {
            kind: match kind {
                ShellKind::Pwsh => "pwsh".to_string(),
                ShellKind::PowerShell => "powershell".to_string(),
                ShellKind::Cmd => "cmd".to_string(),
                ShellKind::GitBash => "git-bash".to_string(),
                ShellKind::Wsl => "wsl".to_string(),
                ShellKind::Custom => "custom".to_string(),
            },
            available: true,
            path,
        })
        .collect()
}

// ============ Terminal create ============

#[derive(Debug, Deserialize)]
pub struct TerminalCreateInput {
    #[serde(default = "default_shell")]
    pub shell: String,
    #[serde(default)]
    pub cwd: Option<String>,
    #[serde(default = "default_cols")]
    pub cols: u16,
    #[serde(default = "default_rows")]
    pub rows: u16,
    #[serde(default)]
    pub session_id: Option<String>,
}

fn default_shell() -> String {
    "powershell.exe".to_string()
}
fn default_cols() -> u16 {
    120
}
fn default_rows() -> u16 {
    40
}

#[derive(Debug, Clone, Serialize)]
pub struct TerminalCreateResult {
    pub terminal_id: String,
    pub cwd: String,
    pub shell: String,
    pub cols: u16,
    pub rows: u16,
}

/// §7.2:创建 PTY 会话,启动 shell,后台线程读取输出通过 event 推送。
#[tauri::command]
pub fn terminal_create(
    app: tauri::AppHandle,
    input: TerminalCreateInput,
) -> Result<TerminalCreateResult, String> {
    use portable_pty::{CommandBuilder, PtySize, native_pty_system};

    let pty_system = native_pty_system();
    let cols = input.cols.max(10);
    let rows = input.rows.max(5);
    let size = PtySize {
        cols,
        rows,
        pixel_width: 0,
        pixel_height: 0,
    };

    let cwd = input.cwd.clone().unwrap_or_else(|| {
        std::env::current_dir()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_else(|_| ".".to_string())
    });

    // 解析 shell 完整路径:带目录的候选(Git Bash)直接使用,其余交给 pty 统一 `where`
    let cmd_path = resolve_shell_path(&input.shell);

    let mut cmd_builder = CommandBuilder::new(&cmd_path);
    // Git Bash 需要登录交互参数,否则在 ConPTY 里起不来就退出
    if cmd_path.to_lowercase().ends_with("bash.exe") {
        cmd_builder.arg("--login");
        cmd_builder.arg("-i");
    }
    cmd_builder.cwd(std::path::Path::new(&cwd));

    let pair = pty_system
        .openpty(size)
        .map_err(|e| format!("openpty: {e}"))?;
    // 保留 child:后面要靠 try_wait 发现 shell 自己退出(用户敲 exit / 崩溃)
    let mut child = pair
        .slave
        .spawn_command(cmd_builder)
        .map_err(|e| format!("spawn: {e}"))?;
    let child_pid = child.process_id();
    std::thread::sleep(std::time::Duration::from_millis(100));

    let master = pair.master;
    let reader = master
        .try_clone_reader()
        .map_err(|e| format!("try_clone_reader: {e}"))?;
    let writer = master
        .take_writer()
        .map_err(|e| format!("take_writer: {e}"))?;

    // 生成 terminal_id
    let id = format!(
        "term-{}-{}",
        input
            .session_id
            .clone()
            .unwrap_or_else(|| "nosess".to_string()),
        uuid::Uuid::new_v4()
            .to_string()
            .split('-')
            .next()
            .unwrap_or("term")
    );

    // 注册 session 元数据
    let session = std::sync::Arc::new(crate::pty::TerminalSession::new(
        id.clone(),
        input.session_id.clone(),
        cwd.clone(),
        input.shell.clone(),
    ));
    TERMINAL_REGISTRY.insert(session);

    // 后台线程:读 PTY output → 写有界日志 + emit event
    let app_clone = app.clone();
    let sid = id.clone();
    let reader_handle = std::thread::spawn(move || {
        let mut buf = [0u8; 4096];
        let mut reader = reader;
        use std::io::Read;
        loop {
            let n = reader.read(&mut buf);
            match n {
                Ok(0) => break,
                Ok(n) => {
                    let seq = TERMINAL_REGISTRY.next_seq(&sid);
                    let event = TerminalOutputEvent {
                        terminal_id: sid.clone(),
                        seq,
                        data: String::from_utf8_lossy(&buf[..n]).to_string(),
                    };
                    // 先落日志再推送:重连回放时不会漏掉"已发出但前端未收到"的块
                    if let Some(session) = TERMINAL_REGISTRY.get(&sid) {
                        session.push_output(event.clone());
                    }
                    let _ = app_clone.emit("terminal_output", event);
                }
                Err(_) => break,
            }
        }
    });

    // 注册 PTY handle。先落 handle 再起监视线程:否则"起来就退出"的 shell
    // 会让监视线程的 remove 扑空,handle 永久残留在表里。
    {
        let mut handles = PTY_HANDLES.lock().map_err(|e| e.to_string())?;
        handles.insert(
            id.clone(),
            TerminalHandle {
                master: Some(master),
                writer: Some(writer),
                reader_handle: Some(reader_handle),
                child_pid,
            },
        );
    }

    // 监视线程:shell 自己退出(用户敲 exit / 崩溃)时回填退出码并通知前端。
    // 缺了这一步的后果:标签页永远停在"运行中",前端收不到 terminal_exit,
    // 用户看到的是一个敲什么都不动的死终端,只能靠"停止"擦屁股。
    let watch_app = app.clone();
    let watch_sid = id.clone();
    std::thread::spawn(move || {
        loop {
            match child.try_wait() {
                Ok(Some(status)) => {
                    let code = status.exit_code() as i32;
                    // 已被 terminal_stop 摘除时不再重复通知(否则前端会二次标记退出)
                    if let Some(s) = TERMINAL_REGISTRY.get(&watch_sid) {
                        s.mark_exited(Some(code));
                        let _ = watch_app.emit(
                            "terminal_exit",
                            TerminalExitEvent {
                                terminal_id: watch_sid.clone(),
                                exit_code: Some(code),
                            },
                        );
                    }
                    // 进程已结束:释放 master/writer,避免句柄长期堆积
                    if let Ok(mut handles) = PTY_HANDLES.lock()
                        && let Some(mut h) = handles.remove(&watch_sid)
                    {
                        h.shutdown();
                    }
                    break;
                }
                Ok(None) => std::thread::sleep(std::time::Duration::from_millis(200)),
                Err(_) => break,
            }
        }
    });

    Ok(TerminalCreateResult {
        terminal_id: id,
        cwd,
        shell: input.shell,
        cols,
        rows,
    })
}

// ============ Terminal input ============

#[derive(Debug, Deserialize)]
pub struct TerminalInput {
    pub terminal_id: String,
    pub data: String,
}

#[tauri::command]
pub fn terminal_input(input: TerminalInput) -> Result<(), String> {
    let mut handles = PTY_HANDLES.lock().map_err(|e| e.to_string())?;
    let h = handles
        .get_mut(&input.terminal_id)
        .ok_or_else(|| "终端不存在".to_string())?;
    let writer = h
        .writer
        .as_mut()
        .ok_or_else(|| "终端 writer 已关闭".to_string())?;
    writer
        .write_all(input.data.as_bytes())
        .map_err(|e| e.to_string())
}

// ============ Terminal resize ============

#[derive(Debug, Deserialize)]
pub struct TerminalResize {
    pub terminal_id: String,
    pub cols: u16,
    pub rows: u16,
}

#[tauri::command]
pub fn terminal_resize(input: TerminalResize) -> Result<(), String> {
    use portable_pty::PtySize;
    let handles = PTY_HANDLES.lock().map_err(|e| e.to_string())?;
    let h = handles
        .get(&input.terminal_id)
        .ok_or_else(|| "终端不存在".to_string())?;
    let master = h.master.as_ref().ok_or_else(|| "终端已关闭".to_string())?;
    master
        .resize(PtySize {
            cols: input.cols.max(10),
            rows: input.rows.max(5),
            pixel_width: 0,
            pixel_height: 0,
        })
        .map_err(|e| e.to_string())
}

// ============ Terminal stop/close ============

/// 停止共用的真实清理路径:先杀进程树,再关闭 ConPTY 并有界等待 reader。
/// 单独 `shutdown()` 仍用于 shell 自然退出,此时不能拿已退出的 pid 再调 taskkill。
pub(super) async fn terminate_handle(mut h: TerminalHandle) {
    if let Some(pid) = h.child_pid {
        crate::mcp::shell::kill_tree(pid).await;
    }
    let _joined = tauri::async_runtime::spawn_blocking(move || {
        // 顺序至关重要:writer EOF → master 关闭 → reader 自然退出
        h.shutdown();
        h.join_reader(std::time::Duration::from_millis(2000));
    })
    .await;
}

/// 停止终端。真正清理走异步进程树终止与阻塞线程池,join 卡住也不会冻结窗口。
#[tauri::command]
pub async fn terminal_stop(app: tauri::AppHandle, terminal_id: String) -> Result<(), String> {
    let id = terminal_id.clone();
    let handle = tauri::async_runtime::spawn_blocking(move || {
        PTY_HANDLES.lock().ok().and_then(|mut h| h.remove(&id))
    })
    .await
    .ok()
    .flatten();
    if let Some(h) = handle {
        terminate_handle(h).await;
    }

    let exit_code = TERMINAL_REGISTRY
        .get(&terminal_id)
        .and_then(|s| *s.exit_code.lock().unwrap());
    TERMINAL_REGISTRY.remove(&terminal_id);

    let _ = app.emit(
        "terminal_exit",
        TerminalExitEvent {
            terminal_id: terminal_id.clone(),
            exit_code,
        },
    );

    // 进程已摘除、master 已关闭,UI 可以继续;reader 线程超时属可容忍残留
    Ok(())
}

#[tauri::command]
pub fn terminal_list() -> Vec<crate::pty::TerminalSummary> {
    TERMINAL_REGISTRY.list()
}

/// 应用退出时的兜底回收:摘除所有 PTY,杀进程树并关闭 ConPTY。
///
/// 由 `lib.rs` 的 `RunEvent::Exit` 调用。退出阶段没有 UI 可通知,只做清理;
/// 不做这一步时关闭应用会留下 shell 及其子进程(§7.4)。
pub(crate) fn shutdown_all_terminals() {
    let handles: Vec<(String, TerminalHandle)> = match PTY_HANDLES.lock() {
        Ok(mut h) => h.drain().collect(),
        Err(_) => return,
    };
    if handles.is_empty() {
        return;
    }
    tauri::async_runtime::block_on(async {
        for (id, h) in handles {
            terminate_handle(h).await;
            TERMINAL_REGISTRY.remove(&id);
        }
    });
}

// ============ Terminal replay(§7.2) ============

/// 取 `after_seq` 之后的输出块。面板重新挂载/切换项目回来时用它恢复屏幕内容,
/// 不必重建 PTY,也就不丢用户已输入的命令与历史。
#[tauri::command]
pub fn terminal_replay(
    terminal_id: String,
    after_seq: Option<u64>,
    limit: Option<usize>,
) -> Result<Vec<TerminalOutputEvent>, String> {
    let session = TERMINAL_REGISTRY
        .get(&terminal_id)
        .ok_or_else(|| "终端不存在".to_string())?;
    Ok(session.replay(after_seq.unwrap_or(0), limit.unwrap_or(2000)))
}
