//! Skills 渐进披露：常驻索引，按需加载正文；项目级覆盖全局，全局覆盖内置。

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::provider::ChatMessage;

mod builtin;

const MAX_BYTES: usize = 32 * 1024;
const INDEX_MARKER: &str = "【Skills 能力索引】";

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub(crate) struct SkillIndex {
    pub name: String,
    pub description: String,
    pub triggers: Vec<String>,
    pub source: &'static str,
}

#[derive(Debug, Clone)]
struct SkillEntry {
    index: SkillIndex,
    /// 内置 Skill 没有磁盘路径，正文直接取自 `builtin` 注册表。
    path: Option<PathBuf>,
    body: String,
    truncated: bool,
}

pub(crate) fn inject(messages: &mut Vec<ChatMessage>, session_id: Option<&str>) -> usize {
    if messages
        .iter()
        .any(|m| m.role == "system" && m.content.contains(INDEX_MARKER))
    {
        return 0;
    }
    let root = crate::fs::paths::resolve_workspace_root(session_id).ok();
    let entries = discover(root.as_deref(), &crate::paths::data_dir().join("skills"));
    if entries.is_empty() {
        return 0;
    }
    let mut block = String::from(
        "【Skills 能力索引】以下仅列出能力索引，正文不常驻。任务匹配名称、描述或触发条件时，先调用 skill_load(name) 加载完整指令并遵循；项目级同名 Skill 优先于全局，全局优先于内置。会话系统提示与 AGENTS.md 的优先级高于 Skills。\n",
    );
    for entry in &entries {
        block.push_str(&format!(
            "- {}：{}",
            entry.index.name, entry.index.description
        ));
        if !entry.index.triggers.is_empty() {
            block.push_str(&format!("（触发：{}）", entry.index.triggers.join("、")));
        }
        block.push('\n');
    }
    match messages.iter_mut().find(|m| m.role == "system") {
        Some(sys) => {
            sys.content.push_str("\n\n");
            sys.content.push_str(&block);
        }
        None => messages.insert(
            0,
            ChatMessage {
                role: "system".into(),
                content: block,
                ..Default::default()
            },
        ),
    }
    entries.len()
}

pub(crate) fn exec_load(args: &serde_json::Value, session_id: Option<&str>) -> (String, bool) {
    let name = args
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim();
    if !valid_name(name) {
        return (
            "skill_load 需要合法的 name（字母、数字、点、下划线或连字符）。".into(),
            false,
        );
    }
    let root = crate::fs::paths::resolve_workspace_root(session_id).ok();
    let entries = discover(root.as_deref(), &crate::paths::data_dir().join("skills"));
    let Some(skill) = entries.into_iter().find(|s| s.index.name == name) else {
        return (
            format!("未找到 Skill `{name}`；请从系统提示的 Skills 索引中选择。"),
            false,
        );
    };
    let (body, truncated) = match skill.path.as_deref() {
        Some(path) => match std::fs::read_to_string(path) {
            Ok(content) => parse_document(&content, &skill.index.name, skill.index.source)
                .map(|(_, body, truncated)| (body, truncated))
                .unwrap_or((skill.body.clone(), skill.truncated)),
            Err(error) => return (format!("读取 Skill `{name}` 失败：{error}"), false),
        },
        None => (skill.body, skill.truncated),
    };
    serde_json::to_string(&serde_json::json!({
        "name": name,
        "description": skill.index.description,
        "source": skill.index.source,
        "content": body,
        "truncated": truncated,
        "usage": "以上为该 Skill 的完整按需指令；遵循它完成当前任务，不要重复加载同名 Skill。"
    }))
    .map(|text| (text, true))
    .unwrap_or_else(|error| (format!("Skill 序列化失败：{error}"), false))
}

