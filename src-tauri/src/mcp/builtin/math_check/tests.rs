//! `math_check` 单测：每个 action 至少一条正例与一条应当阻断的反例。

use super::checks::{contract_action, numeric_action, stat_action, symbols_action};
use super::report::manifest_action;
use super::*;
use serde_json::json;

fn temp_root(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("maf-check-{tag}-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn empty_action_is_rejected() {
    let (text, ok) = exec(&json!({}), None);
    assert!(!ok);
    assert!(text.contains("缺少 action"));
}

#[test]
fn symbols_detects_dimension_mismatch() {
    let root = temp_root("symbols");
    let body = "# 论文\n\n## 模型假设\n\n1. 忽略空气阻力。\n\n## 符号说明\n\n| 符号 | 含义 | 单位 |\n|---|---|---|\n| v | 速度 | m/s |\n| s | 位移 | m |\n| t | 时间 | s |\n\n## 模型\n\n由假设 1 可得\n\nv = s / t\n";
    std::fs::write(root.join("body.md"), body).unwrap();
    let (text, ok) = symbols_action(&json!({"text_path": "body.md"}), &root);
    assert!(ok, "{text}");
    assert!(text.contains("equations_checked=1"), "{text}");
    let bad = body.replace("v = s / t", "v = s * t");
    std::fs::write(root.join("bad.md"), bad).unwrap();
    let (text, ok) = symbols_action(&json!({"text_path": "bad.md"}), &root);
    assert!(!ok, "{text}");
    assert!(text.contains("量纲不一致"), "{text}");
    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn contract_flags_missing_column_and_rate() {
    let root = temp_root("contract");
    std::fs::write(root.join("d.csv"), "id,value\n1,2\n2,\n3,4\n").unwrap();
    let (text, ok) = contract_action(
        &json!({
            "data_path": "d.csv",
            "contract": [{"name": "id", "type": "number"}, {"name": "value", "type": "number", "max_missing_rate": 0.1}]
        }),
        &root,
    );
    assert!(!ok, "{text}");
    assert!(text.contains("缺失率"), "{text}");
    let (text, ok) = contract_action(
        &json!({"data_path": "d.csv", "contract": [{"name": "ghost"}]}),
        &root,
    );
    assert!(!ok);
    assert!(text.contains("缺少必备列"), "{text}");
    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn numeric_reads_inline_checks() {
    let root = temp_root("numeric");
    let (text, ok) = numeric_action(
        &json!({"checks": [{"label": "最优值", "actual": 12.0, "expected": 12.0}]}),
        &root,
    );
    assert!(ok, "{text}");
    let (text, ok) = numeric_action(
        &json!({"checks": [{"label": "最优值", "actual": 12.5, "expected": 12.0}]}),
        &root,
    );
    assert!(!ok);
    assert!(text.contains("超过容差"), "{text}");
    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn stat_reports_tests_and_multiple_comparison() {
    let root = temp_root("stat");
    let (text, ok) = stat_action(
        &json!({
            "groups": [
                {"label": "A", "values": [1,2,3,4,5,6,7,8,9,10]},
                {"label": "B", "values": [2,3,4,5,6,7,8,9,10,11]}
            ],
            "pvalues": [0.01, 0.04, 0.2]
        }),
        &root,
    );
    assert!(ok, "{text}");
    assert!(text.contains("Levene"), "{text}");
    assert!(text.contains("多重比较校正"), "{text}");
    std::fs::remove_dir_all(&root).ok();
}

#[test]
fn manifest_roundtrip_and_templates() {
    let root = temp_root("manifest");
    std::fs::write(root.join("m.py"), "print(1)\n").unwrap();
    let (text, ok) = manifest_action(
        &json!({"scripts": ["m.py"], "run_command": "python m.py", "seed": 7}),
        &root,
    );
    assert!(ok, "{text}");
    let (text, ok) = manifest_action(&json!({"verify": true}), &root);
    assert!(ok, "{text}");
    let text = templates::list();
    assert!(text.contains("lp"));
    std::fs::remove_dir_all(&root).ok();
}
