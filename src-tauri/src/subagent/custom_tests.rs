use serde_json::json;

use super::custom::{parse_for_test, resolve_in, test_path};
use super::{AgentSpawn, Isolation, Role};

fn workspace_with(name: &str, body: &str) -> std::path::PathBuf {
    let root = std::env::temp_dir().join(format!("maf-custom-{}", uuid::Uuid::new_v4()));
    let path = test_path(&root, name);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, body).unwrap();
    root
}

#[test]
fn parses_frontmatter_prompt_and_all_supported_fields() {
    let definition = parse_for_test(
        "---\nname: isolated-writer\ndescription: 写入隔离区\ntools: fs_read, fs_write, shell_exec\nmodel: safe-model\nisolation: worktree\n---\n\n先读取，再修改。\n",
    )
    .unwrap();
    assert_eq!(definition.name, "isolated-writer");
    assert_eq!(definition.model.as_deref(), Some("safe-model"));
    assert_eq!(definition.isolation, Some(Isolation::Worktree));
    assert_eq!(definition.role(), Role::Worker);
    assert_eq!(definition.prompt, "先读取，再修改。");
    assert_eq!(
        definition.tools.as_deref(),
        Some(&["fs_read".into(), "fs_write".into(), "shell_exec".into()][..])
    );
}

#[test]
fn project_definition_overrides_builtin_name_and_fills_spawn_defaults() {
    let root = workspace_with(
        "coder",
        "---\nname: coder\ndescription: 项目专用编码器\ntools: [fs_read, fs_write]\n---\n项目规则正文",
    );
    let mut spawn: AgentSpawn = serde_json::from_value(json!({
        "agent": "coder",
        "task": "实现项目任务"
    }))
    .unwrap();
    assert_eq!(spawn.role, Role::Explorer, "旧 role 默认仅用于反序列化");
    assert!(spawn.title.is_empty() && !spawn.background && spawn.isolation.is_none());
    spawn = resolve_in(&root, spawn).unwrap();
    assert_eq!(spawn.title, "coder");
    assert_eq!(spawn.role, Role::Worker, "同名内置 coder 被项目定义覆盖");
    assert_eq!(
        spawn.definition.as_ref().map(|d| d.prompt.as_str()),
        Some("项目规则正文")
    );
    std::fs::remove_dir_all(root).ok();
}

#[test]
fn rejects_unknown_recursive_and_unsupported_model_overrides() {
    for (tools, expected) in [
        ("[definitely_missing]", "未知内置工具"),
        ("[delegate]", "递归"),
        ("[agent_worktree]", "越权"),
    ] {
        let text = format!("---\nname: bad\ndescription: bad\ntools: {tools}\n---\n正文");
        let error = parse_for_test(&text).unwrap_err();
        assert!(error.contains(expected), "实际错误:{error}");
    }
    let error = parse_for_test("---\nname: bad\ndescription: bad\nmodel: other::model\n---\n正文")
        .unwrap_err();
    assert!(error.contains("不支持 provider::model"));
}

#[test]
fn custom_tool_list_is_intersected_with_role_and_never_adds_delegation() {
    let definition = parse_for_test(
        "---\nname: reader\ndescription: reader\ntools: [fs_read, fs_grep]\n---\n正文",
    )
    .unwrap();
    let mut spawn: AgentSpawn = serde_json::from_value(json!({"task":"读取"})).unwrap();
    spawn.definition = Some(definition);
    let names: Vec<_> = super::registry::tools_for_spawn(&spawn)
        .into_iter()
        .map(|tool| tool.function.name)
        .collect();
    assert_eq!(names, ["fs_read", "fs_grep"]);
    assert!(!super::registry::spawn_tool_allowed(&spawn, "fs_write"));
    assert!(!super::registry::spawn_tool_allowed(&spawn, "spawn_agents"));
}
