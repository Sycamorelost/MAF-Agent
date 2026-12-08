//! 状态岛(S5)数据层:聚合统计 / 文件中转 / 快捷方式的查询。
//!
//! 从 `island` 主模块拆出,控制单文件行数(≤400,由 fileSize 守卫强制)。

use rusqlite::Connection;
use serde::Serialize;

use crate::db;

/// 横条展示的聚合数据(事件 payload)。
#[derive(Debug, Clone, Serialize)]
pub struct IslandStats {
    pub running_tasks: i64,
    pub pending_tasks: i64,
    pub stash_count: i64,
    pub pins_count: i64,
    pub pending_decisions: i64,
}

/// 文件中转条目。
#[derive(Debug, Clone, Serialize)]
pub struct StashItem {
    pub id: i64,
    pub name: String,
    pub kind: String,
    /// 托管副本路径(位于 `<数据目录>/island_stash/`,中转站操作只动这份)。
    pub path: String,
    /// 源文件路径(空串 = 旧记录,未托管副本)。
    pub source_path: String,
    pub size: i64,
    pub created_at: String,
    pub expires_at: Option<String>,
}

/// 快捷方式条目。
#[derive(Debug, Clone, Serialize)]
pub struct PinItem {
    pub id: i64,
    pub label: String,
    pub target: String,
    pub kind: String,
    pub sort_order: i64,
}

/// 取全局 DB 连接(互斥锁守卫)。
pub fn lock() -> Result<std::sync::MutexGuard<'static, Connection>, String> {
    db::conn().lock().map_err(|e| e.to_string())
}

fn count(conn: &Connection, sql: &str) -> i64 {
    conn.query_row(sql, [], |r| r.get::<_, i64>(0)).unwrap_or(0)
}

/// 聚合横条数据:运行中 / 待处理任务、中转数、快捷方式数、待决策数。
pub fn query_stats(conn: &Connection) -> IslandStats {
    IslandStats {
        running_tasks: count(conn, "SELECT COUNT(*) FROM tasks WHERE status='running'"),
        pending_tasks: count(conn, "SELECT COUNT(*) FROM tasks WHERE status='pending'"),
        stash_count: count(conn, "SELECT COUNT(*) FROM island_stash"),
        pins_count: count(conn, "SELECT COUNT(*) FROM island_pins"),
        pending_decisions: count(
            conn,
            "SELECT COUNT(*) FROM decisions WHERE status='pending'",
        ),
    }
}

/// 文件中转列表(最近 200 条)。
pub fn list_stash(conn: &Connection) -> Result<Vec<StashItem>, String> {
    let mut st = conn
        .prepare(
            "SELECT id, name, kind, path, source_path, size, created_at, expires_at
             FROM island_stash ORDER BY id DESC LIMIT 200",
        )
        .map_err(|e| format!("中转列表查询失败: {e}"))?;
    let rows = st
        .query_map([], |r| {
            Ok(StashItem {
                id: r.get(0)?,
                name: r.get(1)?,
                kind: r.get(2)?,
                path: r.get(3)?,
                source_path: r.get(4)?,
                size: r.get(5)?,
                created_at: r.get(6)?,
                expires_at: r.get(7)?,
            })
        })
        .map_err(|e| format!("中转列表读取失败: {e}"))?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r.map_err(|e| format!("中转行解析失败: {e}"))?);
    }
    Ok(out)
}

/// 快捷方式列表(按 sort_order 升序)。
pub fn list_pins(conn: &Connection) -> Result<Vec<PinItem>, String> {
    let mut st = conn
        .prepare(
            "SELECT id, label, target, kind, sort_order
             FROM island_pins ORDER BY sort_order ASC, id ASC",
        )
        .map_err(|e| format!("快捷方式查询失败: {e}"))?;
    let rows = st
        .query_map([], |r| {
            Ok(PinItem {
                id: r.get(0)?,
                label: r.get(1)?,
                target: r.get(2)?,
                kind: r.get(3)?,
                sort_order: r.get(4)?,
            })
        })
        .map_err(|e| format!("快捷方式读取失败: {e}"))?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r.map_err(|e| format!("快捷方式行解析失败: {e}"))?);
    }
    Ok(out)
}
