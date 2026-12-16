//! Skills 单元测试：覆盖顺序、索引不含正文、内置可用、列表来源标注。
//! 拆出以守住单文件行数上限（≤400）。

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

/// W2.1:列表要能告诉用户「当前生效的是哪一层」，以及它覆盖了哪些同名来源。
#[test]
fn list_reports_source_and_shadowed_sources() {
    let root = temp();
    let global = root.join("global");
    let project = root.join("project");
    write(
        &global,
        "expression-polish",
        "---\nname: expression-polish\ndescription: 全局覆盖\n---\nGLOBAL",
    );
    write(
        &project.join(".myagent").join("skills"),
        "expression-polish",
        "---\nname: expression-polish\ndescription: 项目覆盖\n---\nPROJECT",
    );
    let items = list_from(Some(&project), &global);
    let item = items
        .iter()
        .find(|s| s.name == "expression-polish")
        .unwrap();
    assert_eq!(item.source, "project");
    assert_eq!(item.description, "项目覆盖");
    assert!(item.overrides.contains(&"global"));
    assert!(item.overrides.contains(&"builtin"));
    std::fs::remove_dir_all(root).ok();
}
