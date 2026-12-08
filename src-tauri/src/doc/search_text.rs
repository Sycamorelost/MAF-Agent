//! 检索词切分与片段截取。

use crate::retrieval::strip_stopwords;

/// CJK 连续片段 → 2 字 / 3 字 n-gram(短片段保留整词)。
/// 中文没有空格分词,按整句做字面匹配几乎不可能命中;n-gram 近似倒排索引。
fn push_cjk_ngrams(run: &[char], out: &mut Vec<String>) {
    match run.len() {
        0 | 1 => {}
        2 => {
            out.push(run.iter().collect());
        }
        3 => {
            out.push(run.iter().collect());
            for w in run.windows(2) {
                out.push(w.iter().collect());
            }
        }
        _ => {
            for w in run.windows(2) {
                out.push(w.iter().collect());
            }
            for w in run.windows(3) {
                out.push(w.iter().collect());
            }
            if run.len() <= 4 {
                out.push(run.iter().collect());
            }
        }
    }
}

/// 把检索词切成有效 token:ASCII 词(≥2 字符)+ 中文 2~3 字 n-gram。
/// 返回去重后的 token,长 token 优先,最多 24 个(控制 SQL 参数与噪声)。
pub fn query_tokens(query: &str) -> Vec<String> {
    let cleaned = strip_stopwords(query);
    let mut out: Vec<String> = Vec::new();
    let mut ascii = String::new();
    let mut cjk: Vec<char> = Vec::new();
    for c in cleaned.chars() {
        let is_cjk = ('\u{4e00}'..='\u{9fff}').contains(&c);
        if c.is_ascii_alphanumeric() {
            if !cjk.is_empty() {
                push_cjk_ngrams(&cjk, &mut out);
                cjk.clear();
            }
            ascii.push(c);
        } else if is_cjk {
            if !ascii.is_empty() {
                if ascii.chars().count() >= 2 {
                    out.push(std::mem::take(&mut ascii));
                } else {
                    ascii.clear();
                }
            }
            cjk.push(c);
        } else {
            if !ascii.is_empty() {
                if ascii.chars().count() >= 2 {
                    out.push(std::mem::take(&mut ascii));
                } else {
                    ascii.clear();
                }
            }
            if !cjk.is_empty() {
                push_cjk_ngrams(&cjk, &mut out);
                cjk.clear();
            }
        }
    }
    if ascii.chars().count() >= 2 {
        out.push(ascii);
    }
    if !cjk.is_empty() {
        push_cjk_ngrams(&cjk, &mut out);
    }

    // 长 token 更具体:按「长度降序 + 字面升序」排序,保证相同 token 相邻,
    // 再去重并保留前 24 个(控制 SQL 参数与噪声)。
    out.sort_by(|a, b| {
        b.chars()
            .count()
            .cmp(&a.chars().count())
            .then_with(|| a.cmp(b))
    });
    out.dedup();
    out.truncate(24);
    out
}

/// 片段截取:命中位置前后各 60 字符。
pub(super) fn snippet_of(content: &str, token: &str) -> String {
    let flat = content.split_whitespace().collect::<Vec<_>>().join(" ");
    let lower = flat.to_lowercase();
    let Some(pos) = lower.find(token) else {
        return flat.chars().take(120).collect();
    };
    let chars: Vec<char> = flat.chars().collect();
    let byte_pos = lower[..pos].chars().count();
    let start = byte_pos.saturating_sub(60);
    let end = (byte_pos + token.chars().count() + 60).min(chars.len());
    let head = if start > 0 { "…" } else { "" };
    let tail = if end < chars.len() { "…" } else { "" };
    format!(
        "{head}{}{tail}",
        chars[start..end].iter().collect::<String>()
    )
}
