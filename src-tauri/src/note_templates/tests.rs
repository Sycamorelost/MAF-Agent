//! `note_templates` 单元测试:变量渲染、模板 CRUD、周期生成。

use std::fs;
use std::path::PathBuf;

use chrono::{Local, TimeZone};

use super::settings::{
    DEFAULT_DAILY_TEMPLATE, DEFAULT_DAILY_TITLE, DEFAULT_WEEKLY_TEMPLATE, DEFAULT_WEEKLY_TITLE,
    config_path,
};
use super::store::{TEMPLATES_FILE, delete_template_at, load_templates, save_template_at};
use super::*;
use crate::commands::notes as note_store;

fn temp(name: &str) -> PathBuf {
    let p = std::env::temp_dir().join(format!("maf-tpl-{name}-{}", uuid::Uuid::new_v4().simple()));
    fs::create_dir_all(&p).unwrap();
    p
}

fn at(y: i32, mo: u32, d: u32, h: u32, mi: u32) -> DateTime<Local> {
    Local.with_ymd_and_hms(y, mo, d, h, mi, 0).unwrap()
}

fn ctx(now: DateTime<Local>) -> RenderContext {
    let mut c = RenderContext::new(now);
    c.project = "myAgent".into();
    c.selection = "被选中的文本".into();
    c.title = "今日".into();
    c
}

#[test]
fn render_replaces_all_supported_variables() {
    let out = render(
        "# {{title}} {{date}} {{week}} {{time}} {{datetime}}\n项目:{{project}}\n选中:{{selection}}",
        &ctx(at(2026, 12, 9, 10, 5)),
    );
    assert_eq!(
        out,
        "# 今日 2026-12-09 2026-W50 10:05 2026-12-09 10:05\n项目:myAgent\n选中:被选中的文本"
    );
}

#[test]
fn render_custom_date_formats() {
    let c = ctx(at(2026, 12, 9, 10, 5));
    assert_eq!(render("{{date:YYYY年MM月DD日}}", &c), "2026年12月09日");
    assert_eq!(render("{{date:%Y/%m/%d}}", &c), "2026/12/09");
    // 非法 chrono 格式保持原文,不 panic
    assert_eq!(render("{{date:%Q}}", &c), "{{date:%Q}}");
}

#[test]
fn render_unknown_and_empty_markers_are_kept() {
    let c = ctx(at(2026, 12, 9, 10, 5));
    assert_eq!(render("{{foo}} {{}} {{ title }}", &c), "{{foo}} {{}} 今日");
    assert_eq!(render("没有变量", &c), "没有变量");
}

#[test]
fn render_does_not_expand_inserted_values() {
    let mut c = RenderContext::new(at(2026, 12, 9, 10, 5));
    c.selection = "{{date}}".into();
    assert_eq!(render("{{selection}}", &c), "{{date}}");
}

#[test]
fn render_empty_context_yields_empty_strings() {
    let c = RenderContext::new(at(2026, 12, 9, 10, 5));
    assert_eq!(
        render("[{{project}}][{{selection}}][{{title}}]", &c),
        "[][][]"
    );
}

#[test]
fn builtins_seed_once_on_first_load() {
    let dir = temp("seed");
    let first = load_templates(&dir).unwrap();
    assert!(first.len() >= 3);
    assert!(first.iter().all(|t| t.builtin));
    let ids: Vec<String> = first.iter().map(|t| t.id.clone()).collect();
    assert!(ids.contains(&DEFAULT_DAILY_TEMPLATE.to_string()));
    assert!(ids.contains(&DEFAULT_WEEKLY_TEMPLATE.to_string()));
    assert!(dir.join(TEMPLATES_FILE).exists());
    let second = load_templates(&dir).unwrap();
    assert_eq!(ids, second.iter().map(|t| t.id.clone()).collect::<Vec<_>>());
}

