//! 本地 n-gram 相似度自查（S2-5）。
//!
//! 纯离线、不上传任何原文：对给定文本抽取 2-gram / 3-gram 频次，
//! 与内置的"常见 AI 套话 n-gram"做 Dice 系数比对，输出相似度百分比。
//! 目的是让作者看到自己文本里的 AI 腔调密度，不是做抄袭检测。

/// 默认 AI 套话 n-gram 库（短句，匹配时按字面包含）。
const DEFAULT_BOTSPEECH: &[&str] = &[
    "总的来说",
    "综上所述",
    "由此可见",
    "不难发现",
    "值得注意的是",
    "需要指出的是",
    "不可否认",
    "在这个意义上",
    "从某种角度看",
    "换句话说",
    "可以说",
    "总而言之",
    "基于以上",
    "综上所述",
    "这让我想到",
    "仿佛一切都",
    "不知为何",
    "内心深处",
    "一种莫名的",
    "时间仿佛在这一刻",
    "空气中弥漫着",
    "一切都那么",
    "命运的齿轮",
    "如同潮水般",
    "思绪万千",
    "心中涌起",
    "不由得",
    "情不自禁",
    "嘴角微微上扬",
    "眼中闪过一丝",
    "声音低沉",
    "微微一笑",
    "点了点头",
    "摇了摇头",
];

/// 相似度报告。
#[derive(Debug, Clone)]
pub(crate) struct SimilarityReport {
    /// 2-gram Dice 系数（0..1）。
    pub(crate) bigram_dice: f64,
    /// 3-gram Dice 系数。
    pub(crate) trigram_dice: f64,
    /// 命中的套话片段（最多 10 条）。
    pub(crate) matches: Vec<Match>,
}

#[derive(Debug, Clone)]
pub(crate) struct Match {
    pub(crate) phrase: String,
    pub(crate) occurrences: usize,
}

/// 比对文本与内置 AI 套话库。
pub(crate) fn scan(text: &str) -> SimilarityReport {
    let bigrams = ngrams(text, 2);
    let trigrams = ngrams(text, 3);
    let bot_bigrams = DEFAULT_BOTSPEECH
        .iter()
        .filter(|s| s.chars().count() >= 2)
        .flat_map(|s| ngrams(s, 2))
        .collect::<Vec<_>>();
    let bot_trigrams = DEFAULT_BOTSPEECH
        .iter()
        .filter(|s| s.chars().count() >= 3)
        .flat_map(|s| ngrams(s, 3))
        .collect::<Vec<_>>();
    let bigram_dice = dice(&bigrams, &bot_bigrams);
    let trigram_dice = dice(&trigrams, &bot_trigrams);
    let mut matches = Vec::new();
    for phrase in DEFAULT_BOTSPEECH {
        if phrase.is_empty() {
            continue;
        }
        let occurrences = text.matches(*phrase).count();
        if occurrences > 0 {
            matches.push(Match {
                phrase: phrase.to_string(),
                occurrences,
            });
        }
    }
    matches.sort_by(|a, b| b.occurrences.cmp(&a.occurrences));
    matches.truncate(10);
    SimilarityReport {
        bigram_dice,
        trigram_dice,
        matches,
    }
}

fn ngrams(text: &str, n: usize) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() < n {
        return Vec::new();
    }
    let mut out = Vec::new();
    for i in 0..=chars.len() - n {
        let s: String = chars[i..i + n].iter().collect();
        out.push(s);
    }
    out
}

fn dice<T: Eq + std::hash::Hash + Clone>(a: &[T], b: &[T]) -> f64 {
    use std::collections::HashSet;
    let sa: HashSet<_> = a.iter().cloned().collect();
    let sb: HashSet<_> = b.iter().cloned().collect();
    if sa.is_empty() || sb.is_empty() {
        return 0.0;
    }
    let inter = sa.intersection(&sb).count() as f64;
    2.0 * inter / (sa.len() + sb.len()) as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_text_zero() {
        let r = scan("");
        assert_eq!(r.bigram_dice, 0.0);
        assert_eq!(r.trigram_dice, 0.0);
        assert!(r.matches.is_empty());
    }

    #[test]
    fn catches_botspeech() {
        let text = "总的来说，由此可见，命运的齿轮开始转动。他微微一笑，点了点头。";
        let r = scan(text);
        assert!(r.bigram_dice > 0.0);
        assert!(r.matches.iter().any(|m| m.phrase.contains("总的来说")));
        assert!(r.matches.iter().any(|m| m.phrase.contains("微微一笑")));
    }
}
