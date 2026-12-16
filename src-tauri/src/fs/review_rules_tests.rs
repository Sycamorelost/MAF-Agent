//! `fs::review_rules` 单元测试:三层规则命中、阻断语义与层顺序。

use super::*;

fn facts<'a>(rel: &'a str, size: i64, text: Option<&'a str>) -> FileFacts<'a> {
    FileFacts {
        rel,
        size,
        binary: false,
        text,
    }
}

#[test]
fn conflict_marker_blocks_delivery() {
    let text = "fn a() {}\n<<<<<<< HEAD\n=======\n>>>>>>> other\n";
    let hits = scan_file(&facts("src/a.rs", text.len() as i64, Some(text)));
    let hit = hits
        .iter()
        .find(|h| h.rule_id == "conflict_marker")
        .expect("必须识别未解决的合并冲突");
    assert_eq!(hit.level, "high");
    assert!(hit.blocking, "合并冲突未解决前不得判为可交付");
    assert_eq!(hit.layer, LAYER_STATIC);
    assert_eq!(hit.line, Some(2));
}

#[test]
fn leftover_marker_is_advice_only() {
    let text = "fn a() {}\n// TODO: 收尾\n";
    let hits = scan_file(&facts("src/a.rs", text.len() as i64, Some(text)));
    let hit = hits
        .iter()
        .find(|h| h.rule_id == "leftover_marker")
        .expect("必须识别遗留标记");
    assert_eq!(hit.level, "low");
    assert!(!hit.blocking, "遗留标记只提示,不阻断交付");
    assert_eq!(hit.line, Some(2));
}

#[test]
fn oversized_file_is_medium() {
    let hits = scan_file(&facts("src/big.ts", 300 * 1024, Some("export {};\n")));
    let hit = hits
        .iter()
        .find(|h| h.rule_id == "oversized_file")
        .expect("超过 200KB 必须提示");
    assert_eq!(hit.level, "medium");
    assert!(!hit.blocking);
}

#[test]
fn binary_file_is_not_scanned() {
    let hits = scan_file(&FileFacts {
        rel: "assets/logo.png",
        size: 4096,
        binary: true,
        text: None,
    });
    assert!(hits.is_empty(), "二进制文件不做文本规则扫描");
}

#[test]
fn clean_file_has_no_hits() {
    let text = "export const a = 1;\n";
    assert!(scan_file(&facts("src/a.ts", text.len() as i64, Some(text))).is_empty());
}

#[test]
fn structural_partial_checkpoint_blocks() {
    let hits = structural_hits(3, false);
    let hit = hits
        .iter()
        .find(|h| h.rule_id == "checkpoint_partial")
        .expect("检查点不完整必须上报");
    assert_eq!(hit.level, "high");
    assert!(hit.blocking);
    assert_eq!(hit.layer, LAYER_STRUCTURAL);
    assert!(
        structural_hits(3, true)
            .iter()
            .all(|h| h.rule_id != "checkpoint_partial")
    );
}

#[test]
fn structural_many_files_warns_without_blocking() {
    let hit = structural_hits(41, true)
        .into_iter()
        .find(|h| h.rule_id == "too_many_files")
        .expect("改动文件过多必须提示");
    assert_eq!(hit.level, "medium");
    assert!(!hit.blocking);
    assert!(
        structural_hits(40, true)
            .iter()
            .all(|h| h.rule_id != "too_many_files")
    );
}

#[test]
fn evidence_rule_when_tests_missing() {
    let hit = evidence_hits(true, false)
        .into_iter()
        .find(|h| h.rule_id == "no_test_run")
        .expect("改动后未跑测试必须进证据层");
    assert_eq!(hit.level, "medium");
    assert!(!hit.blocking);
    assert_eq!(hit.layer, LAYER_EVIDENCE);
    assert!(evidence_hits(true, true).is_empty());
    assert!(
        evidence_hits(false, false).is_empty(),
        "没有改动时不提示未跑测试"
    );
}

#[test]
fn rule_table_is_stable() {
    let table = [
        (
            &RULE_CONFLICT,
            "conflict_marker",
            LAYER_STATIC,
            "high",
            true,
        ),
        (
            &RULE_LEFTOVER,
            "leftover_marker",
            LAYER_STATIC,
            "low",
            false,
        ),
        (
            &RULE_OVERSIZED,
            "oversized_file",
            LAYER_STATIC,
            "medium",
            false,
        ),
        (
            &RULE_CHECKPOINT_PARTIAL,
            "checkpoint_partial",
            LAYER_STRUCTURAL,
            "high",
            true,
        ),
        (
            &RULE_MANY_FILES,
            "too_many_files",
            LAYER_STRUCTURAL,
            "medium",
            false,
        ),
        (
            &RULE_NO_TEST,
            "no_test_run",
            LAYER_EVIDENCE,
            "medium",
            false,
        ),
    ];
    for (rule, id, layer, level, blocking) in table {
        assert_eq!(rule.id, id);
        assert_eq!(rule.layer, layer);
        assert_eq!(rule.level, level);
        assert_eq!(rule.blocking, blocking);
        assert!(!rule.suggestion.is_empty(), "每条规则必须给出可执行的建议");
    }
}

#[test]
fn layer_order_and_labels_are_stable() {
    assert_eq!(LAYERS, [LAYER_STATIC, LAYER_STRUCTURAL, LAYER_EVIDENCE]);
    assert_eq!(layer_label(LAYER_STATIC), "静态扫描");
    assert_eq!(layer_label(LAYER_STRUCTURAL), "改动结构");
    assert_eq!(layer_label(LAYER_EVIDENCE), "验证证据");
    assert_eq!(layer_label("unknown"), "其他");
}
