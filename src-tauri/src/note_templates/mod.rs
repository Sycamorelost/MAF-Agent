//! W6 D-02 模板与周期笔记。
//!
//! - 模板是本地 Markdown 片段,变量在创建笔记时替换(`render` 纯函数);
//! - 模板存 `data/note-templates.json`,首次加载时种入 3 个内置模板;
//! - 周期状态存 `data/note-template-state.json`(只记录最近一次生成的日/周键);
//! - 周期生成默认关闭;笔记 id 按日期固定(`daily-YYYY-MM-DD` / `weekly-YYYY-Www`),
//!   同名文件已存在时绝不覆盖;
//! - 删除模板只删模板,已生成的笔记不受影响。

mod render;
mod settings;
mod store;
mod task_template;
#[cfg(test)]
mod tests;

pub use render::{RenderContext, render};
pub use settings::{TemplateConfig, load_config, save_config};
pub use task_template::{parse_body as parse_task_body, to_body as todos_to_template_body};
use store::{
    delete_template_at, find_template, load_templates, save_template_at, write_json,
};

pub(crate) use store::load_templates as load_templates_pub;
pub(crate) use store::find_template as find_template_pub;

use std::fs;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Datelike, Local};
use serde::{Deserialize, Serialize};

use crate::commands::notes as note_store;

/// 周期生成状态文件名。
const STATE_FILE: &str = "note-template-state.json";

/// 一个本地模板。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NoteTemplate {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub builtin: bool,
    /// P1-2:模板类型。`note`(默认) = 笔记模板;`task` = 任务模板,
    /// body 按每行一条 todo 条目解析(`- [ ] 内容` 或纯文本)。
    #[serde(default = "default_kind")]
    pub kind: String,
    #[serde(default)]
    pub created: String,
    #[serde(default)]
    pub updated: String,
}

pub(crate) fn default_kind() -> String {
    "note".into()
}

/// 新建/编辑模板的入参(`id` 为空 = 新建)。
#[derive(Debug, Clone, Deserialize)]
pub struct TemplateInput {
    #[serde(default)]
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub body: String,
    /// P1-2:`note`(默认) / `task`。
    #[serde(default = "default_kind")]
    pub kind: String,
}

/// 模板页一次性返回:模板列表 + 周期设置。
#[derive(Debug, Clone, Serialize)]
pub struct Overview {
    pub templates: Vec<NoteTemplate>,
    pub config: TemplateConfig,
}

/// 本次生成的笔记(供命令层返回与补索引)。
#[derive(Debug, Clone)]
pub struct CreatedNote {
    pub id: String,
    pub title: String,
    pub tags: Vec<String>,
    pub body: String,
    pub path: PathBuf,
    pub created: String,
    pub updated: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct PeriodicState {
    #[serde(default)]
    last_daily: String,
    #[serde(default)]
    last_weekly: String,
}

/// 按模板生成一篇笔记文件;同名文件已存在时返回 `None`(绝不覆盖)。
pub(crate) fn create_once_at(
    data: &Path,
    template: &NoteTemplate,
    title_pattern: &str,
    note_id: &str,
    ctx: &RenderContext,
) -> Result<Option<CreatedNote>, String> {
    crate::memory::validate_id(note_id)?;
    let dir = data.join("notes");
    fs::create_dir_all(&dir).map_err(|e| format!("创建笔记目录失败: {e}"))?;
    let path = dir.join(format!("{note_id}.md"));
    if path.exists() {
        return Ok(None);
    }
    let mut title = render(title_pattern, ctx);
    if title.trim().is_empty() {
        title = render(&template.name, ctx);
    }
    let title = title.trim().to_string();
    // 正文里的 {{title}} 用最终标题(而非模板名/空值)。
    let mut body_ctx = ctx.clone();
    body_ctx.title = title.clone();
    let body = render(&template.body, &body_ctx);
    let ts = ctx.now.to_rfc3339();
    let fm = note_store::NoteFrontmatter {
        id: note_id.into(),
        title: title.clone(),
        tags: template.tags.clone(),
        created: ts.clone(),
        updated: ts.clone(),
    };
    let text = note_store::render_note(&fm, &body);
    fs::write(&path, text).map_err(|e| format!("写入笔记失败: {e}"))?;
    Ok(Some(CreatedNote {
        id: note_id.into(),
        title,
        tags: template.tags.clone(),
        body,
        path,
        created: ts.clone(),
        updated: ts,
    }))
}

fn state_path(dir: &Path) -> PathBuf {
    dir.join(STATE_FILE)
}

fn load_state(dir: &Path) -> PeriodicState {
    fs::read_to_string(state_path(dir))
        .ok()
        .and_then(|text| serde_json::from_str::<PeriodicState>(&text).ok())
        .unwrap_or_default()
}

fn save_state(dir: &Path, state: &PeriodicState) -> Result<(), String> {
    write_json(&state_path(dir), state)
}

/// 周期生成(注入时钟):每日/每周各生成一次,同键不重复,已有文件不覆盖。
pub(crate) fn ensure_periodic_at(
    data: &Path,
    now: DateTime<Local>,
    config: &TemplateConfig,
    project: &str,
) -> Result<Vec<CreatedNote>, String> {
    if !config.daily_enabled && !config.weekly_enabled {
        return Ok(Vec::new());
    }
    let templates = load_templates(data)?;
    let mut state = load_state(data);
    let mut created = Vec::new();
    let mut ctx = RenderContext::new(now);
    ctx.project = project.to_string();

    if config.daily_enabled {
        let key = now.format("%Y-%m-%d").to_string();
        if state.last_daily != key {
            let template = find_template(&templates, &config.daily_template)?;
            let note_id = format!("daily-{key}");
            if let Some(note) = create_once_at(data, template, &config.daily_title, &note_id, &ctx)?
            {
                created.push(note);
            }
            state.last_daily = key;
            save_state(data, &state)?;
        }
    }

    if config.weekly_enabled {
        let week = now.iso_week();
        let key = format!("{}-W{:02}", week.year(), week.week());
        if state.last_weekly != key {
            let template = find_template(&templates, &config.weekly_template)?;
            let note_id = format!("weekly-{key}");
            if let Some(note) =
                create_once_at(data, template, &config.weekly_title, &note_id, &ctx)?
            {
                created.push(note);
            }
            state.last_weekly = key;
            save_state(data, &state)?;
        }
    }

    Ok(created)
}

fn project_name() -> String {
    crate::fs::paths::default_workspace_root()
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_string()))
        .unwrap_or_default()
}

