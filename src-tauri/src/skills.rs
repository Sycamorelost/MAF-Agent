//! Skills 渐进披露：常驻索引，按需加载正文；项目级覆盖全局，全局覆盖内置。

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use serde::Serialize;

use crate::provider::ChatMessage;

mod builtin;

const MAX_BYTES: usize = 32 * 1024;
const INDEX_MARKER: &str = "【Skills 能力索引】";

/// 多 workspace 缓存:按 workspace 路径分别缓存,60s TTL 过期。
/// 切换 workspace 时不会让另一 workspace 的缓存失效,也避免反复扫盘。
struct DiscoverCache {
    /// key = workspace 路径(None → 用空 PathBuf 占位);value = (缓存时刻, entries, parse_errors)
    entries: HashMap<PathBuf, (Instant, Vec<SkillEntry>, Vec<SkillParseError>)>,
}

const CACHE_TTL: Duration = Duration::from_secs(60);

static CACHE: LazyLock<Mutex<DiscoverCache>> = LazyLock::new(|| {
    Mutex::new(DiscoverCache {
        entries: HashMap::new(),
    })
});

fn workspace_key(workspace: Option<&Path>) -> PathBuf {
    workspace
        .map(|w| w.to_path_buf())
        .unwrap_or_else(|| PathBuf::new())
}

