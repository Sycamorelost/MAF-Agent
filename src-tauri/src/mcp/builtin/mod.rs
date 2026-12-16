//! 内置工具路由:白名单判定与执行。
//!
//! 审批仍由 dispatcher 负责,本模块只做「是不是内置工具 / 要不要审批 / 怎么执行」。
//! 执行按职责拆到子模块:
//!   - `shell`:shell_exec(复用 `mcp::shell` 内核)
//!   - `fs_tools`:文件 / 导出 / 备份 / 提取 / zip
//!   - `docs`:任务清单与会话文档
//!   - `sys_web`:系统只读快照与 web_fetch
//!   - `delegate`:子智能体委派
//!
//! 工具名单与 `get_now` 实现来自中立模块(`mcp::tool_spec` / `mcp::time_tool`),
//! 本模块不再反向依赖 `commands`。

use serde_json::Value;

use crate::mcp::shell::ExecCtl;

mod code_tools;
mod debug_run;
mod delegate;
mod design;
mod doc_generate;
#[cfg(test)]
mod doc_generate_tests;
mod docs;
mod fs_tools;
mod math_check;
mod math_run;
#[cfg(test)]
mod matrix_tests;
mod media;
mod memory_tools;
mod novel_project;
mod paper_search;
#[cfg(test)]
mod roundtrip_tests;
mod shell;
mod sys_web;
mod tasks_tool;
mod test_run;

/// 内置工具白名单。工具名从 schema 定义单源派生(见 `ALL_BUILTIN_TOOL_NAMES`),
/// GUI 工具由 `gui::tools` 单独注册。
pub(crate) fn is_builtin_tool(name: &str) -> bool {
    crate::mcp::tool_spec::ALL_BUILTIN_TOOL_NAMES.contains(name)
        || crate::gui::tools::is_gui_tool(name)
}

/// 内置工具是否需要人工审批。写入/执行类工具(来自 `WRITE_TOOL_NAMES`)一律审批;
/// 只读工具默认免打扰,但 D3 起「指向工作区外本机文件」的只读工具也需审批
/// (见 `reads_outside_workspace`)。GUI 工具不在此列:只读免审批,动作类由执行期要求「完全信任」。
pub(crate) fn builtin_needs_approval(name: &str) -> bool {
    crate::mcp::tool_spec::WRITE_TOOL_NAMES.contains(name)
}

/// D3:只读工具的目标路径是否在工作区外。
///
/// 只处理按 path 读取本机文件的工具;`doc_*`、`sys_*`、`get_now`、`web_fetch`
/// 不触碰本机文件(web_fetch 自带 SSRF 拦截),维持免审批。
pub(crate) fn reads_outside_workspace(name: &str, args: &Value, session_id: Option<&str>) -> bool {
    const PATH_READ_TOOLS: [&str; 7] = [
        "fs_read",
        "fs_list",
        "fs_grep",
        "file_extract",
        "zip_list",
        "code_map",
        "code_search",
    ];
    if !PATH_READ_TOOLS.contains(&name) {
        return false;
    }
    let path = args.get("path").and_then(|v| v.as_str()).unwrap_or("");
    !crate::fs::paths::within_workspace(session_id, path)
}

/// P1:完全信任档下仍需人工确认的高危 shell 命令;返回命中的危险片段。
///
/// 模型传入的 `confirm` 参数一律忽略 —— 工具参数是模型可写的内容,不是人类确认。
/// 是否弹窗由 `dispatcher::ask_approval` 统一处理(forced 审批)。
pub(crate) fn dangerous_shell_pattern(server: &str, tool: &str, args: &Value) -> Option<String> {
    if server != "builtin" || tool != "shell_exec" {
        return None;
    }
    let cmd = args
        .get("command")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim();
    if cmd.is_empty() {
        return None;
    }
    let (argv, _) = crate::mcp::shell::parse_shell_args(args.get("args"));
    crate::mcp::shell::dangerous_pattern(cmd, &argv).map(|p| p.trim().to_string())
}

/// 执行内置工具。返回 (给模型的内容, 是否成功)。
///
/// 不带执行控制的便捷入口(既有调用方零改动),内部转调 `execute_builtin_with`。
#[allow(dead_code)]
pub(crate) async fn execute_builtin(
    name: &str,
    args: &Value,
    trust_shell: bool,
    session_id: Option<&str>,
    sub_llm: Option<&crate::provider::SubLlm>,
) -> (String, bool) {
    execute_builtin_with(
        name,
        args,
        trust_shell,
        session_id,
        sub_llm,
        None,
        ExecCtl::default(),
    )
    .await
}

