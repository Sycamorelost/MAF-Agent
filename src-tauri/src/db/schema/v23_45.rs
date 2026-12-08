//! V23–V45 迁移:研究表退役、任务表、项目化(folders → projects)、审计/会话事件/产物、
//! 附件与复制资产。版本顺序仍由 mod.rs 统一编排,本文件只承载这一段的具体 SQL 与幂等判定。

use rusqlite::Connection;

use super::migrate_v1::ensure_column;
use super::v16::MIGRATION_V28_FOLDERS;
use super::v44::MIGRATION_V44_ATTACHMENTS;
use super::v45::MIGRATION_V45_COPY_ASSETS;

/// V23(P1 结构调整):深度研究功能整体移除,删除研究会话表。
/// 依据 D2 不做数据导出;历史产物文件 data/research/** 保留在数据目录,由用户自行清理。
const MIGRATION_V23_DROP_RESEARCH: &str = "DROP TABLE IF EXISTS research_sessions;";

/// V25(P4 结构调整):专业工作台任务表。plan 只存结构化 JSON(步骤/状态),不存大段正文。
/// created/updated 为 RFC3339 文本(与 sessions 表口径一致)。
const MIGRATION_V25_TASKS: &str = "
CREATE TABLE IF NOT EXISTS tasks (
  id         TEXT PRIMARY KEY,
  session_id TEXT NOT NULL,
  title      TEXT NOT NULL,
  goal       TEXT NOT NULL DEFAULT '',
  status     TEXT NOT NULL DEFAULT 'pending',
  priority   TEXT NOT NULL DEFAULT 'normal',
  plan       TEXT,
  created    TEXT NOT NULL,
  updated    TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_tasks_session ON tasks(session_id, created);
";

/// V23–V45:幂等迁移,可重复执行。
pub(super) fn migrate_v23_45(tx: &Connection) -> rusqlite::Result<()> {
    // V23:移除深度研究功能(建表语句已随 V2 退役,此处清理旧库遗留表)。
    tx.execute_batch(MIGRATION_V23_DROP_RESEARCH)?;
    // V24(P3 结构调整):会话级工作台模式覆盖(D16)。inherit = 跟随全局 default_workbench。
    ensure_column(
        tx,
        "sessions",
        "workbench_mode",
        "TEXT NOT NULL DEFAULT 'inherit'",
    )?;
    // V25(P4 结构调整):专业工作台任务模型 + 权限三档会话级覆盖(D8/D11)。
    //   - tasks:目标级任务(步骤级清单仍在 todos,task_id 可空关联,旧数据按会话维度继续工作);
    //   - sessions.permission_mode:inherit = 跟随全局审批档;ask/workspace/full = 会话覆盖。
    tx.execute_batch(MIGRATION_V25_TASKS)?;
    ensure_column(tx, "todos", "task_id", "TEXT")?;
    tx.execute_batch("CREATE INDEX IF NOT EXISTS idx_todos_task ON todos(task_id, item_id);")?;
    ensure_column(
        tx,
        "sessions",
        "permission_mode",
        "TEXT NOT NULL DEFAULT 'inherit'",
    )?;
    // V26(P5 结构调整 / D19):会话级运行时预设钉住。
    //   - preset_id:NULL = 继承(Agent 模板默认 → 全局默认);非空 = 会话钉住的预设 id;
    //   - preset_version:钉住时的内置预设清单版本,老会话不随内置预设升级漂移。
    ensure_column(tx, "sessions", "preset_id", "TEXT")?;
    ensure_column(tx, "sessions", "preset_version", "INTEGER")?;
    // V27(P7 检索升级):doc_chunks 的 FTS5 trigram 索引(内容 + 章节标题一并入索引)。
    // 旧定义若非 trigram 则重建;rowid 直接复用 doc_chunks.id(INTEGER PRIMARY KEY)。
    let doc_fts_sql: Option<String> = tx
        .query_row(
            "SELECT sql FROM sqlite_master WHERE type='table' AND name='doc_chunks_fts'",
            [],
            |r| r.get(0),
        )
        .ok();
    if let Some(sql) = doc_fts_sql
        && !sql.contains("trigram")
    {
        tx.execute_batch("DROP TABLE doc_chunks_fts;")?;
    }
    tx.execute_batch(
        "CREATE VIRTUAL TABLE IF NOT EXISTS doc_chunks_fts USING fts5(content, tokenize='trigram');",
    )?;
    // 存量回填(幂等):章节标题入索引,使「按章节名检索」也能命中。
    tx.execute_batch(
        "INSERT INTO doc_chunks_fts(rowid, content)
         SELECT id, section || ' ' || content FROM doc_chunks
         WHERE id NOT IN (SELECT rowid FROM doc_chunks_fts);",
    )?;
    // V28(P8 工作台文件夹化):folders 表 + sessions.folder_id 列。
    // 先加列(后才能建 index),再建文件夹表,最后建复合索引。
    // 注意 V29 会把 folders rename 成 projects,所以这里也要条件化。
    let has_folders_v28: bool = tx
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='folders'",
            [],
            |r| r.get::<_, i64>(0),
        )
        .unwrap_or(0)
        > 0;
    let has_projects_v28: bool = tx
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='projects'",
            [],
            |r| r.get::<_, i64>(0),
        )
        .unwrap_or(0)
        > 0;
    let has_projects_col: bool = tx
        .query_row(
            "SELECT COUNT(*) FROM pragma_table_info('sessions') WHERE name='project_id'",
            [],
            |r| r.get::<_, i64>(0),
        )
        .unwrap_or(0)
        > 0;
    let has_folders_col: bool = tx
        .query_row(
            "SELECT COUNT(*) FROM pragma_table_info('sessions') WHERE name='folder_id'",
            [],
            |r| r.get::<_, i64>(0),
        )
        .unwrap_or(0)
        > 0;
    // sessions 的文件夹列:优先用 project_id,旧库可能还是 folder_id
    if !has_projects_col && !has_folders_col {
        ensure_column(tx, "sessions", "folder_id", "TEXT")?;
    }
    // folders/projects 表:如果两个都不存在,建 folders(V29 会 rename)
    if !has_folders_v28 && !has_projects_v28 {
        tx.execute_batch(MIGRATION_V28_FOLDERS)?;
        ensure_column(tx, "folders", "path", "TEXT NOT NULL DEFAULT ''")?;
    }
    // V29(P8.1 项目化升级):folders → projects,加 model_override + shared_context
    // sessions.folder_id → sessions.project_id。
    // 幂等:先检查表实际状态再决定执行哪条 DDL。
    let has_folders: bool = tx
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='folders'",
            [],
            |r| r.get::<_, i64>(0),
        )
        .unwrap_or(0)
        > 0;
    let has_projects: bool = tx
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='projects'",
            [],
            |r| r.get::<_, i64>(0),
        )
        .unwrap_or(0)
        > 0;
    let has_sessions_project_id: bool = tx
        .query_row(
            "SELECT COUNT(*) FROM pragma_table_info('sessions') WHERE name='project_id'",
            [],
            |r| r.get::<_, i64>(0),
        )
        .unwrap_or(0)
        > 0;
    let has_sessions_folder_id: bool = tx
        .query_row(
            "SELECT COUNT(*) FROM pragma_table_info('sessions') WHERE name='folder_id'",
            [],
            |r| r.get::<_, i64>(0),
        )
        .unwrap_or(0)
        > 0;

    // 1) folders 表存在 + projects 表不存在 → rename
    if has_folders && !has_projects {
        tx.execute_batch("ALTER TABLE folders RENAME TO projects;")?;
    }
    // 2) sessions.folder_id 存在 + project_id 不存在 → rename column
    if has_sessions_folder_id && !has_sessions_project_id {
        tx.execute_batch("ALTER TABLE sessions RENAME COLUMN folder_id TO project_id;")?;
    }
    // 3) projects 表存在且缺 model_override / shared_context → 加列
    if has_projects {
        let cols: Vec<String> = tx
            .prepare("SELECT name FROM pragma_table_info('projects')")
            .unwrap()
            .query_map([], |r| r.get::<_, String>(0))
            .unwrap()
            .filter_map(|c| c.ok())
            .collect();
        if !cols.contains(&"model_override".to_string()) {
            tx.execute_batch("ALTER TABLE projects ADD COLUMN model_override TEXT;")?;
        }
        if !cols.contains(&"shared_context".to_string()) {
            tx.execute_batch("ALTER TABLE projects ADD COLUMN shared_context TEXT;")?;
        }
    }
    // 4) 索引:projects 存在就建新的,sessions 上就建
    tx.execute_batch(
        "CREATE INDEX IF NOT EXISTS idx_sessions_project ON sessions(project_id, updated);",
    )?;
    tx.execute_batch("DROP INDEX IF EXISTS idx_sessions_folder;")?;
    // 旧数据回填:main 分支内按 id 顺序形成线性链。
    // 仅回填 main:其他分支首条消息的 parent_id 可能合法为 NULL(从会话开头分叉),
    // 且 fork 消息的 parent 在写入时已显式设置,不在此 touched。
    tx.execute_batch(
        "UPDATE messages SET parent_id = (
           SELECT MAX(m2.id) FROM messages m2
           WHERE m2.session_id = messages.session_id AND m2.id < messages.id
         ) WHERE parent_id IS NULL AND branch_id = 'main';",
    )?;
    // V30(P8.2 审计日志):MCP 工具调用审计表(写入/执行类工具每次调用记录一条)。
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS tool_call_log (
           id           INTEGER PRIMARY KEY AUTOINCREMENT,
           session_id   TEXT NOT NULL,
           project_id   TEXT,
           tool_name    TEXT NOT NULL,
           target_path  TEXT,
           args_preview TEXT,
           result       TEXT,
           created      TEXT NOT NULL DEFAULT (datetime('now','localtime'))
         );
         CREATE INDEX IF NOT EXISTS idx_tool_call_log_session ON tool_call_log(session_id, created);
         CREATE INDEX IF NOT EXISTS idx_tool_call_log_project ON tool_call_log(project_id, created);",
    )?;
    // V31(学习规划学科感知 P1):plans 加学科三列。NULL = 旧计划/未识别 → 通用模板。
    //   - subject:归一后的附录 key(math/english/physics/chinese/programming/other);
    //   - grade_band:primary/junior/senior/university/adult;
    //   - exam_target:中考/高考/四六级/考研/兴趣等自由文本。
    ensure_column(tx, "plans", "subject", "TEXT")?;
    ensure_column(tx, "plans", "grade_band", "TEXT")?;
    ensure_column(tx, "plans", "exam_target", "TEXT")?;
    // V32(学习规划 P2 每日任务):study_tasks 表 —— 阶段 topics × daily_minutes 的确定性切分。
    //   - kind:learn(学新材料) / quiz(检索练习) / redo(错题重做) / review(间隔复习);
    //   - status:pending / done;node_id 关联知识点(review/redo 必有,learn 可为 NULL 兜底);
    //   - date 为本地日期 YYYY-MM-DD,复习任务日期由现有 review 排期给出。
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS study_tasks (
           id         INTEGER PRIMARY KEY AUTOINCREMENT,
           plan_id    TEXT NOT NULL,
           date       TEXT NOT NULL,
           kind       TEXT NOT NULL DEFAULT 'learn',
           node_id    INTEGER,
           node       TEXT NOT NULL DEFAULT '',
           minutes    INTEGER NOT NULL DEFAULT 25,
           status     TEXT NOT NULL DEFAULT 'pending',
           created    TEXT NOT NULL DEFAULT '',
           done_at    TEXT
         );
         CREATE INDEX IF NOT EXISTS idx_study_tasks_plan_date ON study_tasks(plan_id, date, status);",
    )?;
    // V33(学习规划 P3 修订):
    //   - plans.preferences:用户明确的内容/格式要求(NULL = 按模板默认);
    //   - study_units.title 与 node_name 恒等,属冗余字段,删除(API 不再暴露)。
    ensure_column(tx, "plans", "preferences", "TEXT")?;
    let has_unit_title: i64 = tx
        .query_row(
            "SELECT COUNT(*) FROM pragma_table_info('study_units') WHERE name='title'",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    if has_unit_title > 0 {
        tx.execute_batch("ALTER TABLE study_units DROP COLUMN title;")?;
    }
    // V34→V35(学习中心文件化):题库与试卷不再使用 db 表,数据落在
    //   <data_dir>/learningcenter/(bank/<scope>/<id>.json、papers/<id>.json)。
    // 旧三表(question_bank / study_papers / study_paper_items)由
    //   study::learn::export_legacy_tables 在 migrate 之前导出为文件并 DROP;
    // 此处不再建表,新装环境天然无此三表。
    // V36(P1):断流/报错时保留已生成正文,partial=1 表示该条回答被中断。
    ensure_column(tx, "messages", "partial", "INTEGER NOT NULL DEFAULT 0")?;
    // V37(D7 可解释性):会话事件追加表,回答「模型当时看到了什么」;payload 为 JSON。
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS session_events (
           id         INTEGER PRIMARY KEY AUTOINCREMENT,
           session_id TEXT NOT NULL,
           kind       TEXT NOT NULL,
           payload    TEXT NOT NULL DEFAULT '',
           created    TEXT NOT NULL DEFAULT (datetime('now','localtime'))
         );
         CREATE INDEX IF NOT EXISTS idx_session_events_session ON session_events(session_id, id);
         CREATE INDEX IF NOT EXISTS idx_session_events_kind ON session_events(session_id, kind, id);",
    )?;
    // V38(M2 产物事件):deliverables 表。模型通过 present 工具显式声明本轮产物,
    //   先以 message_id=NULL 暂存,助手消息落库时绑定到该条消息(message_id)后即可按消息回读。
    //   path 存工作区相对路径(工作区外文件存绝对路径);不存 base64、不存临时路径。
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS deliverables (
           id         INTEGER PRIMARY KEY AUTOINCREMENT,
           session_id TEXT NOT NULL,
           message_id INTEGER,
           kind       TEXT NOT NULL DEFAULT 'file',
           path       TEXT NOT NULL,
           name       TEXT NOT NULL DEFAULT '',
           mime       TEXT,
           size       INTEGER,
           note       TEXT,
           created    TEXT NOT NULL DEFAULT (datetime('now','localtime'))
         );
         CREATE INDEX IF NOT EXISTS idx_deliverables_session ON deliverables(session_id, id);
         CREATE INDEX IF NOT EXISTS idx_deliverables_message ON deliverables(message_id);
         CREATE INDEX IF NOT EXISTS idx_deliverables_pending ON deliverables(session_id, message_id);",
    )?;
    // V39/V40:按需工具加载状态 + 跨轮压缩摘要(摘要 + 已覆盖消息水位线)。
    crate::db::migrate_tool_and_compaction(tx)?;
    tx.execute_batch(MIGRATION_V44_ATTACHMENTS)?;
    tx.execute_batch(MIGRATION_V45_COPY_ASSETS)?;
    Ok(())
}
