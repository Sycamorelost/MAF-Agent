use tokio::sync::Semaphore;

use super::Role;
use super::manager::{
    MAX_DEPTH, MAX_TASKS_PER_ROOT, depth_allowed, within_task_budget, within_token_budget,
};
use super::registry::{tool_allowed, tools_for};
use super::scheduler::{READ_LIMIT, WRITE_LIMIT};
use super::scope::{normalize as normalize_scope, overlap as scope_overlap};

#[test]
fn depth_stops_at_four() {
    assert!(depth_allowed(0));
    assert!(depth_allowed(1));
    assert!(depth_allowed(3));
    assert!(!depth_allowed(MAX_DEPTH));
    assert!(!depth_allowed(5));
}

#[tokio::test]
async fn read_and_write_semaphores_have_global_limits() {
    let read = Semaphore::new(READ_LIMIT);
    let permits: Vec<_> = (0..READ_LIMIT)
        .map(|_| read.try_acquire().expect("只读槽位应可用"))
        .collect();
    assert!(read.try_acquire().is_err());
    drop(permits);

    let write = Semaphore::new(WRITE_LIMIT);
    let permit = write.try_acquire().expect("首个写槽位应可用");
    assert!(write.try_acquire().is_err());
    drop(permit);
    assert!(write.try_acquire().is_ok());
}

#[test]
fn scope_rejects_same_file_and_directory_prefix() {
    let file = normalize_scope("src/./a/../lib.rs");
    assert!(scope_overlap(&file, &normalize_scope("src/lib.rs")));
    assert!(scope_overlap(
        &normalize_scope("src"),
        &normalize_scope("src/sub/main.rs")
    ));
    assert!(!scope_overlap(
        &normalize_scope("src/lib.rs"),
        &normalize_scope("src/lib.rs.bak")
    ));
    assert!(!scope_overlap(
        &normalize_scope("src/foo"),
        &normalize_scope("src/foobar")
    ));
}

#[test]
fn root_budget_rejects_task_overflow() {
    // task 预算仍保留(防无限递归),而 token 预算已取消(TOKEN_BUDGET=0)。
    assert!(within_task_budget(0, MAX_TASKS_PER_ROOT));
    assert!(within_task_budget(MAX_TASKS_PER_ROOT - 1, 1));
    assert!(!within_task_budget(MAX_TASKS_PER_ROOT - 1, 2));
    assert!(!within_task_budget(MAX_TASKS_PER_ROOT, 1));
    // TOKEN_BUDGET=0 => 预算内函数永远放行。
    assert!(within_token_budget(0, u64::MAX));
    assert!(within_token_budget(u64::MAX, u64::MAX));
}

#[test]
fn whitelist_blocks_recursive_delegation_for_every_role() {
    for role in [Role::Explorer, Role::Worker, Role::Reviewer] {
        for forbidden in ["delegate", "spawn_agents", "agent_status"] {
            assert!(!tool_allowed(role, forbidden));
            assert!(tools_for(role).iter().all(|t| t.function.name != forbidden));
        }
    }
}

#[test]
fn role_whitelists_keep_explorer_and_reviewer_readonly() {
    assert!(tool_allowed(Role::Explorer, "fs_read"));
    assert!(!tool_allowed(Role::Explorer, "fs_write"));
    assert!(!tool_allowed(Role::Explorer, "doc_generate"));
    assert!(tool_allowed(Role::Worker, "fs_write"));
    assert!(tool_allowed(Role::Worker, "shell_exec"));
    assert!(tool_allowed(Role::Reviewer, "test_run"));
    assert!(!tool_allowed(Role::Reviewer, "fs_edit"));
}
