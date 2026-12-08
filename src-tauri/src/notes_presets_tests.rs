use super::*;

/// 隔离临时目录(进程 id + 时间戳保证唯一;结束尽力清理)。
fn temp_dir(tag: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir().join(format!(
        "myagent-notes-presets-{tag}-{}-{nanos}",
        std::process::id()
    ))
}

#[test]
fn presets_registry_well_formed() {
    let list = presets();
    assert_eq!(list.len(), 11);
    let mut ids: Vec<&str> = list.iter().map(|p| p.id).collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), 11, "预置 id 必须唯一");
    for p in &list {
        crate::memory::validate_id(p.id).unwrap_or_else(|e| panic!("{} id 非法: {e}", p.id));
        assert!(p.id.starts_with("preset-"), "{} 须以 preset- 开头", p.id);
        assert!(!p.title.trim().is_empty(), "{} 缺标题", p.id);
        assert!(p.tags.contains(&"预置"), "{} 缺「预置」标签", p.id);
        assert!(p.body.len() > 200, "{} 正文过短", p.id);
        // 术语表必须含表格;速查篇至少含一个标题行
        assert!(
            p.body.contains('|') || p.body.contains("# "),
            "{} 内容形态异常",
            p.id
        );
    }
}

#[test]
fn seed_writes_files_and_is_idempotent() {
    let dir = temp_dir("seed");
    let first = seed_into(&dir).expect("首次种子");
    assert_eq!(first.len(), 11);
    // 落盘文件可被 notes 解析层完整读回(front-matter 往返)
    for s in &first {
        let raw = fs::read_to_string(&s.path).unwrap();
        let (fm, body) = note_store::parse_note(&raw);
        assert_eq!(fm.id, s.id);
        assert_eq!(fm.title, s.title);
        assert_eq!(fm.tags, s.tags);
        assert_eq!(body.trim(), s.body.trim());
    }
    // 幂等:第二次种子 0 条
    let second = seed_into(&dir).expect("二次种子");
    assert!(second.is_empty());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn deleted_preset_never_resurrects() {
    let dir = temp_dir("nores");
    seed_into(&dir).expect("首次种子");
    let victim = dir.join("preset-terms-it.md");
    fs::remove_file(&victim).unwrap();
    let again = seed_into(&dir).expect("删除后再种子");
    assert!(again.is_empty(), "用户删除的预置笔记不得复活");
    assert!(!victim.exists());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn user_file_same_name_not_overwritten() {
    let dir = temp_dir("keep");
    fs::create_dir_all(&dir).unwrap();
    let mine = dir.join("preset-terms-it.md");
    fs::write(&mine, "用户自己的同名笔记").unwrap();
    let seeded = seed_into(&dir).expect("种子");
    // 同名文件被保留、不覆盖;其余 10 条正常落盘
    assert_eq!(seeded.len(), 10);
    assert_eq!(fs::read_to_string(&mine).unwrap(), "用户自己的同名笔记");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn corrupt_marker_recovers_to_full_seed() {
    let dir = temp_dir("corrupt");
    fs::create_dir_all(&dir).unwrap();
    fs::write(marker_path(&dir), "{不是合法 json").unwrap();
    let seeded = seed_into(&dir).expect("损坏 marker 应按未种子处理");
    assert_eq!(seeded.len(), 11);
    // marker 被重写为合法 JSON
    let m = load_marker(&dir);
    assert_eq!(m.version, SEED_VERSION);
    assert_eq!(m.seeded.len(), 11);
    let _ = fs::remove_dir_all(&dir);
}

// ===== 一键重新导入(恢复 + 合并 + 极端情况) =====

#[test]
fn reimport_empty_dir_adds_all_then_all_skipped() {
    let dir = temp_dir("ri-empty");
    let (r1, c1) = reimport_into(&dir).expect("首次导入");
    assert_eq!(r1.added.len(), 11);
    assert!(r1.merged.is_empty() && r1.skipped.is_empty());
    assert_eq!(c1.len(), 11, "11 条全部需补索引");
    // 第二次:完全重复全部跳过,零写入
    let (r2, c2) = reimport_into(&dir).expect("二次导入");
    assert_eq!(r2.skipped.len(), 11);
    assert!(r2.added.is_empty() && r2.merged.is_empty() && c2.is_empty());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn reimport_restores_deleted_and_updates_marker() {
    let dir = temp_dir("ri-restore");
    seed_into(&dir).unwrap();
    fs::remove_file(dir.join("preset-terms-it.md")).unwrap();
    fs::remove_file(dir.join("preset-table-csv.md")).unwrap();
    // seed 不复活,但 reimport 主动恢复
    let (report, changed) = reimport_into(&dir).expect("导入");
    assert_eq!(report.added.len(), 2);
    assert_eq!(report.skipped.len(), 9);
    assert_eq!(changed.len(), 2);
    assert!(dir.join("preset-terms-it.md").exists());
    // marker 同步:之后再 seed 也不会重复
    let m = load_marker(&dir);
    assert_eq!(m.seeded.len(), 11);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn reimport_merges_user_edits_zero_loss() {
    let dir = temp_dir("ri-merge");
    seed_into(&dir).unwrap();
    // 用户改写 IT 术语表:换标题、删章节、删行、加私货
    let user_body = "# 我的技术术语\n\n## 一、基础概念\n\n| 英文 | 中文 | 备注 |\n| --- | --- | --- |\n| function | 函式 | |\n| my-own | 私货 | |\n";
    let fm = note_store::NoteFrontmatter {
        id: "preset-terms-it".into(),
        title: "我的技术术语(改名)".into(),
        tags: vec!["预置".into(), "私有".into()],
        created: "2026-01-01T00:00:00+08:00".into(),
        updated: "2026-01-01T00:00:00+08:00".into(),
    };
    fs::write(
        dir.join("preset-terms-it.md"),
        note_store::render_note(&fm, user_body),
    )
    .unwrap();

    let (report, _) = reimport_into(&dir).expect("导入");
    assert_eq!(report.merged.len(), 1, "仅 1 条被合并");
    assert_eq!(report.skipped.len(), 10);
    let item = &report.merged[0];
    assert_eq!(item.title, "我的技术术语(改名)", "用户标题不被覆盖");
    assert!(
        item.detail.contains("恢复章节"),
        "缺章节应恢复: {}",
        item.detail
    );
    assert!(
        item.detail.contains("表格「一、基础概念」补充"),
        "被删的预置行应按首列键补回: {}",
        item.detail
    );
    assert!(
        !item.detail.contains("补充 21"),
        "function 行已存在不得重复补: {}",
        item.detail
    );

    // 落盘内容核对:用户行保留 + 预置缺漏补回 + front-matter 用户字段保留
    let raw = fs::read_to_string(dir.join("preset-terms-it.md")).unwrap();
    let (fm2, body2) = note_store::parse_note(&raw);
    assert_eq!(fm2.title, "我的技术术语(改名)");
    assert_eq!(fm2.created, "2026-01-01T00:00:00+08:00", "created 保留");
    assert!(fm2.tags.contains(&"私有".to_string()), "用户标签保留");
    assert!(body2.contains("| function | 函式 | |"), "用户译法保留");
    assert!(body2.contains("| my-own | 私货 | |"), "用户自增行保留");
    assert!(body2.contains("| variable | 变量 | |"), "被删行补回");
    assert!(body2.contains("## 四、安全与身份"), "被删章节恢复");

    // 幂等:再导入全部跳过
    let (r2, _) = reimport_into(&dir).expect("二次导入");
    assert_eq!(r2.skipped.len(), 11);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn reimport_foreign_note_gets_sections_and_preset_fm() {
    let dir = temp_dir("ri-foreign");
    seed_into(&dir).unwrap();
    // 同名文件被用户彻底换成无 front-matter 的私人文本
    fs::write(dir.join("preset-table-csv.md"), "买菜清单\n\n- 白菜\n").unwrap();
    let (report, _) = reimport_into(&dir).expect("导入");
    assert_eq!(report.merged.len(), 1);
    let raw = fs::read_to_string(dir.join("preset-table-csv.md")).unwrap();
    let (fm, body) = note_store::parse_note(&raw);
    assert_eq!(fm.title, "CSV/TSV 约定与常见坑", "空标题回落预置");
    assert!(fm.tags.contains(&"预置".to_string()));
    assert!(body.starts_with("买菜清单"), "用户原文保留在开头");
    assert!(body.contains("RFC 4180 核心规则"), "预置章节并入");
    let _ = fs::remove_dir_all(&dir);
}