/// 执行内置工具,并透传执行控制(进度回调 / 取消 / 超时 / 本轮预算;目前仅 shell_exec 使用)。
///
/// `trust_shell`(完全信任 MCP,审批策略 = 完全访问)为 true 时 shell_exec 跳过白名单校验,
/// 直接执行任意命令 —— 信任判定由调用方(dispatcher / IPC 层)完成,此函数保持纯执行。
/// 高危命令的人工确认已在审批层完成(见 `dangerous_shell_pattern`)。
/// `session_id` 供 todo_*/doc_*/web_fetch 定位会话上下文;`sub_llm` 供 delegate 委派子智能体。
pub(crate) async fn execute_builtin_with(
    name: &str,
    args: &Value,
    trust_shell: bool,
    session_id: Option<&str>,
    sub_llm: Option<&crate::provider::SubLlm>,
    orchestration: Option<&crate::subagent::SubagentContext>,
    ctl: ExecCtl<'_>,
) -> (String, bool) {
    // 统一记忆工具:同步 SQLite 读写,直接走条目表(豁免工具总开关,但仍受审批约束)。
    if memory_tools::handles(name) {
        return memory_tools::exec(name, args, session_id);
    }

    // GUI 自动化:UIA / SendInput 都是阻塞调用,隔离到阻塞线程池,避免卡住 tokio worker
    if crate::gui::tools::is_gui_tool(name) {
        let tool = name.to_string();
        let a = args.clone();
        let sid = session_id.map(|s| s.to_string());
        return match tokio::task::spawn_blocking(move || {
            crate::gui::tools::execute(&tool, &a, sid.as_deref())
        })
        .await
        {
            Ok(r) => r,
            Err(e) => (format!("GUI 工具执行线程异常:{e}"), false),
        };
    }

    if name == "doc_generate" {
        return doc_generate::exec(args, session_id, sub_llm).await;
    }
    // 文件与会话文档是同步 IO；移入阻塞线程池后，同轮只读批次才能真正并行。
    if fs_tools::handles(name) {
        let tool = name.to_string();
        let mut a = args.clone();
        if name == "fs_export_docx"
            && let Err(e) = crate::fs::docgen::academic::expand_doi_args(&mut a).await
        {
            return (e, false);
        }
        let sid = session_id.map(|s| s.to_string());
        return match tokio::task::spawn_blocking(move || fs_tools::exec(&tool, &a, sid.as_deref()))
            .await
        {
            Ok(r) => r,
            Err(e) => (format!("文件工具执行线程异常:{e}"), false),
        };
    }
    if code_tools::handles(name) {
        let tool = name.to_string();
        let a = args.clone();
        let sid = session_id.map(|s| s.to_string());
        return match tokio::task::spawn_blocking(move || {
            code_tools::exec(&tool, &a, sid.as_deref())
        })
        .await
        {
            Ok(r) => r,
            Err(e) => (format!("代码工具执行线程异常:{e}"), false),
        };
    }
    if docs::handles(name) {
        let tool = name.to_string();
        let a = args.clone();
        let sid = session_id.map(|s| s.to_string());
        return match tokio::task::spawn_blocking(move || docs::exec(&tool, &a, sid.as_deref()))
            .await
        {
            Ok(r) => r,
            Err(e) => (format!("会话工具执行线程异常:{e}"), false),
        };
    }
    // 目标级任务:与 todo 同属会话内状态,同步 SQLite 读写,同样隔离到阻塞线程池
    if tasks_tool::handles(name) {
        let tool = name.to_string();
        let a = args.clone();
        let sid = session_id.map(|s| s.to_string());
        return match tokio::task::spawn_blocking(move || {
            tasks_tool::exec(&tool, &a, sid.as_deref())
        })
        .await
        {
            Ok(r) => r,
            Err(e) => (format!("任务工具执行线程异常:{e}"), false),
        };
    }
    if sys_web::handles(name) {
        return sys_web::exec(name, args, session_id).await;
    }
    if media::handles(name) {
        return media::exec(name, args, session_id).await;
    }
    if design::handles(name) {
        return design::exec(args, session_id).await;
    }

    match name {
        "get_now" => {
            let now = crate::mcp::time_tool::now();
            (
                format!(
                    "当前时间:{} {} (UTC{}) 日期:{}",
                    now.date, now.time, now.tz, now.weekday
                ),
                true,
            )
        }
        "delegate" => delegate::exec(args, sub_llm, orchestration).await,
        "spawn_agents" => delegate::spawn(args, orchestration).await,
        "agent_status" => delegate::status(args, orchestration),
        "agent_worktree" => delegate::worktree(args, orchestration).await,
        "present" => crate::deliverables::present(session_id, args),
        // M5:决策卡必须由会话运行时(dispatcher + DecisionStore)创建,这里只做兜底说明。
        "request_user_decision" => (
            "request_user_decision 需要在会话运行时中执行,当前调用缺少用户上下文。".into(),
            false,
        ),
        "skill_load" => crate::skills::exec_load(args, session_id),
        "tool_load" => crate::mcp::on_demand::exec_load(args, session_id),
        "shell_exec" => shell::exec(args, trust_shell, session_id, ctl).await,
        "task_output" => shell::output(args),
        "task_stop" => shell::stop(args).await,
        "test_run" => test_run::exec(args, session_id, ctl).await,
        "math_run" => math_run::exec(args, session_id, ctl).await,
        "math_check" => math_check::exec(args, session_id),
        "novel_project" => novel_project::exec(args, session_id),
        "paper_search" => paper_search::exec(args, session_id).await,
        "debug_run" => debug_run::exec(args, session_id, ctl).await,
        _ => ("未知内置工具".into(), false),
    }
}

// 测试见 `matrix_tests`(注册/审批矩阵、D3、P1 高危 shell)与 `roundtrip_tests`(分段写入回环)。
