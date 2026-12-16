//! 工作台域搜索:tasks(标题/目标) / decisions(问题/答案/摘要) / deliverables(文件名/备注)。
//!
//! P0-3 / B8:全局搜索原本只覆盖会话/消息/笔记/附件/memory.md,任务中心与决策面板搜不到,
//! 形成"看得见的东西搜不到"盲区。这里以纯 SQL LIKE 三路补齐(数据量小、索引已在),
//! 不引入新 FTS 表,不与 messages_fts 重复造轮子。

use rusqlite::Connection;
use serde::Serialize;

/// 任务命中:点击跳转到任务中心并高亮该卡(由前端按 id 路由)。
#[derive(Debug, Serialize)]
pub struct TaskHit {
    pub id: String,
    pub session_id: String,
    pub session_title: String,
    pub title: String,
    /// 命中片段(目标前后各 60 字符)。
    pub snippet: String,
    pub status: String,
    pub updated: String,
}

/// 决策命中:topic + questions/answers JSON 拼接,点击跳回会话并滚动到对应 run。
#[derive(Debug, Serialize)]
pub struct DecisionHit {
    pub decision_id: String,
    pub session_id: String,
    pub session_title: String,
    pub topic: String,
    /// 命中片段(取 summary / note / questions 拼接后截取)。
    pub snippet: String,
    pub status: String,
    pub created: String,
}

/// 产物命中:文件名 / 备注 / 路径,点击可在会话中定位该产物卡片。
#[derive(Debug, Serialize)]
pub struct DeliverableHit {
    pub id: i64,
    pub session_id: String,
    pub session_title: String,
    pub message_id: Option<i64>,
    pub name: String,
    pub path: String,
    pub note: String,
    pub created: String,
}

/// 生成"命中片段":在 text 中找到首个小写命中,截取前后各 60 字符并加省略号。
fn snippet_around(text: &str, needle_lower: &str) -> String {
    let lower = text.to_lowercase();
    let Some(idx) = lower.find(needle_lower) else {
        return String::new();
    };
    // 按字符切(中文不丢)
    let prefix: String = text.chars().take_while(|_| true).collect();
    let char_idx = lower[..idx].chars().count();
    let chars: Vec<char> = prefix.chars().collect();
    let start = char_idx.saturating_sub(60);
    let end = (char_idx + needle_lower.chars().count() + 60).min(chars.len());
    let mut out: String = chars[start..end].iter().collect();
    out = out.replace('\n', " ").trim().to_string();
    if start > 0 {
        out = format!("…{out}");
    }
    if end < chars.len() {
        out = format!("{out}…");
    }
    out
}

/// 1. 任务搜索:标题 / 目标(goal)命中。
pub fn search_tasks(conn: &Connection, q: &str, limit: usize) -> Result<Vec<TaskHit>, String> {
    let like = format!("%{}%", q.replace('%', "\\%").replace('_', "\\_"));
    let mut stmt = conn
        .prepare(
            "SELECT t.id, t.session_id, COALESCE(s.title,''), t.title, t.goal, t.status, t.updated
               FROM tasks t
               LEFT JOIN sessions s ON s.id = t.session_id
              WHERE t.title LIKE ?1 ESCAPE '\\' OR t.goal LIKE ?1 ESCAPE '\\'
              ORDER BY t.updated DESC
              LIMIT ?2",
        )
        .map_err(|e| format!("任务搜索失败: {e}"))?;
    let rows = stmt
        .query_map([like, limit.to_string()], |r| {
            let title: String = r.get(3)?;
            let goal: String = r.get(4)?;
            // snippet 优先取 goal 命中;未命中则取 title 本身
            let snip = if goal.to_lowercase().contains(&q.to_lowercase()) {
                snippet_around(&goal, &q.to_lowercase())
            } else {
                title.clone()
            };
            Ok(TaskHit {
                id: r.get(0)?,
                session_id: r.get(1)?,
                session_title: r.get(2)?,
                title,
                snippet: snip,
                status: r.get(5)?,
                updated: r.get(6)?,
            })
        })
        .map_err(|e| format!("任务行读取失败: {e}"))?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r.map_err(|e| format!("任务行解析失败: {e}"))?);
    }
    Ok(out)
}

/// 2. 决策搜索:topic / summary / note / questions / answers。
pub fn search_decisions(conn: &Connection, q: &str, limit: usize) -> Result<Vec<DecisionHit>, String> {
    let like = format!("%{}%", q.replace('%', "\\%").replace('_', "\\_"));
    let mut stmt = conn
        .prepare(
            "SELECT d.decision_id, d.session_id, COALESCE(s.title,''),
                    d.topic, d.summary, d.note, d.questions, d.answers, d.status, d.created
               FROM decisions d
               LEFT JOIN sessions s ON s.id = d.session_id
              WHERE d.topic LIKE ?1 ESCAPE '\\'
                 OR d.summary LIKE ?1 ESCAPE '\\'
                 OR d.note LIKE ?1 ESCAPE '\\'
                 OR d.questions LIKE ?1 ESCAPE '\\'
                 OR d.answers LIKE ?1 ESCAPE '\\'
              ORDER BY d.created DESC
              LIMIT ?2",
        )
        .map_err(|e| format!("决策搜索失败: {e}"))?;
    let rows = stmt
        .query_map([like, limit.to_string()], |r| {
            let topic: String = r.get(3)?;
            let summary: String = r.get(4)?;
            let note: String = r.get(5)?;
            let questions: String = r.get(6)?;
            let answers: String = r.get(7)?;
            let joined = format!("{summary} · {note} · {questions} · {answers}");
            let snip = snippet_around(&joined, &q.to_lowercase());
            Ok(DecisionHit {
                decision_id: r.get(0)?,
                session_id: r.get(1)?,
                session_title: r.get(2)?,
                topic,
                snippet: snip,
                status: r.get(8)?,
                created: r.get(9)?,
            })
        })
        .map_err(|e| format!("决策行读取失败: {e}"))?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r.map_err(|e| format!("决策行解析失败: {e}"))?);
    }
    Ok(out)
}

