//! 命令注册片段：工作流（项目 / 任务 / 自动化 / 检查点 / 审阅 / 回滚）。
//!
//! 约定：一条命令占一行（供 `registry::tests` 的快照比对）。
//! 新增命令只改本文件，不碰 `commands/mod.rs`。

define_commands! {
    // 项目(P8.1 项目化升级)
    crate::commands::projects::project_list,
    crate::commands::projects::project_list_archived,
    crate::commands::projects::project_set_archived,
    crate::commands::projects::project_create,
    crate::commands::projects::project_rename,
    crate::commands::projects::project_update_path,
    crate::commands::projects::project_update_model,
    crate::commands::projects::project_update_context,
    crate::commands::projects::project_delete,
    crate::commands::projects::project_update_sort,
    crate::commands::projects::session_set_project,
    // 工作台任务计划(harness 目标级任务)
    crate::commands::tasks::task_create,
    crate::commands::tasks::task_list,
    crate::commands::tasks::task_update,
    crate::commands::tasks::task_set_plan,
    crate::commands::tasks::task_delete,
    crate::commands::tasks::task_promote_todos,
    // W3 本地自动化:计划、运行历史、失败队列、取消/重试与设置
    crate::commands::automation::automation_jobs_list,
    crate::commands::automation::automation_job_save,
    crate::commands::automation::automation_job_delete,
    crate::commands::automation::automation_job_set_paused,
    crate::commands::automation::automation_job_run_now,
    crate::commands::automation::automation_runs_list,
    crate::commands::automation::automation_failed_queue,
    crate::commands::automation::automation_run_cancel,
    crate::commands::automation::automation_run_retry,
    crate::commands::automation::automation_settings_get,
    crate::commands::automation::automation_settings_save,
    crate::commands::automation::automation_status,
    // N5:项目规则来源(会话头徽标)
    crate::commands::rules::rules_inspect,
    // N1:跨会话任务总览
    crate::commands::task_board::task_board_list,
    // N2:会话文件检查点
    crate::commands::checkpoints::checkpoint_create,
    crate::commands::checkpoints::checkpoint_list,
    crate::commands::checkpoints::checkpoint_restore,
    crate::commands::checkpoints::checkpoint_restore_to_message,
    crate::commands::checkpoints::checkpoint_delete,
    // 逐文件 / 逐 hunk 审阅回滚(D-04)
    crate::commands::hunks::hunk_review,
    crate::commands::hunks::hunk_apply,
    crate::commands::hunks::hunk_undo,
    crate::commands::hunks::hunk_log,
    // N4:评审与诊断
    crate::commands::review::review_summary,
    crate::commands::review::review_export,
    // N3:影响面分析(检查器验证卡)
    crate::commands::impact::impact_analyze,
}