/// 取 workspace + global 目录的最近修改时间;任一目录读不到则返回 None(不缓存)。
/// 保留用于判断目录是否存在,不再做 mtime 精确比对(改用 TTL 过期)。
fn dir_exists(workspace: Option<&Path>, global: &Path) -> bool {
    let ws = workspace.map(|w| w.join(".myagent").join("skills"));
    let global_ok = std::fs::metadata(global).is_ok();
    let ws_ok = match &ws {
        Some(w) => std::fs::metadata(w).is_ok(),
        None => true,
    };
    global_ok || ws_ok
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub(crate) struct SkillIndex {
    pub name: String,
    pub description: String,
    pub triggers: Vec<String>,
    pub source: &'static str,
}

/// 设置页展示用：当前生效层 + 被它覆盖的同名来源。
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub(crate) struct SkillInfo {
    pub name: String,
    pub description: String,
    pub triggers: Vec<String>,
    pub source: &'static str,
    pub path: Option<String>,
    pub overrides: Vec<&'static str>,
}

/// M2:磁盘上存在但 frontmatter/合法 name 解析失败的 SKILL.md。
/// 设置页需要看到「哪些目录被静默跳过」,而不是无声丢失。
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub(crate) struct SkillParseError {
    /// 出错 SKILL.md 的绝对路径(用于用户定位修复)
    pub path: String,
    /// 来源层(global / project / builtin)
    pub source: &'static str,
    /// 失败原因(无 frontmatter / name 非法 / YAML 解析失败等)
    pub reason: String,
}

/// M5:agent↔skill 同 id 冲突结果:同名 id 会被静默覆盖,前端需要警告徽章。
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub(crate) struct SkillConflict {
    /// 冲突的 id(同时出现在 agent_id 与 skill name 中)
    pub id: String,
    /// 来源:agent 侧与 skill 侧
    pub skill_source: &'static str,
}

#[derive(Debug, Clone)]
struct SkillEntry {
    index: SkillIndex,
    /// 内置 Skill 没有磁盘路径，正文直接取自 `builtin` 注册表。
    path: Option<PathBuf>,
    body: String,
    truncated: bool,
    /// 被当前条目覆盖的同名来源（builtin / global / project）。
    overrides: Vec<&'static str>,
}

pub(crate) fn inject(messages: &mut Vec<ChatMessage>, session_id: Option<&str>) -> usize {
    if messages
        .iter()
        .any(|m| m.role == "system" && m.content.contains(INDEX_MARKER))
    {
        return 0;
    }
    let root = crate::fs::paths::resolve_workspace_root(session_id).ok();
    let (entries, _errors) = discover(root.as_deref(), &crate::paths::data_dir().join("skills"));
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
    let (entries, _errors) = discover(root.as_deref(), &crate::paths::data_dir().join("skills"));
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

/// 设置页聚合返回:列表 + 解析失败 + 与 agent 的 id 冲突。
#[derive(Debug, Clone, Default, Serialize)]
pub(crate) struct SkillListResult {
    pub skills: Vec<SkillInfo>,
    pub parse_errors: Vec<SkillParseError>,
    /// M5:与当前 agents.json 里同名 agent_id 冲突的 skill id
    pub conflicts: Vec<SkillConflict>,
}

pub(crate) fn list(session_id: Option<&str>) -> SkillListResult {
    let root = crate::fs::paths::resolve_workspace_root(session_id).ok();
    list_from(root.as_deref(), &crate::paths::data_dir().join("skills"))
}

fn list_from(workspace: Option<&Path>, global: &Path) -> SkillListResult {
    let (entries, errors) = discover(workspace, global);
    let skills = entries
        .iter()
        .map(|entry| SkillInfo {
            name: entry.index.name.clone(),
            description: entry.index.description.clone(),
            triggers: entry.index.triggers.clone(),
            source: entry.index.source,
            path: entry.path.as_ref().map(|p| p.display().to_string()),
            overrides: entry.overrides.clone(),
        })
        .collect();
    let conflicts = detect_conflicts(&entries);
    SkillListResult {
        skills,
        parse_errors: errors,
        conflicts,
    }
}

/// M5:扫描 agent 自定义模板的 id,与 skill name 求交集。
/// 同一 id 同时出现在 agent 和 skill 中时,实际只会被后加载者使用,前端需警告用户。
fn detect_conflicts(entries: &[SkillEntry]) -> Vec<SkillConflict> {
    let agent_ids: std::collections::HashSet<String> = crate::agents::list_all()
        .into_iter()
        .map(|t| t.agent_id)
        .collect();
    entries
        .iter()
        .filter(|e| agent_ids.contains(&e.index.name))
        .map(|e| SkillConflict {
            id: e.index.name.clone(),
            skill_source: e.index.source,
        })
        .collect()
}

fn discover(workspace: Option<&Path>, global: &Path) -> (Vec<SkillEntry>, Vec<SkillParseError>) {
    let ws_key = workspace_key(workspace);

    // 缓存命中:同 workspace 且 60s 内 → 直接复用(不校验 mtime,TTL 过期后重扫)
    {
        let cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((instant, entries, errors)) = cache.entries.get(&ws_key) {
            if instant.elapsed() < CACHE_TTL {
                return (entries.clone(), errors.clone());
            }
        }
    }

    let (entries, errors) = scan_disk(workspace, global);

    // 写回缓存(若目录都不存在则不缓存,避免空结果常驻)
    if dir_exists(workspace, global) {
        if let Ok(mut cache) = CACHE.lock() {
            cache.entries.insert(ws_key, (Instant::now(), entries.clone(), errors.clone()));
        }
    }
    (entries, errors)
}

/// 实际扫盘实现(与旧 discover 行为一致,仅拆分出以便加缓存)。
/// 返回 (合法条目, 解析失败清单)。
fn scan_disk(workspace: Option<&Path>, global: &Path) -> (Vec<SkillEntry>, Vec<SkillParseError>) {
    let mut by_name = BTreeMap::new();
    let mut errors = Vec::new();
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
                overrides: Vec::new(),
            },
        );
    }
    scan(global, "global", &mut by_name, &mut errors);
    if let Some(root) = workspace {
        scan(
            &root.join(".myagent").join("skills"),
            "project",
            &mut by_name,
            &mut errors,
        );
    }
    (by_name.into_values().collect(), errors)
}

