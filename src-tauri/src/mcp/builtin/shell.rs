//! shell_exec 执行分支:复用 `mcp::shell` 的校验与执行内核。
//!
//! 高危命令的人工确认已在审批层完成(见 `super::dangerous_shell_pattern` 与
//! `dispatcher::ask_approval`),本模块不再读取模型的 `confirm` 参数。

use serde_json::Value;

use crate::mcp::shell::ExecCtl;

/// 执行 shell_exec。返回 (给模型的内容, 是否成功)。
/// `session_id` 用于把缺省 cwd 解析成会话绑定的项目目录。
/// `ctl` 携带增量输出回调 / 取消 / 超时覆盖 / 本轮预算截止(P0-A / P0-B)。
pub(super) async fn exec(
    args: &Value,
    trust_shell: bool,
    session_id: Option<&str>,
    ctl: ExecCtl<'_>,
) -> (String, bool) {
    let cmd = args
        .get("command")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim();
    if cmd.is_empty() {
        return (
            "缺少 command 参数\n[提示] command 填程序名(如 git、ls、where),参数放进 args 数组"
                .into(),
            false,
        );
    }
    // args 容错:字符串/数字不再静默丢弃(见 shell::parse_shell_args)
    let (argv, warn) = crate::mcp::shell::parse_shell_args(args.get("args"));
    let cwd = args
        .get("cwd")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty());
    // 可选执行超时(秒):超出 [1,900] 会在 policy 层夹取;缺省按模式默认(30s / 600s)。
    // 工具参数优先于调用方给的默认值(仍受本轮总预算截止约束)。
    let mut ctl = ctl;
    ctl.timeout_secs = args
        .get("timeout_secs")
        .and_then(|v| v.as_u64())
        .or(ctl.timeout_secs);
    let r = if trust_shell {
        crate::mcp::shell::run_unrestricted(cmd, &argv, cwd, session_id, ctl).await
    } else {
        crate::mcp::shell::run(cmd, &argv, cwd, session_id, ctl).await
    };
    match r {
        Ok(out) => {
            let ok = out.success();
            let mut text = out.text;
            if let Some(w) = warn {
                text.push_str(&format!("\n[warn] {w}"));
            }
            (text, ok)
        }
        Err(e) => (format!("命令被拒绝或执行失败:{e}"), false),
    }
}

/// 增量读取后台 shell 日志;查询成功即返回 ok,命令自身退出码体现在 status 中。
pub(super) fn output(args: &Value) -> (String, bool) {
    let Some(task_id) = args
        .get("task_id")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
    else {
        return ("缺少非空 task_id 参数".into(), false);
    };
    let cursor = match args.get("cursor") {
        None | Some(Value::Null) => 0,
        Some(v) => match v.as_u64() {
            Some(v) => v,
            None => return ("cursor 必须是非负整数".into(), false),
        },
    };
    let max_chars = match args.get("max_chars") {
        None | Some(Value::Null) => None,
        Some(v) => match v.as_u64().and_then(|n| usize::try_from(n).ok()) {
            Some(v) => Some(v),
            None => return ("max_chars 必须是非负整数".into(), false),
        },
    };
    match crate::mcp::shell::task_output(task_id, cursor, max_chars) {
        Ok(out) => {
            let started_at: chrono::DateTime<chrono::Local> = out.started_at.into();
            let running = out.status == crate::mcp::shell::TaskStatus::Running;
            let content = if out.content.is_empty() {
                "(无新增输出)"
            } else {
                &out.content
            };
            let mut text = format!(
                "[task_output] task_id={} status={} pid={} elapsed_ms={} started_at={}\n\
                 [command] {}\n[output_path] {}\n\
                 [cursor] next_cursor={} has_more={}\n[output]\n{content}",
                out.task_id,
                out.status.label(),
                out.pid,
                out.elapsed.as_millis(),
                started_at.to_rfc3339(),
                out.command,
                out.output_path.display(),
                out.next_cursor,
                out.has_more,
            );
            if out.has_more {
                text.push_str(&format!(
                    "\n[提示] 仍有本页未读完的输出;继续使用 task_output(task_id=\"{task_id}\", cursor={})",
                    out.next_cursor
                ));
            } else if running {
                text.push_str(&format!(
                    "\n[提示] 任务仍在运行;稍后以 cursor={} 再次调用 task_output 获取增量输出",
                    out.next_cursor
                ));
            }
            (text, true)
        }
        Err(e) => (e, false),
    }
}

