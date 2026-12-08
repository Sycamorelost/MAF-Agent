//! messages 删除 / 清空操作(从 crud.rs 拆出)。

use rusqlite::Connection;

use crate::db;

/// 删除单条消息(同步清 FTS)。
/// 链完整性:把指向本消息的子消息(含其他分支的首条)重挂到本消息的父消息,
/// 并同步重挂 branches.fork_parent_id 引用,避免删除后其他分支可见历史被截断。
pub fn delete_one_on(conn: &Connection, id: i64) -> Result<(), String> {
    let parent: Option<i64> = conn
        .query_row("SELECT parent_id FROM messages WHERE id=?1", [id], |r| {
            r.get(0)
        })
        .ok()
        .flatten();
    // M-13:链重挂 / 分支指针 / FTS / 删行同事务,中途失败整体回滚
    let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;
    tx.execute(
        "UPDATE messages SET parent_id=?1 WHERE parent_id=?2",
        rusqlite::params![parent, id],
    )
    .map_err(|e| e.to_string())?;
    tx.execute(
        "UPDATE branches SET fork_parent_id=?1 WHERE fork_parent_id=?2",
        rusqlite::params![parent, id],
    )
    .map_err(|e| e.to_string())?;
    if let Err(e) = tx.execute("DELETE FROM messages_fts WHERE rowid=?1", [id]) {
        log::warn!("messages_fts 删除失败(rowid={id}): {e}");
    }
    // M2:产物随消息删除,避免交付卡指向已不存在的回答
    let _ = crate::deliverables::delete_by_message_on(&tx, id);
    tx.execute("DELETE FROM messages WHERE id=?1", [id])
        .map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

/// 删除单条消息(全局连接包装)。
pub fn delete_one(id: i64) -> Result<(), String> {
    let conn = db::conn().lock().map_err(|e| e.to_string())?;
    delete_one_on(&conn, id)
}

/// 删除指定分支中 id >= from_id 的全部自有消息(放弃分支尾部用;同步清 FTS)。
/// 跨分支引用被删区段的消息 / 分叉点统一重挂到 from_id 的父消息,保持链连续。
pub fn delete_from_on(
    conn: &Connection,
    session_id: &str,
    branch_id: &str,
    from_id: i64,
) -> Result<u64, String> {
    let anchor: Option<i64> = conn
        .query_row(
            "SELECT parent_id FROM messages WHERE id=?1 AND session_id=?2",
            rusqlite::params![from_id, session_id],
            |r| r.get(0),
        )
        .ok()
        .flatten();
    // M-13:跨分支重挂 / 分支指针 / FTS / 区段删行同事务
    let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;
    tx.execute(
        "UPDATE messages SET parent_id=?1 WHERE parent_id IN (
           SELECT id FROM messages WHERE session_id=?2 AND branch_id=?3 AND id>=?4)",
        rusqlite::params![anchor, session_id, branch_id, from_id],
    )
    .map_err(|e| e.to_string())?;
    tx.execute(
        "UPDATE branches SET fork_parent_id=?1 WHERE session_id=?2 AND fork_parent_id IN (
           SELECT id FROM messages WHERE session_id=?2 AND branch_id=?3 AND id>=?4)",
        rusqlite::params![anchor, session_id, branch_id, from_id],
    )
    .map_err(|e| e.to_string())?;
    if let Err(e) = tx.execute(
        "DELETE FROM messages_fts WHERE rowid IN (SELECT id FROM messages WHERE session_id=?1 AND branch_id=?2 AND id>=?3)",
        rusqlite::params![session_id, branch_id, from_id],
    ) {
        log::warn!("messages_fts 区段删除失败: {e}");
    }
    // M2:被删区段的产物一并清理(按 message_id 关联;须在消息删除前执行)
    let _ = tx.execute(
        "DELETE FROM deliverables WHERE message_id IN (
           SELECT id FROM messages WHERE session_id=?1 AND branch_id=?2 AND id>=?3)",
        rusqlite::params![session_id, branch_id, from_id],
    );
    let n = tx
        .execute(
            "DELETE FROM messages WHERE session_id=?1 AND branch_id=?2 AND id>=?3",
            rusqlite::params![session_id, branch_id, from_id],
        )
        .map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(n as u64)
}