fn discover(workspace: Option<&Path>, global: &Path) -> Vec<SkillEntry> {
    let mut by_name = BTreeMap::new();
    // 内置项先入表，后续全局与项目级同名项按顺序覆盖。
    for skill in builtin::SKILLS {
        by_name.insert(
            skill.name.to_string(),
            SkillEntry {
                index: SkillIndex {
                    name: skill.name.to_string(),
                    description: skill.description.to_string(),
                    triggers: skill.triggers.iter().map(|t| t.to_string()).collect(),
                    source: "builtin",
                },
                path: None,
                body: skill.body.trim().to_string(),
                truncated: false,
            },
        );
    }
    scan(global, "global", &mut by_name);
    if let Some(root) = workspace {
        scan(
            &root.join(".myagent").join("skills"),
            "project",
            &mut by_name,
        );
    }
    by_name.into_values().collect()
}

fn scan(root: &Path, source: &'static str, out: &mut BTreeMap<String, SkillEntry>) {
    let Ok(dirs) = std::fs::read_dir(root) else {
        return;
    };
    for dir in dirs.flatten() {
        let path = dir.path();
        if !path.is_dir() {
            continue;
        }
        let dir_name = dir.file_name().to_string_lossy().to_string();
        let file = path.join("SKILL.md");
        if !file.is_file() {
            continue;
        }
        let Ok(content) = std::fs::read_to_string(&file) else {
            continue;
        };
        if let Some((index, body, truncated)) = parse_document(&content, &dir_name, source) {
            out.insert(
                index.name.clone(),
                SkillEntry {
                    index,
                    path: Some(file),
                    body,
                    truncated,
                },
            );
        }
    }
}

