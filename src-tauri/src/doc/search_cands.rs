//! 覆盖率打分候选(路 B)。

use rusqlite::Connection;

/// 覆盖率打分候选块(路 B:LIKE 粗筛 + 「命中覆盖率 × 词长权重」打分)。
pub(crate) struct Cand {
    pub(crate) id: i64,
    pub(crate) doc_name: String,
    pub(crate) ord: i64,
    pub(crate) page: Option<i64>,
    pub(crate) section: String,
    pub(crate) content: String,
    pub(crate) cov_score: i64,
    /// 命中的最长 token(用于截取片段)。
    pub(crate) best: String,
}

/// 路 B:覆盖率候选。SQL 层按 token 粗筛,内存按覆盖率打分。
pub(crate) fn coverage_candidates(
    conn: &Connection,
    session_id: &str,
    tokens: &[String],
    doc_hint: Option<&str>,
) -> Result<Vec<Cand>, String> {
    let mut sql = String::from(
        "SELECT id, doc_name, ord, page, section, content FROM doc_chunks WHERE session_id=?",
    );
    let mut values: Vec<rusqlite::types::Value> =
        vec![rusqlite::types::Value::Text(session_id.to_string())];
    if let Some(h) = doc_hint {
        sql.push_str(" AND (doc_id=? OR doc_name LIKE '%'||?||'%')");
        values.push(rusqlite::types::Value::Text(h.to_string()));
        values.push(rusqlite::types::Value::Text(h.to_string()));
    }
    // 块级粗筛:正文或章节标题命中任一 token 即进入打分阶段(比全表拉取快一个量级,R15)。
    sql.push_str(" AND (");
    for (i, t) in tokens.iter().enumerate() {
        if i > 0 {
            sql.push_str(" OR ");
        }
        sql.push_str("(content || ' ' || section) LIKE ?");
        values.push(rusqlite::types::Value::Text(format!("%{t}%")));
    }
    sql.push(')');
    sql.push_str(" ORDER BY ord");

    let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(rusqlite::params_from_iter(values.iter()), |r| {
            Ok((
                r.get::<_, i64>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, Option<i64>>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, String>(5)?,
            ))
        })
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;

    let mut cands: Vec<Cand> = Vec::new();
    for (id, doc_name, ord, page, section, content) in rows {
        // 章节标题也参与打分:用户常问「第 3 章说了什么」,标题本身就是答案线索。
        let lower = format!("{section} {content}").to_lowercase();
        let mut matched = 0i64; // 命中 token 数:覆盖越多越相关
        let mut weight = 0i64; // 词长平方 × 出现次数(封顶 3):长词更具体
        let mut best = String::new();
        let mut best_len = 0usize;
        for t in tokens {
            let c = lower.matches(t.as_str()).count() as i64;
            if c > 0 {
                matched += 1;
                let len = t.chars().count() as i64;
                weight += len * len * c.min(3);
                if t.chars().count() > best_len {
                    best_len = t.chars().count();
                    best.clone_from(t);
                }
            }
        }
        if matched > 0 {
            cands.push(Cand {
                id,
                doc_name,
                ord,
                page,
                section,
                content,
                cov_score: matched * 1000 + weight,
                best,
            });
        }
    }
    cands.sort_by(|a, b| {
        b.cov_score
            .cmp(&a.cov_score)
            .then_with(|| a.ord.cmp(&b.ord))
    });
    Ok(cands)
}