pub(super) async fn stop(args: &Value) -> (String, bool) {
    let Some(task_id) = args
        .get("task_id")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
    else {
        return ("缺少非空 task_id 参数".into(), false);
    };
    match crate::mcp::shell::task_stop(task_id).await {
        Ok(out) => {
            let action = if out.was_running {
                "已请求终止进程树"
            } else {
                "任务已处于终态,无需重复停止"
            };
            (
                format!(
                    "[task_stop] task_id={} status={} pid={} was_running={}\n\
                     [output_path] {}\n[提示] {action};可用 task_output 读取最终输出",
                    out.task_id,
                    out.status.label(),
                    out.pid,
                    out.was_running,
                    out.output_path.display(),
                ),
                true,
            )
        }
        Err(e) => (e, false),
    }
}

#[cfg(test)]
mod tests {
    use super::{exec, output, stop};
    use crate::mcp::shell::ExecCtl;
    use serde_json::json;

    #[test]
    fn background_task_tools_are_registered_with_expected_approval() {
        let readonly = crate::mcp::tool_spec::readonly_tool_defs();
        let write = crate::mcp::tool_spec::write_tool_defs();
        assert!(readonly.iter().any(|t| t.function.name == "task_output"));
        assert!(write.iter().any(|t| t.function.name == "task_stop"));
        assert!(crate::mcp::builtin::is_builtin_tool("task_output"));
        assert!(crate::mcp::builtin::is_builtin_tool("task_stop"));
        assert!(!crate::mcp::builtin::builtin_needs_approval("task_output"));
        assert!(crate::mcp::builtin::builtin_needs_approval("task_stop"));
    }

    #[tokio::test]
    async fn background_task_tools_require_task_id() {
        assert!(!output(&json!({})).1);
        assert!(!stop(&json!({ "task_id": " " })).await.1);
        assert!(!output(&json!({ "task_id": "x", "cursor": -1 })).1);
    }

    #[tokio::test]
    async fn shell_exec_rejects_non_whitelisted_command() {
        // 未通过白名单 → 必须返回失败,且不产生任何执行
        let (content, ok) =
            exec(&json!({ "command": "rm" }), false, None, ExecCtl::default()).await;
        assert!(!ok);
        assert!(content.contains("白名单") || content.contains("拒绝"));
    }

    /// H-1 回归:解释器必须被拒绝(即便参数不含任何元字符)。
    #[tokio::test]
    async fn shell_exec_rejects_interpreters() {
        let (content, ok) = exec(
            &json!({ "command": "python", "args": ["-c", "print(1)"] }),
            false,
            None,
            ExecCtl::default(),
        )
        .await;
        assert!(!ok);
        assert!(content.contains("解释器"), "实际内容:{content}");
    }

    #[tokio::test]
    async fn shell_exec_requires_command_argument() {
        let (content, ok) = exec(&json!({}), false, None, ExecCtl::default()).await;
        assert!(!ok);
        assert!(content.contains("command"));
    }

    #[tokio::test]
    async fn shell_exec_denies_git_write_subcommand() {
        // git 只读白名单:commit 必须被拒绝
        let (_content, ok) = exec(
            &json!({ "command": "git", "args": ["commit", "-m", "x"] }),
            false,
            None,
            ExecCtl::default(),
        )
        .await;
        assert!(!ok);
    }

    /// 命令行控制:白名单只读命令应真实执行并返回回显。
    #[tokio::test]
    async fn shell_exec_runs_whitelisted_echo() {
        let (content, ok) = exec(
            &json!({ "command": "echo", "args": ["mcp-ok"] }),
            false,
            None,
            ExecCtl::default(),
        )
        .await;
        assert!(ok, "echo 应执行成功,实际:{content}");
        assert!(content.contains("mcp-ok"), "应包含命令输出,实际:{content}");
    }
}