fn parse_document(
    content: &str,
    dir_name: &str,
    source: &'static str,
) -> Option<(SkillIndex, String, bool)> {
    let truncated = content.len() > MAX_BYTES;
    let mut end = content.len().min(MAX_BYTES);
    while !content.is_char_boundary(end) {
        end -= 1;
    }
    let slice = &content[..end];
    let (meta, body) = split_frontmatter(slice);
    let yaml = meta.and_then(|text| serde_yaml::from_str::<serde_yaml::Value>(text).ok());
    let field = |key: &str| {
        yaml.as_ref()
            .and_then(|v| v.get(key))
            .and_then(serde_yaml::Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(one_line)
    };
    let name = field("name").unwrap_or_else(|| dir_name.to_string());
    if !valid_name(&name) {
        return None;
    }
    let description = field("description")
        .or_else(|| {
            body.lines()
                .map(str::trim)
                .find(|l| !l.is_empty() && !l.starts_with('#'))
                .map(one_line)
        })
        .unwrap_or_else(|| "未提供描述".into());
    let mut triggers = yaml
        .as_ref()
        .and_then(|v| v.get("triggers").or_else(|| v.get("trigger")))
        .map(|v| {
            if let Some(items) = v.as_sequence() {
                items
                    .iter()
                    .filter_map(serde_yaml::Value::as_str)
                    .map(one_line)
                    .collect()
            } else {
                v.as_str().map(|s| vec![one_line(s)]).unwrap_or_default()
            }
        })
        .unwrap_or_default();
    if let Some(when) = field("when") {
        triggers.push(when);
    }
    triggers.truncate(8);
    Some((
        SkillIndex {
            name,
            description: truncate(&description, 240),
            triggers: triggers.into_iter().map(|t| truncate(&t, 120)).collect(),
            source,
        },
        body.trim().to_string(),
        truncated,
    ))
}

fn split_frontmatter(content: &str) -> (Option<&str>, &str) {
    let Some(rest) = content
        .strip_prefix("---\n")
        .or_else(|| content.strip_prefix("---\r\n"))
    else {
        return (None, content);
    };
    let Some(end) = rest.find("\n---") else {
        return (None, content);
    };
    let meta = &rest[..end];
    let body = rest[end + 4..].trim_start_matches(['\r', '\n']);
    (Some(meta), body)
}

fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 80
        && name != "."
        && name != ".."
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

fn one_line(value: &str) -> String {
    value.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn truncate(value: &str, max: usize) -> String {
    let mut out: String = value.chars().take(max).collect();
    if value.chars().count() > max {
        out.push('…');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("maf-skills-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write(root: &Path, name: &str, text: &str) {
        let dir = root.join(name);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("SKILL.md"), text).unwrap();
    }

    #[test]
    fn project_overrides_global_and_index_never_contains_body() {
        let root = temp();
        let global = root.join("global");
        let project = root.join("project");
        let project_skills = project.join(".myagent").join("skills");
        write(
            &global,
            "review",
            "---\nname: review\ndescription: 全局审查\ntriggers: [代码, 审查]\n---\nGLOBAL-SECRET-BODY",
        );
        write(
            &project_skills,
            "review",
            "---\nname: review\ndescription: 项目审查\nwhen: 提交前\n---\nPROJECT-ONLY-BODY",
        );
        write(
            &project_skills,
            "slides",
            "---\nname: slides\ndescription: 演示文稿\n---\n制作幻灯片",
        );
        let found = discover(Some(&project), &global);
        let local: Vec<&SkillEntry> = found
            .iter()
            .filter(|s| s.index.source != "builtin")
            .collect();
        assert_eq!(local.len(), 2);
        let review = local.iter().find(|s| s.index.name == "review").unwrap();
        assert_eq!(review.index.source, "project");
        assert_eq!(review.index.description, "项目审查");
        assert_eq!(review.index.triggers, ["提交前"]);
        let mut messages = [ChatMessage {
            role: "system".into(),
            content: "base".into(),
            ..Default::default()
        }];
        let entries = discover(Some(&project), &global);
        let block = entries
            .iter()
            .map(|s| format!("{}:{}", s.index.name, s.index.description))
            .collect::<Vec<_>>()
            .join("\n");
        messages[0].content.push_str(&block);
        assert!(!messages[0].content.contains("GLOBAL-SECRET-BODY"));
        assert!(!messages[0].content.contains("PROJECT-ONLY-BODY"));
        assert_eq!(review.body, "PROJECT-ONLY-BODY");
        std::fs::remove_dir_all(root).ok();
    }

    #[test]
    fn names_reject_traversal_and_large_content_is_marked() {
        assert!(valid_name("code-review_2"));
        for name in ["", ".", "..", "../secret", "a/b", "a\\b", "中文"] {
            assert!(!valid_name(name), "{name}");
        }
        let huge = format!(
            "---\nname: huge\ndescription: test\n---\n{}",
            "x".repeat(MAX_BYTES + 1)
        );
        let (_, _, truncated) = parse_document(&huge, "huge", "project").unwrap();
        assert!(truncated);
    }

    /// S1-1/S2/S4:建模阶段、文学创作阶段与表达优化 Skill 默认可用,且全局同名可覆盖内置正文。
    #[test]
    fn builtin_skills_are_loadable() {
        let empty = temp();
        let found = discover(None, &empty);
        // 遍历内置注册表，确保每个内置 Skill 都可加载、无磁盘路径、正文非空；新增 Skill 自动覆盖。
        for skill in builtin::SKILLS {
            let name = skill.name;
            let entry = found
                .iter()
                .find(|s| s.index.name == name)
                .unwrap_or_else(|| panic!("缺少内置 Skill:{name}"));
            assert_eq!(entry.index.source, "builtin");
            assert!(entry.path.is_none(), "{name} 不应有磁盘路径");
            assert!(!entry.body.trim().is_empty(), "{name} 正文为空");
        }
        let (text, ok) = exec_load(&serde_json::json!({"name": "math-modeling-review"}), None);
        assert!(ok);
        assert!(text.contains("九步验收清单"));
        let (text, ok) = exec_load(&serde_json::json!({"name": "expression-polish"}), None);
        assert!(ok);
        assert!(text.contains("不改写事实"));
        let (text, ok) = exec_load(&serde_json::json!({"name": "literary-consistency"}), None);
        assert!(ok);
        assert!(text.contains("冲突表"));

        write(
            &empty,
            "math-modeling-start",
            "---\nname: math-modeling-start\ndescription: 覆盖版\n---\nOVERRIDE-BODY",
        );
        let overridden = discover(None, &empty);
        let entry = overridden
            .iter()
            .find(|s| s.index.name == "math-modeling-start")
            .unwrap();
        assert_eq!(entry.index.source, "global");
        assert_eq!(entry.body, "OVERRIDE-BODY");
        std::fs::remove_dir_all(empty).ok();
    }
}