/// 模板页数据(模板 + 周期设置)。
pub fn overview() -> Result<Overview, String> {
    let data = crate::paths::data_dir();
    Ok(Overview {
        templates: load_templates(&data)?,
        config: load_config(&data),
    })
}

pub fn save_template(input: TemplateInput) -> Result<NoteTemplate, String> {
    save_template_at(&crate::paths::data_dir(), input, Local::now())
}

pub fn delete_template(id: &str) -> Result<(), String> {
    delete_template_at(&crate::paths::data_dir(), id)
}

/// 从模板新建一篇笔记;`title` 为空时用模板名(同样支持变量)。
pub fn create_note_from_template(
    template_id: &str,
    title: Option<String>,
    selection: Option<String>,
) -> Result<note_store::NoteDoc, String> {
    let data = crate::paths::data_dir();
    let templates = load_templates(&data)?;
    let template = find_template(&templates, template_id)?.clone();
    let now = Local::now();
    let mut ctx = RenderContext::new(now);
    ctx.project = project_name();
    ctx.selection = selection.unwrap_or_default();
    let pattern = title
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty())
        .unwrap_or_else(|| template.name.clone());
    let mut rendered_title = render(&pattern, &ctx);
    if rendered_title.trim().is_empty() {
        rendered_title = render(&template.name, &ctx);
    }
    ctx.title = rendered_title.trim().to_string();
    let note_id = crate::memory::new_session_id();
    let note =
        create_once_at(&data, &template, &pattern, &note_id, &ctx)?.ok_or("笔记 id 冲突,请重试")?;
    note_store::index_note(
        &note.id,
        &note.title,
        &note_store::tags_to_db(&note.tags),
        &note.path.to_string_lossy(),
        &note.created,
        &note.updated,
        &note.body,
    )?;
    Ok(note_store::NoteDoc {
        id: note.id,
        title: note.title,
        tags: note.tags,
        created: note.created,
        updated: note.updated,
        body: note.body,
        path: note.path.to_string_lossy().to_string(),
    })
}

/// 启动与定时入口:默认关闭时直接返回;失败由调用方记日志。
pub fn ensure_periodic() -> Result<Vec<CreatedNote>, String> {
    let data = crate::paths::data_dir();
    let config = load_config(&data);
    if !config.daily_enabled && !config.weekly_enabled {
        return Ok(Vec::new());
    }
    let created = ensure_periodic_at(&data, Local::now(), &config, &project_name())?;
    for note in &created {
        note_store::index_note(
            &note.id,
            &note.title,
            &note_store::tags_to_db(&note.tags),
            &note.path.to_string_lossy(),
            &note.created,
            &note.updated,
            &note.body,
        )?;
    }
    Ok(created)
}

/// 后台巡检:启动即补一次,之后每 10 分钟检查跨日/跨周;默认关闭时不产生副作用。
pub fn spawn_periodic_watch() {
    std::thread::spawn(|| {
        loop {
            match ensure_periodic() {
                Ok(list) if !list.is_empty() => log::info!("周期笔记已生成 {} 篇", list.len()),
                Ok(_) => {}
                Err(e) => log::warn!("周期笔记生成失败: {e}"),
            }
            std::thread::sleep(std::time::Duration::from_secs(600));
        }
    });
}
