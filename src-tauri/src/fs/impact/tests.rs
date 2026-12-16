//! `fs::impact` 单元测试:解析、多跳反向推导与置信度降级。

use super::parse::{rs_candidates, ts_specifiers};
use super::*;

fn tmp_ws() -> PathBuf {
    let p = std::env::temp_dir().join(format!("maf-impact-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(p.join("src")).unwrap();
    p
}

fn write(root: &Path, name: &str, body: &str) {
    let p = root.join(name);
    if let Some(parent) = p.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    std::fs::write(p, body).unwrap();
}

#[test]
fn ts_specifiers_covers_common_forms() {
    let src = r#"
      import a from './a';
      import './side.css';
      const b = require("./b");
      const c = await import('./c');
    "#;
    let got = ts_specifiers(src);
    assert!(got.contains(&"./a".to_string()));
    assert!(got.contains(&"./side.css".to_string()));
    assert!(got.contains(&"./b".to_string()));
    assert!(got.contains(&"./c".to_string()));
}

#[test]
fn rust_candidates_expand_use_paths() {
    let got = rs_candidates("use crate::db::sessions::set_mode;\npub mod impact;\n");
    assert!(got.iter().any(|c| c == "db/sessions/set_mode"));
    assert!(got.iter().any(|c| c == "db/sessions"));
    assert!(got.iter().any(|c| c == "impact"));
}

#[test]
fn analyze_finds_one_hop_dependents_and_tests() {
    let root = tmp_ws();
    write(&root, "src/a.ts", "export const a = 1;\n");
    write(
        &root,
        "src/b.ts",
        "import { a } from './a';\nexport const b = a;\n",
    );
    write(&root, "src/a.test.ts", "import { a } from './a';\n");
    let impact = analyze_at(&root, &["src/a.ts".to_string()], None).unwrap();
    assert_eq!(impact.confidence, "high");
    assert!(
        impact
            .dependents
            .iter()
            .any(|d| d.path == "src/b.ts" && d.via.iter().any(|v| v == "src/a.ts"))
    );
    assert!(impact.tests.contains(&"src/a.test.ts".to_string()));
    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn analyze_two_hop_marks_depth() {
    let root = tmp_ws();
    write(&root, "src/a.ts", "export const a = 1;\n");
    write(&root, "src/b.ts", "import { a } from './a';\n");
    write(&root, "src/c.ts", "import { b } from './b';\n");
    let impact = analyze_at(&root, &["src/a.ts".to_string()], None).unwrap();
    let b = impact.dependents.iter().find(|d| d.path == "src/b.ts");
    let c = impact.dependents.iter().find(|d| d.path == "src/c.ts");
    assert_eq!(b.map(|d| d.depth), Some(1), "直接依赖必须是第 1 跳");
    assert_eq!(c.map(|d| d.depth), Some(2), "间接依赖必须是第 2 跳");
    assert_eq!(impact.max_depth, 2);
    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn analyze_depth_limit_one_skips_second_hop() {
    let root = tmp_ws();
    write(&root, "src/a.ts", "export const a = 1;\n");
    write(&root, "src/b.ts", "import { a } from './a';\n");
    write(&root, "src/c.ts", "import { b } from './b';\n");
    let impact = analyze_at(&root, &["src/a.ts".to_string()], Some(1)).unwrap();
    assert!(impact.dependents.iter().any(|d| d.path == "src/b.ts"));
    assert!(
        !impact.dependents.iter().any(|d| d.path == "src/c.ts"),
        "限定 1 跳时不得出现两跳依赖"
    );
    assert_eq!(impact.max_depth, 1);
    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn analyze_cycle_terminates() {
    let root = tmp_ws();
    write(
        &root,
        "src/a.ts",
        "import { b } from './b';\nexport const a = b;\n",
    );
    write(
        &root,
        "src/b.ts",
        "import { a } from './a';\nexport const b = a;\n",
    );
    let impact = analyze_at(&root, &["src/a.ts".to_string()], Some(3)).unwrap();
    let hits = impact
        .dependents
        .iter()
        .filter(|d| d.path == "src/b.ts")
        .count();
    assert_eq!(hits, 1, "环形依赖只能记一次,不能发散");
    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn analyze_reports_unresolved_paths() {
    let root = tmp_ws();
    write(&root, "src/a.ts", "export const a = 1;\n");
    let impact = analyze_at(&root, &["src/missing.ts".to_string()], None).unwrap();
    assert_eq!(impact.confidence, "medium");
    assert!(impact.unresolved.iter().any(|p| p == "src/missing.ts"));
    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn analyze_requires_paths() {
    let root = tmp_ws();
    assert!(analyze_at(&root, &[], None).is_err());
    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn analyze_rust_mod_edges() {
    let root = tmp_ws();
    write(&root, "src/db/sessions.rs", "pub fn get() {}\n");
    write(
        &root,
        "src/commands.rs",
        "use crate::db::sessions;\nfn x() { sessions::get(); }\n",
    );
    write(
        &root,
        "src/db/sessions_tests.rs",
        "use crate::db::sessions::get;\n",
    );
    let impact = analyze_at(&root, &["src/db/sessions.rs".to_string()], None).unwrap();
    assert!(
        impact
            .dependents
            .iter()
            .any(|d| d.path == "src/commands.rs")
    );
    assert!(
        impact
            .tests
            .contains(&"src/db/sessions_tests.rs".to_string())
    );
    std::fs::remove_dir_all(&root).ok();
}