fn scan(
    root: &Path,
    source: &'static str,
    out: &mut BTreeMap<String, SkillEntry>,
    errors: &mut Vec<SkillParseError>,
) {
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
        let content = match std::fs::read_to_string(&file) {
            Ok(c) => c,
            Err(error) => {
                // M2:原来此处静默 continue;设置页看不到文件存在但读不出。
                log::warn!("[skills] 读取 SKILL.md 失败:{} ({error})", file.display());
                errors.push(SkillParseError {
                    path: file.display().to_string(),
                    source,
                    reason: format!("读取文件失败:{error}"),
                });
                continue;
            }
        };
        match parse_document(&content, &dir_name, source) {
            Some((index, body, truncated)) => {
                let name = index.name.clone();
                let mut overrides = Vec::new();
                if let Some(old) = out.get(&name) {
                    if !overrides.contains(&old.index.source) {
                        overrides.push(old.index.source);
                    }
                    for shadowed in &old.overrides {
                        if !overrides.contains(shadowed) {
                            overrides.push(shadowed);
                        }
                    }
                }
                out.insert(
                    name,
                    SkillEntry {
                        index,
                        path: Some(file),
                        body,
                        truncated,
                        overrides,
                    },
                );
            }
            // M2:原 parse_document 返回 None 时静默跳过(第 267-269 / 319-321 行),
            // 现在把原因记录下来,设置页可看到「哪些目录被跳过」并引导用户修复。
            None => {
                let reason = diagnose_parse_failure(&content, &dir_name);
                log::warn!("[skills] SKILL.md 解析失败:{} ({reason})", file.display());
                errors.push(SkillParseError {
                    path: file.display().to_string(),
                    source,
                    reason,
                });
            }
        }
    }
}

/// M2:给出 parse_document 返回 None 的具体原因(frontmatter 缺失 / name 非法 / YAML 错)。
fn diagnose_parse_failure(content: &str, dir_name: &str) -> String {
    let (meta, _) = split_frontmatter(content);
    if meta.is_none() {
        return "缺少 YAML frontmatter(需以 --- 包裹的 name/description 段开头)".into();
    }
    let yaml_ok = serde_yaml::from_str::<serde_yaml::Value>(meta.unwrap()).is_ok();
    if !yaml_ok {
        return "frontmatter YAML 解析失败(语法错误)".into();
    }
    let yaml = serde_yaml::from_str::<serde_yaml::Value>(meta.unwrap()).unwrap();
    let name = yaml
        .get("name")
        .and_then(serde_yaml::Value::as_str)
        .map(str::trim)
        .unwrap_or(dir_name);
    if !valid_name(name) {
        return format!(
            "name `{name}` 非法:仅允许字母/数字/点/下划线/连字符,且长度 ≤80"
        );
    }
    "未知解析失败".into()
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

/// M2:在全局 skills 目录下创建新的 SKILL.md 骨架。
/// 选择 global 层(对所有项目生效),避免与当前 workspace 耦合。
/// 校验:name 合法;目录已存在则拒绝(防止覆盖已有 skill)。
pub(crate) fn create_skill(name: &str, description: &str, triggers: &[&str]) -> Result<String, String> {
    if !valid_name(name) {
        return Err(
            "name 非法:仅允许字母/数字/点/下划线/连字符,且长度 ≤80".into()
        );
    }
    let global_dir = crate::paths::data_dir().join("skills");
    let skill_dir = global_dir.join(name);
    let file = skill_dir.join("SKILL.md");
    if file.exists() {
        return Err(format!("Skill `{name}` 已存在(路径 {})", file.display()));
    }
    std::fs::create_dir_all(&skill_dir).map_err(|e| format!("创建目录失败:{e}"))?;
    let trigger_block = if triggers.is_empty() {
        String::new()
    } else {
        let items = triggers
            .iter()
            .map(|t| format!("  - {}", t.trim()))
            .collect::<Vec<_>>()
            .join("\n");
        format!("triggers:\n{items}\n")
    };
    let desc = if description.trim().is_empty() {
        "新建 Skill(请补充描述)".to_string()
    } else {
        description.trim().to_string()
    };
    let content = format!(
        "---\nname: {name}\ndescription: {desc}\n{trigger_block}---\n\n## 使用场景\n\n(在此描述该 Skill 何时被触发、应遵循什么指令)\n\n## 指令\n\n(在此写下模型加载后应执行的完整步骤)\n"
    );
    std::fs::write(&file, content).map_err(|e| format!("写入 SKILL.md 失败:{e}"))?;
    // M2:新建后立即失效缓存,下次列表/加载会扫盘重扫(否则 60s TTL 内看不到新 skill)
    if let Ok(mut cache) = CACHE.lock() {
        cache.entries.clear();
    }
    Ok(file.display().to_string())
}

#[cfg(test)]
#[path = "skills/tests.rs"]
mod tests;