#[test]
fn save_creates_generated_id_and_persists() {
    let dir = temp("save");
    let t = save_template_at(
        &dir,
        TemplateInput {
            id: String::new(),
            name: "  周报  ".into(),
            description: " 每周汇总 ".into(),
            tags: vec![" 周报 ".into(), String::new()],
            body: "# {{date}}".into(),
            kind: "note".into(),
        },
        at(2026, 12, 9, 8, 0),
    )
    .unwrap();
    assert!(t.id.starts_with("tpl-"));
    assert_eq!(t.name, "周报");
    assert_eq!(t.description, "每周汇总");
    assert_eq!(t.tags, vec!["周报".to_string()]);
    assert!(!t.builtin);
    assert!(
        load_templates(&dir)
            .unwrap()
            .iter()
            .any(|x| x.id == t.id && x.body == "# {{date}}")
    );
}

#[test]
fn save_rejects_empty_name_and_missing_id() {
    let dir = temp("badname");
    let err = save_template_at(
        &dir,
        TemplateInput {
            id: String::new(),
            name: "   ".into(),
            description: String::new(),
            tags: vec![],
            body: String::new(),
            kind: "note".into(),
        },
        at(2026, 12, 9, 8, 0),
    )
    .unwrap_err();
    assert!(err.contains("名称"));
    let err = save_template_at(
        &dir,
        TemplateInput {
            id: "not-exist".into(),
            name: "x".into(),
            description: String::new(),
            tags: vec![],
            body: String::new(),
            kind: "note".into(),
        },
        at(2026, 12, 9, 8, 0),
    )
    .unwrap_err();
    assert!(err.contains("不存在"));
}

#[test]
fn editing_builtin_keeps_builtin_flag_and_created() {
    let dir = temp("edit");
    let builtin = load_templates(&dir)
        .unwrap()
        .into_iter()
        .find(|t| t.id == DEFAULT_DAILY_TEMPLATE)
        .unwrap();
    let edited = save_template_at(
        &dir,
        TemplateInput {
            id: builtin.id.clone(),
            name: "我的日记".into(),
            description: String::new(),
            tags: builtin.tags.clone(),
            body: "改过".into(),
            kind: builtin.kind.clone(),
        },
        at(2026, 12, 10, 8, 0),
    )
    .unwrap();
    assert!(edited.builtin);
    assert_eq!(edited.created, builtin.created);
    assert_ne!(edited.updated, builtin.updated);
}

#[test]
fn delete_template_keeps_existing_notes() {
    let dir = temp("delete");
    let tpl = load_templates(&dir)
        .unwrap()
        .into_iter()
        .find(|t| t.id == DEFAULT_DAILY_TEMPLATE)
        .unwrap();
    let note = create_once_at(
        &dir,
        &tpl,
        "{{title}}",
        "daily-2026-12-09",
        &ctx(at(2026, 12, 9, 8, 0)),
    )
    .unwrap()
    .unwrap();
    assert!(note.path.exists());
    delete_template_at(&dir, &tpl.id).unwrap();
    assert!(note.path.exists());
    assert!(!load_templates(&dir).unwrap().iter().any(|t| t.id == tpl.id));
    assert!(delete_template_at(&dir, &tpl.id).is_err());
}

#[test]
fn broken_template_file_is_reported_not_reset() {
    let dir = temp("broken");
    fs::write(dir.join(TEMPLATES_FILE), "{bad json").unwrap();
    let err = load_templates(&dir).unwrap_err();
    assert!(err.contains("格式"));
    assert_eq!(
        fs::read_to_string(dir.join(TEMPLATES_FILE)).unwrap(),
        "{bad json"
    );
}

#[test]
fn config_defaults_are_disabled() {
    let dir = temp("cfg");
    let cfg = load_config(&dir);
    assert!(!cfg.daily_enabled);
    assert!(!cfg.weekly_enabled);
    assert_eq!(cfg.daily_template, DEFAULT_DAILY_TEMPLATE);
    assert_eq!(cfg.daily_title, DEFAULT_DAILY_TITLE);
    assert_eq!(cfg.weekly_title, DEFAULT_WEEKLY_TITLE);
    assert!(!config_path(&dir).exists());
}

