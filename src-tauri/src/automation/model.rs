//! 自动化计划与运行记录的数据模型(与 SQLite 表结构对齐)。

use serde::{Deserialize, Serialize};

/// 自动化计划(定时或文件触发)。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Job {
    pub id: String,
    pub name: String,
    /// `schedule` | `file`
    pub kind: String,
    pub enabled: bool,
    pub paused: bool,
    /// 5 段 cron(kind=schedule)
    pub schedule: String,
    /// `local` / `+08:00` / `UTC`
    pub timezone: String,
    /// 监听目录(kind=file,必须是工作区内路径)
    pub watch_dir: String,
    pub include_glob: String,
    pub ignore_glob: String,
    pub debounce_ms: u64,
    /// 节点步骤 JSON:`{"steps":[...]}`
    pub steps: String,
    pub retry_max: u32,
    pub retry_base_ms: u64,
    pub last_run_at: Option<String>,
    pub next_run_at: Option<String>,
    pub created: String,
    pub updated: String,
}

/// 一次运行记录。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Run {
    pub id: String,
    pub job_id: String,
    /// schedule / catchup / file / manual / retry
    pub trigger: String,
    /// running / success / failed / cancelled
    pub status: String,
    pub started_at: String,
    pub finished_at: Option<String>,
    pub duration_ms: u64,
    pub input: String,
    pub output: String,
    pub error: String,
    /// 第几次尝试(0 = 首次)
    pub attempts: u32,
    /// 下一次重试时间;None = 不再重试
    pub retry_at: Option<String>,
    pub notified: bool,
}
