//! 相似条目检测(A2):同作用域 + 同 kind + 正文高重合。
//!
//! 只给「提示」不给自动合并:合并与否涉及语义取舍,由用户在记忆中心确认。
//! 从 `entries_meta.rs` 拆出,保持单文件 ≤400 行;对外仍通过 `memory::entries::*` 暴露。

use rusqlite::Connection;
use serde::Serialize;
use std::collections::HashSet;

/// 相似判定:正文二元组 Jaccard ≥ 该百分比才算「可能重复」。
pub const SIMILAR_MIN_SCORE: u8 = 60;

/// 参与比对的条目上限:超出只比对最近的这些条,避免 O(n²) 在长列表上失控。
const SIMILAR_MAX_ENTRIES: usize = 200;

/// 参与比对的正文长度上限(字符):记忆的长尾细节不影响「是否重复」的判断。
const SIMILAR_TEXT_CHARS: usize = 160;

/// 一对相似条目(供记忆中心提示合并)。
#[derive(Debug, Clone, Serialize)]
pub struct SimilarPair {
    pub a_id: i64,
    pub a_title: String,
    pub b_id: i64,
    pub b_title: String,
    /// 0~100,越大越像。
    pub score: u8,
}

/// 参与比对的条目(id、标题、kind、正文二元组)。
struct Comparable {
    id: i64,
    title: String,
    kind: String,
    grams: HashSet<(char, char)>,
}

/// 归一化:小写、只留字母/数字/汉字,去掉空白与标点(中英混排下仍可比较)。
fn norm_chars(text: &str) -> Vec<char> {
    text.chars()
        .flat_map(|c| c.to_lowercase())
        .filter(|c| c.is_alphanumeric())
        .collect()
}

/// 二元组集合;不足两个字时返回空集(短到无法判断时报 0 比误报更安全)。
fn grams(text: &str) -> HashSet<(char, char)> {
    let chars = norm_chars(text);
    let mut set = HashSet::new();
    if chars.len() < 2 {
        return set;
    }
    for w in chars.windows(2) {
        set.insert((w[0], w[1]));
    }
    set
}

/// Jaccard 相似度(0~100)。
fn jaccard(a: &HashSet<(char, char)>, b: &HashSet<(char, char)>) -> u8 {
    if a.is_empty() || b.is_empty() {
        return 0;
    }
    let inter = a.intersection(b).count();
    let union = a.union(b).count();
    if union == 0 {
        return 0;
    }
    ((inter * 100) / union) as u8
}

/// 查找同一作用域内高度重合的条目对(仅 active / candidate,跨 kind 不比较)。
pub fn similar(
    conn: &Connection,
    scope: &str,
    owner_id: &str,
    min_score: u8,
    limit: usize,
) -> Result<Vec<SimilarPair>, String> {
    let list = super::entries::list(conn, Some(scope), Some(owner_id), None, None)?;
    let items: Vec<Comparable> = list
        .into_iter()
        .filter(|e| e.status == "active" || e.status == "candidate")
        .take(SIMILAR_MAX_ENTRIES)
        .map(|e| {
            let text: String = e
                .content
                .chars()
                .chain(std::iter::once(' '))
                .chain(e.title.chars())
                .take(SIMILAR_TEXT_CHARS)
                .collect();
            Comparable {
                id: e.id,
                title: e.title,
                kind: e.kind,
                grams: grams(&text),
            }
        })
        .collect();

    let mut pairs: Vec<SimilarPair> = Vec::new();
    for i in 0..items.len() {
        for j in (i + 1)..items.len() {
            if items[i].kind != items[j].kind {
                continue;
            }
            let score = jaccard(&items[i].grams, &items[j].grams);
            if score >= min_score {
                pairs.push(SimilarPair {
                    a_id: items[i].id,
                    a_title: items[i].title.clone(),
                    b_id: items[j].id,
                    b_title: items[j].title.clone(),
                    score,
                });
            }
        }
    }
    pairs.sort_by(|a, b| b.score.cmp(&a.score).then(a.a_id.cmp(&b.a_id)));
    pairs.truncate(limit.clamp(1, 200));
    Ok(pairs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::params;

    /// 相似检测用的最小条目表(列与 `ENTRY_COLS` 对齐)。
    fn conn() -> Connection {
        let c = Connection::open_in_memory().unwrap();
        c.execute_batch(
            "CREATE TABLE memory_entries (
               id INTEGER PRIMARY KEY AUTOINCREMENT, scope TEXT NOT NULL,
               owner_id TEXT NOT NULL DEFAULT '', kind TEXT NOT NULL DEFAULT 'fact',
               title TEXT NOT NULL DEFAULT '', content TEXT NOT NULL DEFAULT '',
               source TEXT NOT NULL DEFAULT 'manual', status TEXT NOT NULL DEFAULT 'active',
               pinned INTEGER NOT NULL DEFAULT 0, confidence REAL NOT NULL DEFAULT 1.0,
               dedupe_key TEXT NOT NULL DEFAULT '', source_session TEXT, source_msg_id INTEGER,
               created TEXT NOT NULL DEFAULT '', updated TEXT NOT NULL DEFAULT '');",
        )
        .unwrap();
        c
    }

    fn insert(c: &Connection, kind: &str, title: &str, content: &str) -> i64 {
        c.execute(
            "INSERT INTO memory_entries(scope, owner_id, kind, title, content, created, updated) \
             VALUES('session','s1',?1,?2,?3,'t','t')",
            params![kind, title, content],
        )
        .unwrap();
        c.last_insert_rowid()
    }

    #[test]
    fn similar_pairs_need_same_kind_and_high_overlap() {
        let c = conn();
        let a = insert(
            &c,
            "fact",
            "注入预算",
            "记忆注入预算默认 2000 tokens,超出按优先级裁剪",
        );
        let b = insert(
            &c,
            "fact",
            "注入预算(重复)",
            "记忆注入预算默认 2000 tokens,超出时按优先级裁剪条目",
        );
        insert(&c, "preference", "深色主题", "界面统一使用深色主题");
        insert(&c, "fact", "构建命令", "前端构建使用 vite build");

        let pairs = similar(&c, "session", "s1", SIMILAR_MIN_SCORE, 10).unwrap();
        assert!(
            pairs
                .iter()
                .any(|p| (p.a_id == a && p.b_id == b) || (p.a_id == b && p.b_id == a)),
            "同 kind 高重合应被判为相似: {pairs:?}"
        );
        assert!(pairs.iter().all(|p| p.score >= SIMILAR_MIN_SCORE));
    }

    #[test]
    fn similar_ignores_rejected_and_other_scope() {
        let c = conn();
        insert(&c, "fact", "同一件事", "内容完全一致的条目正文");
        let b = insert(&c, "fact", "同一件事", "内容完全一致的条目正文");
        c.execute(
            "UPDATE memory_entries SET status='rejected' WHERE id=?1",
            params![b],
        )
        .unwrap();
        assert!(
            similar(&c, "session", "s1", SIMILAR_MIN_SCORE, 10)
                .unwrap()
                .is_empty(),
            "已拒绝条目不应参与比对"
        );
        assert!(
            similar(&c, "global", "", SIMILAR_MIN_SCORE, 10)
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn jaccard_bounds() {
        let x = grams("记忆注入预算");
        assert_eq!(jaccard(&x, &x), 100);
        assert_eq!(jaccard(&x, &grams("完全无关的内容")), 0);
        assert_eq!(jaccard(&HashSet::new(), &x), 0);
    }
}
