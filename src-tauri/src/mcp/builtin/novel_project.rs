//! `novel_project` 工具实现（S2-1 / S2-3 / S2-5）。
//!
//! 所有文件操作都以会话绑定的工作区为根；audit / ngram 为纯计算，不触碰文件系统。

use serde_json::Value;

use crate::creative::{consistency, declaration, ngram, project::NovelProject};

#[cfg(test)]
use serde_json::json;

/// `novel_project` 内置工具入口。
pub(crate) fn exec(args: &Value, session_id: Option<&str>) -> (String, bool) {
    let action = args
        .get("action")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    if action.is_empty() {
        return (
            "[novel_project] 缺少 action；可选：init / load / save / list / export / import / audit / ngram"
                .into(),
            false,
        );
    }
    let root = match crate::fs::paths::resolve_workspace_root(session_id) {
        Ok(v) => v,
        Err(e) => {
            return (
                format!("[novel_project] status=rejected\n[error] {e}"),
                false,
            );
        }
    };
    match action.as_str() {
        "init" => {
            let title = args
                .get("title")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .unwrap_or_else(|| "未命名".into());
            let proj = NovelProject::empty(title);
            match proj.save(&root) {
                Ok(p) => (
                    format!(
                        "[novel_project] action=init status=ok\n[path] {}\nfile={}",
                        p.display(),
                        NovelProject::path(&root).display()
                    ),
                    true,
                ),
                Err(e) => (
                    format!("[novel_project] action=init status=failed\n[error] {e}"),
                    false,
                ),
            }
        }
        "load" => match NovelProject::load(&root) {
            Ok(Some(proj)) => (
                format!(
                    "[novel_project] action=load status=ok\ntitle={} genre={} chapters={} words={} chars={} foreshadows={}",
                    proj.title,
                    proj.genre,
                    proj.chapters.len(),
                    proj.total_words(),
                    proj.characters.len(),
                    proj.foreshadows.len()
                ),
                true,
            ),
            Ok(None) => (
                format!(
                    "[novel_project] action=load status=rejected\n[error] 项目不存在，请先 init\npath={}",
                    NovelProject::path(&root).display()
                ),
                false,
            ),
            Err(e) => (
                format!("[novel_project] action=load status=failed\n[error] {e}"),
                false,
            ),
        },
        "save" => {
            let Some(payload) = args.get("payload").filter(|v| !v.is_null()) else {
                return (
                    "[novel_project] action=save status=failed\n[error] 需要 payload（NovelProject JSON）"
                        .into(),
                    false,
                );
            };
            let text = serde_json::to_string_pretty(payload)
                .map_err(|e| format!("payload 序列化失败: {e}"));
            let proj = text.and_then(|t| NovelProject::from_json(&t));
            match proj {
                Ok(p) => match p.save(&root) {
                    Ok(path) => (
                        format!(
                            "[novel_project] action=save status=ok\n[path] {}\ntitle={} chapters={} words={}",
                            path.display(),
                            p.title,
                            p.chapters.len(),
                            p.total_words()
                        ),
                        true,
                    ),
                    Err(e) => (
                        format!("[novel_project] action=save status=failed\n[error] {e}"),
                        false,
                    ),
                },
                Err(e) => (
                    format!("[novel_project] action=save status=failed\n[error] {e}"),
                    false,
                ),
            }
        }
        "list" => {
            let mut out = Vec::new();
            out.push(format!(
                "[novel_project] action=list\nproject_file={}",
                NovelProject::path(&root).display()
            ));
            match NovelProject::load(&root) {
                Ok(Some(proj)) => {
                    out.push(format!(
                        "title={} genre={} logline_len={} chars={} relationships={} world={} outline={} chapters={} foreshadows={}",
                        proj.title,
                        proj.genre,
                        proj.logline.chars().count(),
                        proj.characters.len(),
                        proj.relationships.len(),
                        proj.world.len(),
                        proj.outline.len(),
                        proj.chapters.len(),
                        proj.foreshadows.len()
                    ));
                    out.push(format!(
                        "banned_style_words={} total_words={}",
                        proj.style.banned_words.len(),
                        proj.total_words()
                    ));
                }
                Ok(None) => out.push("状态：未创建（可调用 init）".into()),
                Err(e) => out.push(format!("加载失败：{e}")),
            }
            (out.join("\n"), true)
        }
        "export" => match NovelProject::load(&root) {
            Ok(Some(proj)) => match proj.to_json() {
                Ok(text) => (
                    format!(
                        "[novel_project] action=export status=ok\n[path] {}\n{text}",
                        NovelProject::path(&root).display()
                    ),
                    true,
                ),
                Err(e) => (
                    format!("[novel_project] action=export status=failed\n[error] {e}"),
                    false,
                ),
            },
            Ok(None) => (
                "[novel_project] action=export status=rejected\n[error] 项目不存在".into(),
                false,
            ),
            Err(e) => (
                format!("[novel_project] action=export status=failed\n[error] {e}"),
                false,
            ),
        },
        "import" => {
            let Some(text) = args.get("json").and_then(Value::as_str) else {
                return (
                    "[novel_project] action=import status=failed\n[error] 需要 json 字符串".into(),
                    false,
                );
            };
            match NovelProject::from_json(text) {
                Ok(p) => match p.save(&root) {
                    Ok(path) => (
                        format!(
                            "[novel_project] action=import status=ok\n[path] {}\ntitle={}",
                            path.display(),
                            p.title
                        ),
                        true,
                    ),
                    Err(e) => (
                        format!("[novel_project] action=import status=failed\n[error] {e}"),
                        false,
                    ),
                },
                Err(e) => (
                    format!("[novel_project] action=import status=failed\n[error] {e}"),
                    false,
                ),
            }
        }
        "audit" => match NovelProject::load(&root) {
            Ok(Some(proj)) => {
                let issues = consistency::audit(&proj);
                let by_kind = issues.iter().map(|c| c.kind).collect::<Vec<_>>();
                let errors = issues
                    .iter()
                    .filter(|c| {
                        matches!(
                            c.kind,
                            consistency::ConflictKind::UnregisteredCharacter
                                | consistency::ConflictKind::ForeshadowUnpaid
                                | consistency::ConflictKind::TimelineReversed
                        )
                    })
                    .count();
                let mut out = format!(
                    "[novel_project] action=audit status={}\nconflicts={} blocking={} kinds={:?}\n",
                    if errors == 0 { "ok" } else { "failed" },
                    issues.len(),
                    errors,
                    by_kind
                );
                if issues.is_empty() {
                    out.push_str("全部规则层检查通过。\n");
                } else {
                    out.push_str("[conflicts]\n");
                    for (i, c) in issues.iter().enumerate() {
                        out.push_str(&format!(
                            "{}. 第 {} 章 [{}] {}\n   evidence: {}\n   suggestion: {}\n",
                            i + 1,
                            c.chapter,
                            c.kind.as_str(),
                            if c.location.is_empty() {
                                "-".into()
                            } else {
                                c.location.clone()
                            },
                            c.evidence,
                            c.suggestion
                        ));
                    }
                }
                (out, errors == 0)
            }
            Ok(None) => (
                "[novel_project] action=audit status=rejected\n[error] 项目不存在".into(),
                false,
            ),
            Err(e) => (
                format!("[novel_project] action=audit status=failed\n[error] {e}"),
                false,
            ),
        },
        "ngram" => {
            let Some(text) = args.get("text").and_then(Value::as_str) else {
                return (
                    "[novel_project] action=ngram status=failed\n[error] 需要 text 正文".into(),
                    false,
                );
            };
            let report = ngram::scan(text);
            let bigram = (report.bigram_dice * 100.0).round();
            let trigram = (report.trigram_dice * 100.0).round();
            let mut out = format!(
                "[novel_project] action=ngram status=ok\nbigram_dice={bigram:.0}% trigram_dice={trigram:.0}% matches={}\n",
                report.matches.len()
            );
            if !report.matches.is_empty() {
                out.push_str("[matches]\n");
                for m in &report.matches {
                    out.push_str(&format!("- `{}` ×{}\n", m.phrase, m.occurrences));
                }
            }
            let author = args
                .get("author")
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .unwrap_or_else(|| "作者".into());
            out.push_str(&format!(
                "\n[declaration_template]\n{}",
                declaration::template(&author)
            ));
            (out, true)
        }
        other => (
            format!("[novel_project] status=rejected\n[error] 不支持的 action `{other}`"),
            false,
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn with_proj<F: FnOnce(std::path::PathBuf)>(f: F) {
        let root = std::env::temp_dir().join(format!("maf-novel-{}", uuid::Uuid::new_v4()));
        f(root.clone());
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn init_then_load_roundtrip() {
        with_proj(|root| {
            let (out, ok) = exec(
                &json!({"action": "init", "title": "沙海回声"}),
                session(&root),
            );
            assert!(ok, "{out}");
            assert!(out.contains("action=init status=ok"));

            let (out2, ok2) = exec(&json!({"action": "load"}), session(&root));
            assert!(ok2, "{out2}");
            assert!(out2.contains("沙海回声"));

            let (out3, ok3) = exec(&json!({"action": "list"}), session(&root));
            assert!(ok3, "{out3}");
            assert!(out3.contains("chapters=0"));
        });
    }

    #[test]
    fn ngram_returns_report_with_declaration() {
        let text = "总的来说，由此可见，命运的齿轮开始转动。他微微一笑，点了点头。";
        let (out, ok) = exec(
            &json!({"action": "ngram", "text": text, "author": "张三"}),
            None,
        );
        assert!(ok);
        assert!(out.contains("总的来说"));
        assert!(out.contains("张三"));
        assert!(out.contains("AI 辅助工具"));
    }

    fn session(root: &std::path::PathBuf) -> Option<&'static str> {
        // 直接走 resolve_workspace_root 需要会话存在；为了测试走默认根
        unsafe {
            std::env::set_var("MYAGENT_WORKSPACE", root.to_string_lossy().as_ref());
        }
        None
    }
}