/// 3. 产物搜索:name / path / note 命中。
pub fn search_deliverables(
    conn: &Connection,
    q: &str,
    limit: usize,
) -> Result<Vec<DeliverableHit>, String> {
    let like = format!("%{}%", q.replace('%', "\\%").replace('_', "\\_"));
    let mut stmt = conn
        .prepare(
            "SELECT d.id, d.session_id, COALESCE(s.title,''), d.message_id,
                    d.name, d.path, COALESCE(d.note,''), d.created
               FROM deliverables d
               LEFT JOIN sessions s ON s.id = d.session_id
              WHERE d.name LIKE ?1 ESCAPE '\\'
                 OR d.path LIKE ?1 ESCAPE '\\'
                 OR COALESCE(d.note,'') LIKE ?1 ESCAPE '\\'
              ORDER BY d.id DESC
              LIMIT ?2",
        )
        .map_err(|e| format!("产物搜索失败: {e}"))?;
    let rows = stmt
        .query_map([like, limit.to_string()], |r| {
            Ok(DeliverableHit {
                id: r.get(0)?,
                session_id: r.get(1)?,
                session_title: r.get(2)?,
                message_id: r.get(3)?,
                name: r.get(4)?,
                path: r.get(5)?,
                note: r.get(6)?,
                created: r.get(7)?,
            })
        })
        .map_err(|e| format!("产物行读取失败: {e}"))?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r.map_err(|e| format!("产物行解析失败: {e}"))?);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::schema;

    fn mem() -> Connection {
        let c = Connection::open_in_memory().unwrap();
        schema::migrate(&c).unwrap();
        c
    }

    fn seed_session(conn: &Connection, id: &str, title: &str) {
        conn.execute(
            "INSERT INTO sessions(id, title, created, updated) VALUES(?1,?2,'2026-12-14T09:00:00+08:00','2026-12-14T09:00:00+08:00')",
            [id, title],
        )
        .unwrap();
    }

    #[test]
    fn search_tasks_hits_title_and_goal() {
        let conn = mem();
        seed_session(&conn, "s1", "实验会话");
        conn.execute(
            "INSERT INTO tasks(id, session_id, title, goal, status, priority, phase, created, updated)
             VALUES('t1','s1','跑通实验','验证样本A收敛','running','normal','executing','2026-12-14T09:00:00+08:00','2026-12-14T09:00:00+08:00')",
            [],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO tasks(id, session_id, title, goal, status, priority, phase, created, updated)
             VALUES('t2','s1','写周报','总结本周进度','done','normal','executing','2026-12-14T09:00:00+08:00','2026-12-14T09:00:00+08:00')",
            [],
        )
        .unwrap();

        let by_goal = search_tasks(&conn, "样本A", 5).unwrap();
        assert_eq!(by_goal.len(), 1);
        assert_eq!(by_goal[0].id, "t1");
        assert!(by_goal[0].snippet.contains("样本A"));
        assert_eq!(by_goal[0].session_title, "实验会话");

        let by_title = search_tasks(&conn, "周报", 5).unwrap();
        assert_eq!(by_title.len(), 1);
        assert_eq!(by_title[0].id, "t2");
    }

    #[test]
    fn search_decisions_hits_topic_and_summary() {
        let conn = mem();
        seed_session(&conn, "s1", "评审会话");
        conn.execute(
            "INSERT INTO decisions(decision_id, session_id, topic, summary, questions, answers, status, created)
             VALUES('d1','s1','要不要引入新依赖','建议先看体积影响','[]','[]','pending','2026-12-14T09:00:00+08:00')",
            [],
        )
        .unwrap();
        let hits = search_decisions(&conn, "体积影响", 5).unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].decision_id, "d1");
        assert!(hits[0].snippet.contains("体积影响"));
    }

    #[test]
    fn search_deliverables_hits_name_and_note() {
        let conn = mem();
        seed_session(&conn, "s1", "导出会话");
        conn.execute(
            "INSERT INTO deliverables(session_id, message_id, kind, path, name, note, created)
             VALUES('s1', NULL, 'file', 'out/chart.png', 'chart.png', '主图', '2026-12-14T09:00:00')",
            [],
        )
        .unwrap();
        let by_name = search_deliverables(&conn, "chart", 5).unwrap();
        assert_eq!(by_name.len(), 1);
        assert_eq!(by_name[0].name, "chart.png");
        let by_note = search_deliverables(&conn, "主图", 5).unwrap();
        assert_eq!(by_note.len(), 1);
    }

    #[test]
    fn snippet_around_truncates_and_adds_ellipsis() {
        let text = "前缀内容".repeat(30) + "命中词" + &"后缀内容".repeat(30);
        let snip = snippet_around(&text, "命中词");
        assert!(snip.starts_with('…'));
        assert!(snip.ends_with('…'));
        assert!(snip.contains("命中词"));
    }
}
