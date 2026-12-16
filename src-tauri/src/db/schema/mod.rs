//! SQLite schema 定义与迁移。
//!
//! 对应 plan/01-phase1-mvp.md §3.1。
//! 通过 PRAGMA user_version 做版本迁移,当前版本 = SCHEMA_VERSION。
//!
//! 拆分(§10.2.1):`migrate_v1` 收敛 V1–V15 的迁移 SQL 与自愈式加列助手,
//! `v16` 收敛 V16–V22 的迁移 SQL;版本执行顺序仍由本文件统一编排。

mod migrate_v1;
#[cfg(test)]
mod tests;
#[cfg(test)]
#[path = "tests_v2.rs"]
mod tests_v2;
mod v16;
mod v23_45;
mod v44;
mod v45;
mod v46;
#[cfg(test)]
mod v46_tests;
mod v47;
mod v48;
mod v49;
mod v50;
mod v51;
mod v52;
mod v53;
mod v54;
mod v55;
mod v56;
mod v57;
mod v61;
mod v62;
mod v63;
mod v64;
mod v65;

use rusqlite::Connection;

use migrate_v1::{
    MIGRATION_BRANCHES, MIGRATION_NOTES, MIGRATION_STUDY, MIGRATION_USAGE, MIGRATION_V1,
    MIGRATION_V2, MIGRATION_V3, ensure_column,
};
use v16::{
    MIGRATION_STUDY_P1, MIGRATION_V17_INDEX, MIGRATION_V18_INDEX, MIGRATION_V19_TODOS,
    MIGRATION_V20_INDEX, MIGRATION_V21_AIFLAVOR, MIGRATION_V22_DOC_CHUNKS, MIGRATION_V43_INDEX,
};
/// 当前 schema 版本。每次结构变更 +1 并追加迁移 SQL。
pub const SCHEMA_VERSION: i32 = 65;

// V29(P8.1 项目化升级):folders → projects,加字段对齐 Cursor Projects 设计。
// - 重命名 folders → projects(SQLite ALTER TABLE RENAME)
// - 加 model_override TEXT(项目级默认模型,覆盖全局)
// - 加 shared_context TEXT(项目级共享系统提示/记忆)
// - sessions.folder_id → sessions.project_id
//
// UI 视觉不变,内部概念从「文件夹」升级为「项目」。
// 注意:V29 DDL 不在 SQL 常量里写,而是在 migrate() 里用 Rust 条件化执行
// (先查 sqlite_master / pragma_table_info 再决定执行哪条 DDL),保证幂等。

/// 快路径判定(PERF-2):`user_version` 已是最新且核心表齐全时,可跳过全量 DDL 与回填。
///
/// 仍保留自愈能力:版本号不匹配或任一核心表缺失都会回落全量迁移。
/// 因此这里的表清单只需覆盖「缺失即说明结构损坏」的核心表。
fn is_schema_ready(conn: &Connection) -> rusqlite::Result<bool> {
    let version: i32 = conn.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    if version != SCHEMA_VERSION {
        return Ok(false);
    }
    const CORE: &[&str] = &[
        "sessions",
        "projects",
        "messages",
        "messages_fts",
        "memory_versions",
        "branches",
        "notes",
        "notes_fts",
        "usage_record",
        "plans",
        "knowledge_nodes",
        "study_logs",
        "study_units",
        "quizzes",
        "quiz_attempts",
        "reviews",
        "study_tasks",
        "todos",
        "doc_chunks",
        "doc_chunks_fts",
        "tasks",
        "tool_call_log",
        "session_events",
        "deliverables",
        "session_compactions",
        "attachment_assets",
        "attachment_references",
        "decisions",
        "memory_entries",
        "memory_relations",
        "memory_entry_versions",
        "memory_audit",
        "island_stash",
        "island_pins",
        "automation_jobs",
        "automation_runs",
        "doc_versions",
    ];
    let placeholders = vec!["?"; CORE.len()].join(",");
    let sql = format!("SELECT COUNT(*) FROM sqlite_master WHERE name IN ({placeholders})");
    let found: i64 = conn.query_row(&sql, rusqlite::params_from_iter(CORE), |r| r.get(0))?;
    Ok(found as usize == CORE.len())
}

