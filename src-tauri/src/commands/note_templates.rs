//! W6 D-02 模板与周期笔记命令层(薄封装,逻辑在 `note_templates`)。
//!
//! P1-2 / B11 扩展:同一存储同时承载笔记模板与任务模板,通过 `kind` 字段区分。

use chrono::Local;

use crate::commands::notes::NoteDoc;
use crate::note_templates as tpl;

#[tauri::command]
pub async fn note_template_list() -> Result<tpl::Overview, String> {
    tpl::overview()
}

#[tauri::command]
pub async fn note_template_save(template: tpl::TemplateInput) -> Result<tpl::NoteTemplate, String> {
    tpl::save_template(template)
}

#[tauri::command]
pub async fn note_template_delete(id: String) -> Result<(), String> {
    tpl::delete_template(&id)
}

#[tauri::command]
pub async fn note_template_create(
    template_id: String,
    title: Option<String>,
    selection: Option<String>,
) -> Result<NoteDoc, String> {
    tpl::create_note_from_template(&template_id, title, selection)
}

#[tauri::command]
pub async fn note_template_config_save(
    config: tpl::TemplateConfig,
) -> Result<tpl::TemplateConfig, String> {
    tpl::save_config(&crate::paths::data_dir(), &config)
}

/// P1-2 / B11:把任务模板应用到指定会话——渲染 body → 解析为 todo 条目 → 整表替换该会话 todos。
/// 返回解析出的条目数(0 = 模板 body 无可应用条目)。
#[tauri::command]
pub async fn task_template_apply(
    template_id: String,
    session_id: String,
) -> Result<usize, String> {
    if session_id.trim().is_empty() {
        return Err("缺少 session_id".into());
    }
    let data = crate::paths::data_dir();
    let templates = tpl::load_templates_pub(&data)?;
    let t = tpl::find_template_pub(&templates, &template_id)?;
    if t.kind != "task" {
        return Err(format!("模板「{}」不是任务模板(kind={})", t.name, t.kind));
    }
    let mut ctx = tpl::RenderContext::new(Local::now());
    ctx.project = crate::fs::paths::default_workspace_root()
        .ok()
        .and_then(|p| p.file_name().map(|n| n.to_string_lossy().to_string()))
        .unwrap_or_default();
    let items = tpl::parse_task_body(&t.body, &ctx);
    if items.is_empty() {
        return Ok(0);
    }
    let todo_items: Vec<crate::db::todos::TodoItem> = items
        .into_iter()
        .enumerate()
        .map(|(i, content)| {
            let suffix = &uuid::Uuid::new_v4().simple().to_string()[..8];
            crate::db::todos::TodoItem {
                id: format!("auto-{suffix}-{i}"),
                content,
                status: "pending".into(),
                priority: "medium".into(),
                task_id: None,
                subagent_id: None,
            }
        })
        .collect();
    let conn = crate::db::conn().lock().map_err(|e| e.to_string())?;
    crate::db::todos::replace(&conn, &session_id, &todo_items)?;
    Ok(todo_items.len())
}

/// P1-2 / B11:把当前会话 todo 列表反向导出为新任务模板。
/// 入参 `name` 必填;`description` 可选;返回新建模板。
#[tauri::command]
pub async fn task_template_save_from_todos(
    name: String,
    session_id: String,
    description: Option<String>,
) -> Result<tpl::NoteTemplate, String> {
    if name.trim().is_empty() {
        return Err("模板名称不能为空".into());
    }
    if session_id.trim().is_empty() {
        return Err("缺少 session_id".into());
    }
    let conn = crate::db::conn().lock().map_err(|e| e.to_string())?;
    let todos = crate::db::todos::list(&conn, &session_id)?;
    if todos.is_empty() {
        return Err("当前会话没有 todo 条目,无法保存为模板".into());
    }
    let items: Vec<String> = todos.into_iter().map(|t| t.content).collect();
    let body = tpl::todos_to_template_body(&items);
    drop(conn);
    tpl::save_template(tpl::TemplateInput {
        id: String::new(),
        name: name.trim().into(),
        description: description.unwrap_or_default().trim().into(),
        tags: vec!["任务".into()],
        body,
        kind: "task".into(),
    })
}
