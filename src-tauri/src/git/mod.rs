//! W4 D-03:本地 Git 面板后端。
//!
//! 分层:
//! - `run`:git CLI 调用与三类降级(未安装 / 非仓库 / 命令失败);
//! - `status`:porcelain v2 解析(暂存/未暂存/未跟踪/冲突);
//! - `diff`:unified diff 解析(重命名/二进制/超大截断);
//! - `actions`:stage / unstage / commit / branch / checkout / stash / blame / 冲突读取。
//!
//! 全部只操作本机仓库:不 push、不调 PR/CI、不自动合并。

pub mod actions;
pub mod diff;
pub mod run;
pub mod status;

pub use actions::{
    BlameLine, CommitEntry, ConflictBlock, StashEntry, blame, branch_create, checkout, commit,
    conflicts, log, stage, stash_list, stash_restore, suggest_commit_message, unstage,
};
pub use diff::{FileDiff, file_diff};
pub use status::{RepoStatus, repo_status};

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