/// 执行迁移。幂等,可重复调用。
///
/// 迁移 SQL 全部使用 CREATE [VIRTUAL] TABLE IF NOT EXISTS,因此无条件全量执行:
/// 即使 user_version 与表结构发生漂移(版本号已升但某张表缺失)也能自愈。
///
/// PERF-2:健康库(版本一致 + 核心表齐全)命中快路径直接返回,
/// 避免每次启动都跑全量 DDL 与 FTS 回填;需要自愈时自动回落全量迁移。
pub fn migrate(conn: &Connection) -> rusqlite::Result<()> {
    // 外键约束默认关闭,必须显式开
    conn.pragma_update(None, "foreign_keys", "ON")?;

    if is_schema_ready(conn)? {
        return Ok(());
    }

    let tx = conn.unchecked_transaction()?;
    tx.execute_batch(MIGRATION_V1)?;
    tx.execute_batch(MIGRATION_V2)?;
    // V3:FTS 表。若旧定义存在且非 trigram(早期版本),重建之以切换分词器
    let fts_sql: Option<String> = tx
        .query_row(
            "SELECT sql FROM sqlite_master WHERE type='table' AND name='messages_fts'",
            [],
            |r| r.get(0),
        )
        .ok();
    if let Some(sql) = fts_sql
        && !sql.contains("trigram")
    {
        tx.execute_batch("DROP TABLE messages_fts;")?;
    }
    tx.execute_batch(MIGRATION_V3)?;
    // FTS 回填:把尚未入索引的存量消息补进去(幂等)
    tx.execute_batch(
        "INSERT INTO messages_fts(rowid, content)
         SELECT id, content FROM messages
         WHERE id NOT IN (SELECT rowid FROM messages_fts);",
    )?;
    // V8(迭代 D8):知识库 / 笔记库。若 notes_fts 旧定义非 trigram 则重建。
    let notes_fts_sql: Option<String> = tx
        .query_row(
            "SELECT sql FROM sqlite_master WHERE type='table' AND name='notes_fts'",
            [],
            |r| r.get(0),
        )
        .ok();
    if let Some(sql) = notes_fts_sql
        && !sql.contains("trigram")
    {
        tx.execute_batch("DROP TABLE notes_fts;")?;
    }
    tx.execute_batch(MIGRATION_NOTES)?;
    // notes_fts 回填:notes.body 尚未入索引的补进去(幂等)
    tx.execute_batch(
        "INSERT INTO notes_fts(rowid, content)
         SELECT rid, title || char(10) || body FROM notes
         WHERE rid NOT IN (SELECT rowid FROM notes_fts);",
    )?;
    // V4:自愈式加列(旧库自动补,新库 PRAGMA 命中跳过)
    ensure_column(&tx, "sessions", "system_prompt", "TEXT")?;
    ensure_column(
        &tx,
        "sessions",
        "max_context_messages",
        "INTEGER NOT NULL DEFAULT 0",
    )?;
    ensure_column(&tx, "messages", "attachments", "TEXT")?;
    // V5(迭代 D2):联网开关 + 消息来源
    ensure_column(
        &tx,
        "sessions",
        "web_search_enabled",
        "INTEGER NOT NULL DEFAULT 0",
    )?;
    ensure_column(&tx, "messages", "sources", "TEXT")?;
    // V6(迭代 D3):切换模型时的记忆注入策略(full/summary/hybrid/none)
    // 默认 hybrid:摘要+结论+待办按需注入,避免每轮全量注入 memory.md(省 token / 降延迟)
    ensure_column(
        &tx,
        "sessions",
        "memory_injection_strategy",
        "TEXT NOT NULL DEFAULT 'hybrid'",
    )?;
    // V7(迭代 B2):会话绑定 Agent 模板
    ensure_column(&tx, "sessions", "agent_id", "TEXT")?;
    // V9(迭代 B6 / F4):会话分支树
    ensure_column(&tx, "messages", "parent_id", "INTEGER")?;
    ensure_column(&tx, "messages", "branch_id", "TEXT NOT NULL DEFAULT 'main'")?;
    ensure_column(
        &tx,
        "sessions",
        "active_branch",
        "TEXT NOT NULL DEFAULT 'main'",
    )?;
    tx.execute_batch(MIGRATION_BRANCHES)?;
    // V10(API 流转):用量记录表
    tx.execute_batch(MIGRATION_USAGE)?;
    // V11(Phase 2):助手归因 + 成本定价快照(旧库自愈式加列)
    ensure_column(&tx, "usage_record", "agent_id", "TEXT")?;
    ensure_column(&tx, "usage_record", "agent_name", "TEXT")?;
    ensure_column(&tx, "usage_record", "cost_micro", "INTEGER")?;
    ensure_column(&tx, "usage_record", "pricing_snapshot", "TEXT")?;
    ensure_column(&tx, "usage_record", "cost_source", "TEXT")?;
    // V14(v1.9.0 工作块 I):思考能力
    //   - messages.reasoning:思考过程文本(与 content 分离;不进 FTS,避免搜索噪声)
    //   - usage_record.reasoning_tokens:思考 token 单列(append-only,旧记录为 NULL)
    ensure_column(&tx, "messages", "reasoning", "TEXT NOT NULL DEFAULT ''")?;
    ensure_column(&tx, "usage_record", "reasoning_tokens", "INTEGER")?;
    // V15(学习规划板块 P0):plans / knowledge_nodes / study_logs
    tx.execute_batch(MIGRATION_STUDY)?;
    // V16(学习规划板块 P1):knowledge_nodes 增掌握度来源两列(自评 / 测验分,-1 = 未评)
    ensure_column(
        &tx,
        "knowledge_nodes",
        "self_rating",
        "REAL NOT NULL DEFAULT -1",
    )?;
    ensure_column(
        &tx,
        "knowledge_nodes",
        "quiz_score",
        "REAL NOT NULL DEFAULT -1",
    )?;
    tx.execute_batch(MIGRATION_STUDY_P1)?;
    // V17(计量口径):缓存命中 token + 纳元成本 + 纯时间索引。
    //   - cached_tokens:厂商未返回为 NULL(未知 ≠ 0 命中),成本按命中/未命中分段;
    //   - cost_nano:1e-9 元精度,避免微元四舍五入把低价模型小额请求舍成 0;
    //     旧记录该列为 NULL,聚合时以 cost_micro × 1000 兜底,历史数字不跳变;
    //   - idx_usage_time:纯时间范围查询走索引,90 天窗口不再全表扫描。
    ensure_column(&tx, "usage_record", "cached_tokens", "INTEGER")?;
    ensure_column(&tx, "usage_record", "cost_nano", "INTEGER")?;
    tx.execute_batch(MIGRATION_V17_INDEX)?;
    // V18(维度复合索引)+ V43(会话级用量统计索引):agent_id / session_id 过滤。
    tx.execute_batch(MIGRATION_V18_INDEX)?;
    tx.execute_batch(MIGRATION_V43_INDEX)?;
    // V19(harness 任务清单):todos 表。
    tx.execute_batch(MIGRATION_V19_TODOS)?;
    // V20(PERF-3):会话列表 / 附件列表的支撑索引。
    tx.execute_batch(MIGRATION_V20_INDEX)?;
    // V21(R3 B2):去 AI 味报告与改写记录。
    tx.execute_batch(MIGRATION_V21_AIFLAVOR)?;
    // V22(R3 C1):文档驻留层(doc_chunks)。
    tx.execute_batch(MIGRATION_V22_DOC_CHUNKS)?;
    // V23–V45:研究表退役、任务表、项目化、审计/会话事件/产物、附件与复制资产。
    v23_45::migrate_v23_45(&tx)?;
    // V46(D9/D13):缓存口径落库 + 历史行按旧口径回填(详见 v46 模块)。
    v46::migrate_v46(&tx)?;
    // V47:会话需求决策(待决策卡 / 用户选择 / 自动决策结果)。
    v47::migrate_v47(&tx)?;
    // V48:决策随分支隔离(branch_id,默认 main)。
    v48::migrate_v48(&tx)?;
    // V49:统一记忆条目(全局/项目/会话 + 版本/关系/审计)。
    v49::migrate_v49(&tx)?;
    // V50:会话运行模式(Chat / Task;空串 = 按工作区推断)。
    v50::migrate_v50(&tx)?;
    // V51:任务阶段 / 截止 / 阻塞(总览与阶段注入)。
    v51::migrate_v51(&tx)?;
    // V52:会话文件检查点(N2)。
    v52::migrate_v52(&tx)?;
    // V53:桌面状态岛(S5)——文件中转 island_stash / 快捷方式 island_pins。
    v53::migrate_v53(&tx)?;
    // V54:中转改为副本托管,island_stash 增加 source_path(源文件位置)。
    v54::migrate_v54(&tx)?;
    // V55:本地自动化计划、运行历史与失败重试队列。
    v55::migrate_v55(&tx)?;
    // V56:会话级计划模式(只读闸门)。
    v56::migrate_v56(&tx)?;
    // V57:笔记 / 产物版本历史索引(D-01)。
    v57::migrate_v57(&tx)?;
    // V61:删除文献模块（文献库 / 文献中心）后的收尾：资产归还附件分区、清表。
    v61::migrate_v61(&tx)?;
    // V62:任务截止提醒——tasks.reminded_at(同任务只提醒一次)。
    v62::migrate_v62(&tx)?;
    // V63:重复任务与依赖——tasks.recurrence + tasks.blocked_by。
    v63::migrate_v63(&tx)?;
    // V64:会话组织——sessions.pinned + sessions.tags。
    v64::migrate_v64(&tx)?;
    // V65:子代理联动——tasks.active_subagent_id / tasks.progress / todos.subagent_id。
    v65::migrate_v65(&tx)?;
    tx.pragma_update(None, "user_version", SCHEMA_VERSION)?;
    tx.commit()?;
    Ok(())
}
