//! D-02 模板存储(JSON 原子写)与内置模板种子。

use std::fs;
use std::path::Path;

use chrono::{DateTime, Local};
use serde::Serialize;

use super::settings::{DEFAULT_DAILY_TEMPLATE, DEFAULT_WEEKLY_TEMPLATE};
use super::{default_kind, NoteTemplate, TemplateInput};

/// 模板文件名。
pub const TEMPLATES_FILE: &str = "note-templates.json";

pub(crate) fn builtin_templates(now: DateTime<Local>) -> Vec<NoteTemplate> {
    let ts = now.to_rfc3339();
    let make = |id: &str, name: &str, description: &str, tags: &[&str], body: &str| NoteTemplate {
        id: id.into(),
        name: name.into(),
        description: description.into(),
        tags: tags.iter().map(|s| s.to_string()).collect(),
        body: body.into(),
        builtin: true,
        kind: "note".into(),
        created: ts.clone(),
        updated: ts.clone(),
    };
    vec![
        make(
            DEFAULT_DAILY_TEMPLATE,
            "每日日记",
            "每日记录:重点、进展、待办",
            &["日记", "每日"],
            include_str!("builtin/daily.md"),
        ),
        make(
            DEFAULT_WEEKLY_TEMPLATE,
            "每周回顾",
            "每周回顾:完成、问题、下周计划",
            &["周记", "每周"],
            include_str!("builtin/weekly.md"),
        ),
        make(
            "tpl-meeting",
            "会议记录",
            "议题、结论、行动项",
            &["会议"],
            include_str!("builtin/meeting.md"),
        ),
        // P1-2 / B11:内置任务模板。body 按行解析为 todo 条目。
        NoteTemplate {
            id: "tpl-task-daily".into(),
            name: "每日任务清单".into(),
            description: "适用于每天开工:规划、执行、复盘".into(),
            tags: vec!["任务".into()],
            body: "- [ ] 规划今日重点({{date:MM-DD}})
- [ ] 推进核心交付
- [ ] 收尾并记一条进展到日记".into(),
            builtin: true,
            kind: "task".into(),
            created: ts.clone(),
            updated: ts.clone(),
        },
        NoteTemplate {
            id: "tpl-task-meeting".into(),
            name: "会议行动项".into(),
            description: "会后拆解:结论与行动条目".into(),
            tags: vec!["任务".into(), "会议".into()],
            body: "- [ ] 跟进决议 1
- [ ] 跟进决议 2
- [ ] 同步给相关人".into(),
            builtin: true,
            kind: "task".into(),
            created: ts.clone(),
            updated: ts,
        },
    ]
}

/// 原子写 JSON:先写临时文件再改名,失败不破坏原文件。
pub(crate) fn write_json<T: Serialize>(path: &Path, value: &T) -> Result<(), String> {
    let text = serde_json::to_string_pretty(value).map_err(|e| format!("序列化失败: {e}"))?;
    let parent = path
        .parent()
        .ok_or_else(|| "模板文件无父目录".to_string())?;
    fs::create_dir_all(parent).map_err(|e| format!("创建目录失败: {e}"))?;
    let tmp = parent.join(format!(".tpl-{}.tmp", uuid::Uuid::new_v4().simple()));
    fs::write(&tmp, text).map_err(|e| format!("写入临时文件失败: {e}"))?;
    if let Err(e) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(format!("写入模板文件失败: {e}"));
    }
    Ok(())
}

/// 读取模板列表;文件缺失时种入内置模板,文件损坏时报错(不静默重置用户数据)。
pub(crate) fn load_templates(dir: &Path) -> Result<Vec<NoteTemplate>, String> {
    let path = dir.join(TEMPLATES_FILE);
    if !path.exists() {
        let list = builtin_templates(Local::now());
        write_json(&path, &list)?;
        return Ok(list);
    }
    let text = fs::read_to_string(&path).map_err(|e| format!("读取模板文件失败: {e}"))?;
    serde_json::from_str(&text).map_err(|e| format!("模板文件格式错误: {e}"))
}

fn clean_tags(tags: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for tag in tags {
        let tag = tag.trim().to_string();
        if !tag.is_empty() && !out.contains(&tag) {
            out.push(tag);
        }
    }
    out
}

/// 新建或编辑模板;编辑内置模板时保留 `builtin` 标记与创建时间。
pub(crate) fn save_template_at(
    dir: &Path,
    input: TemplateInput,
    now: DateTime<Local>,
) -> Result<NoteTemplate, String> {
    let name = input.name.trim();
    if name.is_empty() {
        return Err("模板名称不能为空".into());
    }
    let mut list = load_templates(dir)?;
    let ts = now.to_rfc3339();
    let id = input.id.trim().to_string();
    let template = if id.is_empty() {
        let id = format!("tpl-{}", &uuid::Uuid::new_v4().simple().to_string()[..8]);
        NoteTemplate {
            id,
            name: name.into(),
            description: input.description.trim().into(),
            tags: clean_tags(input.tags),
            body: input.body,
            builtin: false,
            kind: if input.kind.trim().is_empty() {
                default_kind()
            } else {
                input.kind.trim().to_string()
            },
            created: ts.clone(),
            updated: ts,
        }
    } else {
        crate::memory::validate_id(&id)?;
        let idx = list
            .iter()
            .position(|t| t.id == id)
            .ok_or_else(|| format!("模板不存在: {id}"))?;
        let created = if list[idx].created.trim().is_empty() {
            ts.clone()
        } else {
            list[idx].created.clone()
        };
        let template = NoteTemplate {
            id,
            name: name.into(),
            description: input.description.trim().into(),
            tags: clean_tags(input.tags),
            body: input.body,
            builtin: list[idx].builtin,
            // 编辑时若没传 kind,保留原 kind;传了就按入参覆盖。
            kind: if input.kind.trim().is_empty() {
                list[idx].kind.clone()
            } else {
                input.kind.trim().to_string()
            },
            created,
            updated: ts,
        };
        list[idx] = template.clone();
        write_json(&dir.join(TEMPLATES_FILE), &list)?;
        return Ok(template);
    };
    list.push(template.clone());
    write_json(&dir.join(TEMPLATES_FILE), &list)?;
    Ok(template)
}

/// 删除模板(只删模板,已生成的笔记不动)。
pub(crate) fn delete_template_at(dir: &Path, id: &str) -> Result<(), String> {
    let mut list = load_templates(dir)?;
    let before = list.len();
    list.retain(|t| t.id != id);
    if list.len() == before {
        return Err(format!("模板不存在: {id}"));
    }
    write_json(&dir.join(TEMPLATES_FILE), &list)
}

pub(crate) fn find_template<'a>(
    list: &'a [NoteTemplate],
    id: &str,
) -> Result<&'a NoteTemplate, String> {
    list.iter()
        .find(|t| t.id == id)
        .ok_or_else(|| format!("模板不存在: {id}"))
}