/// 删除指定分支中 id >= from_id 的全部自有消息(全局连接包装)。
pub fn delete_from(session_id: &str, branch_id: &str, from_id: i64) -> Result<u64, String> {
    let conn = db::conn().lock().map_err(|e| e.to_string())?;
    delete_from_on(&conn, session_id, branch_id, from_id)
}

/// 更新消息内容(编辑重发用;同步更新 FTS)。
pub fn update_content(id: i64, content: &str) -> Result<(), String> {
    let conn = db::conn().lock().map_err(|e| e.to_string())?;
    // M-13:正文与 FTS 索引同事务(全局 Mutex 串行,unchecked 安全)
    let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;
    tx.execute(
        "UPDATE messages SET content=?1 WHERE id=?2",
        rusqlite::params![content, id],
    )
    .map_err(|e| e.to_string())?;
    if let Err(e) = tx.execute("DELETE FROM messages_fts WHERE rowid=?1", [id]) {
        log::warn!("messages_fts 旧索引删除失败(rowid={id}): {e}");
    }
    if let Err(e) = tx.execute(
        "INSERT INTO messages_fts(rowid, content) VALUES(?1,?2)",
        rusqlite::params![id, content],
    ) {
        log::warn!("messages_fts 重建失败(rowid={id}): {e}");
    }
    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

/// 清空指定分支的自有消息(同步清 FTS)。
/// 跨分支引用本分支消息的统一重挂到本分支分叉点;本分支保留(回到空分支状态)。
pub fn clear_on(conn: &Connection, session_id: &str, branch_id: &str) -> Result<(), String> {
    let root: Option<i64> = conn
        .query_row(
            "SELECT fork_parent_id FROM branches WHERE session_id=?1 AND branch_id=?2",
            rusqlite::params![session_id, branch_id],
            |r| r.get(0),
        )
        .ok()
        .flatten();
    // M-13:跨分支重挂 / FTS / 删行同事务
    let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;
    tx.execute(
        "UPDATE messages SET parent_id=?1 WHERE parent_id IN (
           SELECT id FROM messages WHERE session_id=?2 AND branch_id=?3)",
        rusqlite::params![root, session_id, branch_id],
    )
    .map_err(|e| e.to_string())?;
    tx.execute(
        "UPDATE branches SET fork_parent_id=?1 WHERE session_id=?2 AND branch_id<>?3 AND fork_parent_id IN (
           SELECT id FROM messages WHERE session_id=?2 AND branch_id=?3)",
        rusqlite::params![root, session_id, branch_id],
    )
    .map_err(|e| e.to_string())?;
    if let Err(e) = tx.execute(
        "DELETE FROM messages_fts WHERE rowid IN (SELECT id FROM messages WHERE session_id=?1 AND branch_id=?2)",
        rusqlite::params![session_id, branch_id],
    ) {
        log::warn!("messages_fts 清空失败: {e}");
    }
    // M2:本分支消息的产物一并清理(须在消息删除前执行)
    let _ = tx.execute(
        "DELETE FROM deliverables WHERE message_id IN (
           SELECT id FROM messages WHERE session_id=?1 AND branch_id=?2)",
        rusqlite::params![session_id, branch_id],
    );
    tx.execute(
        "DELETE FROM messages WHERE session_id=?1 AND branch_id=?2",
        rusqlite::params![session_id, branch_id],
    )
    .map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(())
}

/// 清空指定分支的自有消息(全局连接包装)。
pub fn clear(session_id: &str, branch_id: &str) -> Result<(), String> {
    let conn = db::conn().lock().map_err(|e| e.to_string())?;
    clear_on(&conn, session_id, branch_id)
}
