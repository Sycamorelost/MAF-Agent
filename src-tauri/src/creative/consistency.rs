//! 一致性审计：长文创作规则层冲突检测（S2-3）。
//!
//! 只做机械可判定的规则层，不承担语义冲突（"角色突然变了性格"这种留给模型）。
//! 输出冲突表：每条带 location（章节 + 句子前 30 字）、kind（冲突类型）、evidence、suggestion。

use serde::Serialize;

use super::project::{Chapter, ForeshadowStatus, NovelProject};

/// 冲突类型枚举。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ConflictKind {
    /// 正文出现未登记的人名。
    UnregisteredCharacter,
    /// 伏笔标记为 Paid，但正文未出现 payoff_keywords。
    ForeshadowUnpaid,
    /// 章节 timeline 与上一章倒序。
    TimelineReversed,
    /// 人物禁用词或文风卡禁用词命中正文。
    ForbiddenWord,
    /// 章节在大纲中没有对应条目。
    UntrackedChapter,
}

impl ConflictKind {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::UnregisteredCharacter => "未登记人物",
            Self::ForeshadowUnpaid => "伏笔未回收",
            Self::TimelineReversed => "时间线倒序",
            Self::ForbiddenWord => "禁用词命中",
            Self::UntrackedChapter => "未在大纲登记的章节",
        }
    }
}

/// 冲突条目。
#[derive(Debug, Clone, Serialize)]
pub(crate) struct Conflict {
    pub(crate) chapter: usize,
    pub(crate) location: String,
    pub(crate) kind: ConflictKind,
    pub(crate) evidence: String,
    pub(crate) suggestion: String,
}

impl Conflict {
    fn new(chapter: usize, kind: ConflictKind, evidence: impl Into<String>) -> Self {
        Self {
            chapter,
            location: String::new(),
            kind,
            evidence: evidence.into(),
            suggestion: String::new(),
        }
    }

    fn with_location(mut self, text: &str) -> Self {
        self.location = truncate(text);
        self
    }

    fn with_suggestion(mut self, s: impl Into<String>) -> Self {
        self.suggestion = s.into();
        self
    }
}

fn truncate(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if out.chars().count() >= 40 {
            break;
        }
        out.push(c);
    }
    out
}

/// 对整个项目做一致性审计。正文合并所有章节 content。
pub(crate) fn audit(proj: &NovelProject) -> Vec<Conflict> {
    let mut out = Vec::new();
    out.extend(audit_timeline(proj));
    out.extend(audit_foreshadows(proj));
    out.extend(audit_forbidden_words(proj));
    out.extend(audit_unregistered(proj));
    out.extend(audit_untracked(proj));
    out.sort_by_key(|c| (c.chapter, c.kind as u8));
    out
}

fn audit_timeline(proj: &NovelProject) -> Vec<Conflict> {
    let mut out = Vec::new();
    let mut prev: Option<&Chapter> = None;
    for ch in &proj.chapters {
        if let Some(p) = prev {
            if !p.timeline.is_empty()
                && !ch.timeline.is_empty()
                && timeline_key(&ch.timeline) < timeline_key(&p.timeline)
            {
                out.push(
                    Conflict::new(
                        ch.index,
                        ConflictKind::TimelineReversed,
                        format!(
                            "第 {} 章 timeline=`{}`，上一章=`{}`（序位倒退）",
                            ch.index, ch.timeline, p.timeline
                        ),
                    )
                    .with_suggestion("检查世界线顺序，或在章节间插入过渡事件说明时间回退的原因。"),
                );
            }
        }
        prev = Some(ch);
    }
    out
}

/// timeline → 可比较的"排序键"。能提取出 `第 N 年/卷/季/月` 或 ISO 日期就用，否则原样返回。
fn timeline_key(s: &str) -> String {
    let digits: String = s.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.len() >= 4 {
        return digits;
    }
    s.to_string()
}

