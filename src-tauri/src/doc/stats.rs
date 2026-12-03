//! 已解析文档的统计口径(附件中心「解析元数据」面板使用)。
//!
//! 一次 GROUP BY 取全量,避免按文件逐条查询造成 N+1。

use std::collections::HashMap;

use rusqlite::Connection;

/// 单个 (session_id, doc_id) 的解析统计。
#[derive(Debug, Clone, Default)]
pub struct DocStats {
    pub chars: i64,
    pub pages: i64,
    pub sections: i64,
    pub parsed_at: String,
}

pub type DocStatsMap = HashMap<(String, String), DocStats>;

fn stats_on(conn: &Connection) -> Result<DocStatsMap, String> {
    let mut stmt = conn
        .prepare(
            "SELECT session_id, doc_id,
                    COALESCE(SUM(length(content)), 0),
                    COUNT(DISTINCT CASE WHEN page IS NOT NULL THEN page END),
                    COUNT(DISTINCT CASE WHEN section IS NOT NULL AND section <> '' THEN section END),
                    COALESCE(MAX(created), '')
             FROM doc_chunks
             GROUP BY session_id, doc_id",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| {
            Ok((
                (r.get::<_, String>(0)?, r.get::<_, String>(1)?),
                DocStats {
                    chars: r.get(2)?,
                    pages: r.get(3)?,
                    sections: r.get(4)?,
                    parsed_at: r.get(5)?,
                },
            ))
        })
        .map_err(|e| e.to_string())?;
    let mut out = DocStatsMap::new();
    for row in rows {
        let (key, stats) = row.map_err(|e| e.to_string())?;
        out.insert(key, stats);
    }
    Ok(out)
}

/// 全部文档统计(按会话 + 内容哈希分组)。
pub(crate) fn all_on(conn: &Connection) -> Result<DocStatsMap, String> {
    stats_on(conn)
}

/// 每份文档首块正文样本,用于判定解析语言(本地启发式,不引入模型)。
pub(crate) fn samples_on(conn: &Connection) -> Result<HashMap<(String, String), String>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT c.session_id, c.doc_id, c.content
             FROM doc_chunks c
             JOIN (SELECT session_id, doc_id, MIN(ord) AS ord FROM doc_chunks GROUP BY session_id, doc_id) f
               ON f.session_id = c.session_id AND f.doc_id = c.doc_id AND f.ord = c.ord",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| {
            Ok((
                (r.get::<_, String>(0)?, r.get::<_, String>(1)?),
                r.get::<_, String>(2)?,
            ))
        })
        .map_err(|e| e.to_string())?;
    let mut out = HashMap::new();
    for row in rows {
        let (key, text) = row.map_err(|e| e.to_string())?;
        out.insert(key, text);
    }
    Ok(out)
}

/// 判定文档主体语言:中文 / 英文 / 混合 / 未知。
pub(crate) fn detect_lang(sample: &str) -> &'static str {
    let mut cjk = 0usize;
    let mut latin = 0usize;
    for c in sample.chars() {
        if matches!(c, '\u{4e00}'..='\u{9fff}') {
            cjk += 1;
        } else if c.is_ascii_alphabetic() {
            latin += 1;
        }
        if cjk + latin >= 4000 {
            break;
        }
    }
    if cjk == 0 && latin == 0 {
        "未知"
    } else if latin == 0 {
        "中文"
    } else if cjk == 0 {
        "英文"
    } else if cjk > latin * 2 {
        "中文"
    } else if latin > cjk * 2 {
        "英文"
    } else {
        "混合"
    }
}
