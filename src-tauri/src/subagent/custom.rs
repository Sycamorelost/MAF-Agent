//! 工作区 `.myagent/agents/*.md` 自定义子代理定义与安全解析。

use std::path::Path;

use serde::{Deserialize, Serialize};

use super::{AgentSpawn, Isolation, Role, SubagentContext};

#[derive(Debug, Clone, Serialize)]
pub(crate) struct AgentDefinition {
    pub name: String,
    pub description: String,
    /// None 表示沿用角色的全部内置白名单；Some 时还要与角色权限取交集。
    pub tools: Option<Vec<String>>,
    pub model: Option<String>,
    pub isolation: Option<Isolation>,
    pub prompt: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Frontmatter {
    name: String,
    description: String,
    #[serde(default, deserialize_with = "deserialize_tools")]
    tools: Option<Vec<String>>,
    model: Option<String>,
    isolation: Option<Isolation>,
}

pub(crate) fn find_in(root: &Path, name: &str) -> Result<Option<AgentDefinition>, String> {
    let dir = root.join(".myagent").join("agents");
    if !dir.is_dir() {
        return Ok(None);
    }
    let mut found = None;
    let entries = std::fs::read_dir(&dir).map_err(|e| format!("读取自定义子代理目录失败:{e}"))?;
    for entry in entries {
        let entry = entry.map_err(|e| format!("读取自定义子代理条目失败:{e}"))?;
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("md") {
            continue;
        }
        let definition = parse_file(&path)?;
        if definition.name == name {
            if found.is_some() {
                return Err(format!("自定义子代理 `{name}` 存在重复定义。"));
            }
            found = Some(definition);
        }
    }
    Ok(found)
}

pub(crate) fn find(ctx: &SubagentContext, name: &str) -> Result<Option<AgentDefinition>, String> {
    let root = crate::fs::paths::resolve_workspace_root(ctx.session_id.as_deref())?;
    find_in(&root, name)
}

pub(crate) fn resolve(
    ctx: &SubagentContext,
    specs: Vec<AgentSpawn>,
) -> Result<Vec<AgentSpawn>, String> {
    if specs.iter().all(|spec| spec.agent.is_none()) {
        return Ok(specs);
    }
    let root = crate::fs::paths::resolve_workspace_root(ctx.session_id.as_deref())?;
    specs
        .into_iter()
        .map(|spec| resolve_in(&root, spec))
        .collect()
}

pub(crate) fn resolve_in(root: &Path, mut spec: AgentSpawn) -> Result<AgentSpawn, String> {
    let Some(name) = spec
        .agent
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    else {
        return Ok(spec);
    };
    let definition = find_in(root, name)?.ok_or_else(|| {
        format!("未找到工作区自定义子代理 `{name}`（.myagent/agents/{name}.md）。")
    })?;
    if spec.title.trim().is_empty() {
        spec.title = definition.name.clone();
    }
    spec.role = definition.role();
    spec.isolation = definition.isolation.or(spec.isolation);
    spec.definition = Some(definition);
    Ok(spec)
}

impl AgentDefinition {
    pub fn role(&self) -> Role {
        let tools = self.tools.as_deref().unwrap_or_default();
        if self.isolation == Some(Isolation::Worktree)
            || tools.iter().any(|name| {
                matches!(
                    name.as_str(),
                    "fs_write"
                        | "fs_edit"
                        | "fs_edit_many"
                        | "fs_write_begin"
                        | "fs_write_chunk"
                        | "fs_write_finish"
                        | "fs_delete"
                        | "shell_exec"
                )
            })
        {
            Role::Worker
        } else if tools.iter().any(|name| name == "test_run") {
            Role::Reviewer
        } else {
            Role::Explorer
        }
    }

    pub fn prompt(&self) -> String {
        format!("{}\n\n{}", self.description.trim(), self.prompt.trim())
    }
}

fn parse_file(path: &Path) -> Result<AgentDefinition, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("读取自定义子代理 `{}` 失败:{e}", path.display()))?;
    parse(&text).map_err(|e| format!("自定义子代理 `{}` 无效:{e}", path.display()))
}

fn parse(text: &str) -> Result<AgentDefinition, String> {
    let normalized = text.replace("\r\n", "\n");
    let rest = normalized
        .strip_prefix("---\n")
        .ok_or("文件必须以 YAML frontmatter `---` 开头")?;
    let end = rest.find("\n---").ok_or("frontmatter 缺少结束 `---`")?;
    let after = &rest[end + 4..];
    if !after.is_empty() && !after.starts_with('\n') {
        return Err("frontmatter 结束标记必须独占一行".into());
    }
    let front: Frontmatter =
        serde_yaml::from_str(&rest[..end]).map_err(|e| format!("YAML 解析失败:{e}"))?;
    let name = front.name.trim();
    if name.is_empty()
        || !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    {
        return Err("name 只能包含 ASCII 字母、数字、点、下划线与连字符".into());
    }
    if front.description.trim().is_empty() {
        return Err("description 不能为空".into());
    }
    if let Some(tools) = &front.tools {
        for tool in tools {
            if matches!(
                tool.as_str(),
                "delegate" | "spawn_agents" | "agent_status" | "agent_worktree"
            ) {
                return Err(format!("工具 `{tool}` 会造成递归或越权委派，禁止使用"));
            }
            if !crate::mcp::tool_spec::ALL_BUILTIN_TOOL_NAMES.contains(tool) {
                return Err(format!("未知内置工具 `{tool}`"));
            }
        }
    }
    let model = front.model.map(|m| m.trim().to_owned());
    if model.as_deref() == Some("") {
        return Err("model 不能为空；省略该字段才沿用当前 SubLlm 模型".into());
    }
    if model.as_deref().is_some_and(|m| m.contains("::")) {
        return Err(
            "model 仅支持当前 SubLlm provider 下的模型名，不支持 provider::model 跨通道覆盖".into(),
        );
    }
    let prompt = after.trim_start_matches('\n').trim().to_owned();
    if prompt.is_empty() {
        return Err("frontmatter 后的子代理 prompt 正文不能为空".into());
    }
    Ok(AgentDefinition {
        name: name.into(),
        description: front.description.trim().into(),
        tools: front.tools,
        model,
        isolation: front.isolation,
        prompt,
    })
}

fn deserialize_tools<'de, D>(deserializer: D) -> Result<Option<Vec<String>>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = Option::<serde_yaml::Value>::deserialize(deserializer)?;
    match value {
        None | Some(serde_yaml::Value::Null) => Ok(None),
        Some(serde_yaml::Value::String(list)) => Ok(Some(
            list.split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .collect(),
        )),
        Some(serde_yaml::Value::Sequence(items)) => items
            .into_iter()
            .map(|v| {
                v.as_str()
                    .map(|s| s.trim().to_owned())
                    .filter(|s| !s.is_empty())
                    .ok_or_else(|| serde::de::Error::custom("tools 数组项必须是非空字符串"))
            })
            .collect::<Result<Vec<_>, _>>()
            .map(Some),
        _ => Err(serde::de::Error::custom("tools 必须是数组或逗号分隔字符串")),
    }
}

#[cfg(test)]
pub(crate) fn parse_for_test(text: &str) -> Result<AgentDefinition, String> {
    parse(text)
}

#[cfg(test)]
pub(crate) fn test_path(root: &Path, name: &str) -> std::path::PathBuf {
    root.join(".myagent")
        .join("agents")
        .join(format!("{name}.md"))
}