fn audit_foreshadows(proj: &NovelProject) -> Vec<Conflict> {
    let mut out = Vec::new();
    for f in &proj.foreshadows {
        if f.status != ForeshadowStatus::Paid {
            continue;
        }
        let target_chapter = f.paid_chapter.unwrap_or(usize::MAX);
        let mut searched_text = String::new();
        for ch in &proj.chapters {
            if ch.index >= target_chapter && !ch.content.is_empty() {
                searched_text.push_str(&ch.content);
                searched_text.push('\n');
            }
        }
        let any_hit = f
            .payoff_keywords
            .iter()
            .any(|kw| !kw.is_empty() && searched_text.contains(kw.as_str()));
        if !any_hit {
            out.push(
                Conflict::new(
                    target_chapter,
                    ConflictKind::ForeshadowUnpaid,
                    format!(
                        "伏笔 `{}` 已标记 paid，但回收章节（{}）之后的正文中未找到任何 payoff_keywords={:?} 命中",
                        f.id,
                        f.paid_chapter.map(|n| format!("第 {n} 章")).unwrap_or_else(|| "未指定".into()),
                        f.payoff_keywords
                    ),
                )
                .with_suggestion(
                    "在回收章节正文内插入 payoff_keywords 中至少一个关键词，或修改 status。",
                ),
            );
        }
    }
    out
}

fn audit_forbidden_words(proj: &NovelProject) -> Vec<Conflict> {
    let mut out = Vec::new();
    let banned = &proj.style.banned_words;
    for ch in &proj.chapters {
        for kw in banned {
            if kw.is_empty() {
                continue;
            }
            if let Some(snippet) = find_snippet(&ch.content, kw) {
                out.push(
                    Conflict::new(
                        ch.index,
                        ConflictKind::ForbiddenWord,
                        format!("文风禁用词 `{kw}` 命中正文"),
                    )
                    .with_location(&snippet)
                    .with_suggestion("按文风卡改写该词。"),
                );
            }
        }
        for c in &proj.characters {
            for kw in &c.forbidden {
                if kw.is_empty() {
                    continue;
                }
                if let Some(snippet) = find_snippet(&ch.content, kw) {
                    out.push(
                        Conflict::new(
                            ch.index,
                            ConflictKind::ForbiddenWord,
                            format!("人物 `{}` 的禁用词 `{kw}` 命中正文", c.name),
                        )
                        .with_location(&snippet)
                        .with_suggestion("检查是否为称谓误用，或更新人物卡。"),
                    );
                }
            }
        }
    }
    out
}

fn audit_unregistered(proj: &NovelProject) -> Vec<Conflict> {
    let mut out = Vec::new();
    let names: Vec<String> = proj
        .characters
        .iter()
        .flat_map(|c| std::iter::once(c.name.clone()).chain(c.aliases.clone()))
        .filter(|n| !n.is_empty())
        .collect();
    for ch in &proj.chapters {
        for c in &proj.characters {
            if c.name.chars().count() < 2 {
                continue;
            }
        }
        // 简化：正文中出现 2-4 个字、且不在登记列表的"疑似人名"（此处只触发一次总览警告）
        let text_bounds = collect_unknown_short_words(&ch.content, &names);
        for w in text_bounds.iter().take(5) {
            out.push(
                Conflict::new(
                    ch.index,
                    ConflictKind::UnregisteredCharacter,
                    format!("疑似人名/称谓 `{w}` 未登记到人物卡"),
                )
                .with_suggestion("若为新角色，请补充人物卡；若为笔误请改正文。"),
            );
        }
    }
    out
}

/// 收集正文里连续 2-4 个 CJK 字、且不在登记名单里的片段。
fn collect_unknown_short_words(text: &str, known: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    let mut buf = String::new();
    for c in text.chars() {
        if (0x4e00..=0x9fff).contains(&(c as u32)) {
            buf.push(c);
        } else if !buf.is_empty() {
            let n = buf.chars().count();
            if (2..=4).contains(&n) && !known.iter().any(|k| k == &buf) && !out.contains(&buf) {
                out.push(buf.clone());
            }
            buf.clear();
        }
    }
    let n = buf.chars().count();
    if (2..=4).contains(&n) && !known.iter().any(|k| k == &buf) && !out.contains(&buf) {
        out.push(buf);
    }
    out
}