#[test]
fn config_save_normalizes_empty_fields() {
    let dir = temp("cfgsave");
    let saved = save_config(
        &dir,
        &TemplateConfig {
            daily_enabled: true,
            daily_template: " ".into(),
            daily_title: String::new(),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(saved.daily_enabled);
    assert_eq!(saved.daily_template, DEFAULT_DAILY_TEMPLATE);
    assert_eq!(saved.daily_title, DEFAULT_DAILY_TITLE);
    assert_eq!(load_config(&dir), saved);
    fs::write(config_path(&dir), "{bad").unwrap();
    assert!(!load_config(&dir).daily_enabled);
}

#[test]
fn periodic_disabled_creates_nothing() {
    let dir = temp("periodic-off");
    let created = ensure_periodic_at(
        &dir,
        at(2026, 12, 9, 9, 0),
        &TemplateConfig::default(),
        "proj",
    )
    .unwrap();
    assert!(created.is_empty());
    assert!(!dir.join("notes").exists());
    assert!(!dir.join(TEMPLATES_FILE).exists());
}

#[test]
fn periodic_daily_creates_once_per_day() {
    let dir = temp("daily");
    let cfg = TemplateConfig {
        daily_enabled: true,
        ..Default::default()
    };
    let created = ensure_periodic_at(&dir, at(2026, 12, 9, 8, 0), &cfg, "proj").unwrap();
    assert_eq!(created.len(), 1);
    assert_eq!(created[0].id, "daily-2026-12-09");
    assert_eq!(created[0].title, "日记 2026-12-09");
    assert!(created[0].body.contains("2026-12-09"));
    assert!(created[0].body.contains("proj"));
    // 正文 {{title}} 用最终标题填充
    assert!(created[0].body.contains("- 标题:日记 2026-12-09"));
    let raw = fs::read_to_string(&created[0].path).unwrap();
    let (fm, body) = note_store::parse_note(&raw);
    assert_eq!(fm.title, "日记 2026-12-09");
    assert_eq!(body.trim_end(), created[0].body.trim_end());
    assert!(
        ensure_periodic_at(&dir, at(2026, 12, 9, 22, 0), &cfg, "proj")
            .unwrap()
            .is_empty()
    );
    let next = ensure_periodic_at(&dir, at(2026, 12, 10, 8, 0), &cfg, "proj").unwrap();
    assert_eq!(next[0].id, "daily-2026-12-10");
}

#[test]
fn periodic_weekly_creates_once_per_week() {
    let dir = temp("weekly");
    let cfg = TemplateConfig {
        weekly_enabled: true,
        ..Default::default()
    };
    let created = ensure_periodic_at(&dir, at(2026, 12, 9, 8, 0), &cfg, "proj").unwrap();
    assert_eq!(created[0].id, "weekly-2026-W50");
    assert!(
        ensure_periodic_at(&dir, at(2026, 12, 13, 8, 0), &cfg, "proj")
            .unwrap()
            .is_empty()
    );
    let next = ensure_periodic_at(&dir, at(2026, 12, 14, 8, 0), &cfg, "proj").unwrap();
    assert_eq!(next[0].id, "weekly-2026-W51");
}

#[test]
fn periodic_never_overwrites_existing_note() {
    let dir = temp("keep");
    let notes = dir.join("notes");
    fs::create_dir_all(&notes).unwrap();
    fs::write(notes.join("daily-2026-12-09.md"), "我的日记").unwrap();
    let cfg = TemplateConfig {
        daily_enabled: true,
        ..Default::default()
    };
    assert!(
        ensure_periodic_at(&dir, at(2026, 12, 9, 8, 0), &cfg, "proj")
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        fs::read_to_string(notes.join("daily-2026-12-09.md")).unwrap(),
        "我的日记"
    );
}

#[test]
fn periodic_missing_template_errors_without_note() {
    let dir = temp("missing");
    let cfg = TemplateConfig {
        daily_enabled: true,
        daily_template: "tpl-gone".into(),
        ..Default::default()
    };
    let err = ensure_periodic_at(&dir, at(2026, 12, 9, 8, 0), &cfg, "proj").unwrap_err();
    assert!(err.contains("模板不存在"));
    assert!(!dir.join("notes").join("daily-2026-12-09.md").exists());
}