fn audit_untracked(proj: &NovelProject) -> Vec<Conflict> {
    if proj.outline.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for ch in &proj.chapters {
        let heading = format!("第 {} 章", ch.index);
        if !proj
            .outline
            .iter()
            .any(|o| o.contains(&heading) || o.contains(&ch.title))
        {
            out.push(
                Conflict::new(
                    ch.index,
                    ConflictKind::UntrackedChapter,
                    format!("第 {} 章 `{}` 未在大纲中登记", ch.index, ch.title),
                )
                .with_suggestion("在大纲中补充对应条目。"),
            );
        }
    }
    out
}

fn find_snippet(text: &str, needle: &str) -> Option<String> {
    let idx = text.find(needle)?;
    let start = idx.saturating_sub(20);
    let end = (idx + needle.len() + 30).min(text.len());
    Some(text[start..end].to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::creative::project::{
        Chapter, Character, Foreshadow, ForeshadowStatus, NovelProject,
    };

    fn proj() -> NovelProject {
        NovelProject {
            title: "demo".into(),
            characters: vec![Character {
                id: "a".into(),
                name: "林晓".into(),
                forbidden: vec!["老林".into()],
                ..Default::default()
            }],
            style: crate::creative::project::StyleCard {
                banned_words: vec!["大概".into()],
                ..Default::default()
            },
            foreshadows: vec![Foreshadow {
                id: "f1".into(),
                planted_chapter: Some(1),
                paid_chapter: Some(3),
                status: ForeshadowStatus::Paid,
                payoff_keywords: vec!["钥匙".into()],
                ..Default::default()
            }],
            outline: vec!["第 1 章 启程".into(), "第 3 章 对决".into()],
            chapters: vec![
                Chapter {
                    index: 1,
                    title: "启程".into(),
                    timeline: "2024-07-15".into(),
                    content: "老林大概会带他去看看海".into(),
                    ..Default::default()
                },
                Chapter {
                    index: 2,
                    title: "迷路".into(),
                    timeline: "2024-07-10".into(), // 倒序
                    content: "阿明跑了出来".into(),
                    ..Default::default()
                },
                Chapter {
                    index: 3,
                    title: "对决".into(),
                    timeline: "2024-07-20".into(),
                    content: "决战到了".into(), // 无"钥匙"
                    ..Default::default()
                },
            ],
            ..Default::default()
        }
    }

    #[test]
    fn catches_every_rule() {
        let conflicts = audit(&proj());
        let kinds: Vec<_> = conflicts.iter().map(|c| c.kind).collect();
        assert!(kinds.contains(&ConflictKind::TimelineReversed));
        assert!(
            kinds.contains(&ConflictKind::ForbiddenWord),
            "expected {:?}",
            kinds
        );
        assert!(kinds.contains(&ConflictKind::ForeshadowUnpaid));
        assert!(kinds.contains(&ConflictKind::UntrackedChapter)); // 第 2 章
    }

    #[test]
    fn no_conflicts_on_clean_project() {
        let mut p = proj();
        p.foreshadows[0].payoff_keywords = vec!["钥匙".into()];
        p.chapters[2].content = "钥匙终于打开了门".into();
        p.chapters[1].timeline = "2024-07-18".into();
        p.chapters[0].content = "林晓带他去看海".into();
        p.outline.push("第 2 章 迷路".into());
        let conflicts = audit(&p);
        assert!(
            !conflicts
                .iter()
                .any(|c| c.kind == ConflictKind::TimelineReversed),
            "{:?}",
            conflicts
        );
        assert!(
            !conflicts
                .iter()
                .any(|c| c.kind == ConflictKind::ForeshadowUnpaid)
        );
    }
}
