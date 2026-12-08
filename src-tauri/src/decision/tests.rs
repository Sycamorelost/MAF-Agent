//! 需求决策的冻结用例:参数校验、答案校验、摘要与自然语言跳过识别。

use serde_json::json;

use super::*;

fn options() -> serde_json::Value {
    json!([
        { "id": "rust", "title": "Rust", "description": "性能与安全" },
        { "id": "ts", "title": "TypeScript" }
    ])
}

fn args(questions: serde_json::Value) -> serde_json::Value {
    json!({ "topic": "技术方案", "stage": "planning", "questions": questions })
}

fn single_question(mode: &str, required: bool, allow_custom: bool) -> serde_json::Value {
    json!([{
        "id": "stack",
        "prompt": "用什么技术栈?",
        "selection_mode": mode,
        "required": required,
        "allow_custom": allow_custom,
        "options": options(),
        "recommended": ["rust"],
        "recommended_reason": "团队更熟"
    }])
}

#[test]
fn accepts_one_to_three_grouped_questions() {
    let one =
        normalize_request(&args(single_question("single", true, true)), "s", "r", "t").unwrap();
    assert_eq!(one.questions.len(), 1);
    assert_eq!(one.stage, "planning");
    assert_eq!(one.source, "model");
    assert_eq!(one.questions[0].recommended, vec!["rust"]);

    let three = json!([
        { "id": "q1", "prompt": "文体?", "options": [{ "id": "a", "title": "A" }] },
        { "id": "q2", "prompt": "受众?", "selection_mode": "open" },
        { "id": "q3", "prompt": "篇幅?", "selection_mode": "multiple", "options": [{ "id": "short", "title": "短" }, { "id": "long", "title": "长" }] }
    ]);
    let req = normalize_request(&args(three), "s", "r", "t").unwrap();
    assert_eq!(req.questions.len(), 3);
    assert_eq!(req.questions[1].selection_mode, "open");
}

#[test]
fn rejects_empty_or_too_many_questions() {
    assert!(normalize_request(&args(json!([])), "s", "r", "t").is_err());
    let four = json!([
        { "id": "q1", "prompt": "1?", "options": [{ "id": "a", "title": "A" }] },
        { "id": "q2", "prompt": "2?", "options": [{ "id": "a", "title": "A" }] },
        { "id": "q3", "prompt": "3?", "options": [{ "id": "a", "title": "A" }] },
        { "id": "q4", "prompt": "4?", "options": [{ "id": "a", "title": "A" }] }
    ]);
    let err = normalize_request(&args(four), "s", "r", "t").unwrap_err();
    assert!(err.contains("1—3"));
}

#[test]
fn rejects_duplicate_ids_unknown_mode_and_empty_options() {
    let dup = json!([
        { "id": "q1", "prompt": "1?", "options": [{ "id": "a", "title": "A" }] },
        { "id": "q1", "prompt": "2?", "options": [{ "id": "a", "title": "A" }] }
    ]);
    assert!(
        normalize_request(&args(dup), "s", "r", "t")
            .unwrap_err()
            .contains("重复")
    );

    let bad_mode =
        json!([{ "id": "q1", "prompt": "1?", "selection_mode": "ranked", "options": options() }]);
    assert!(
        normalize_request(&args(bad_mode), "s", "r", "t")
            .unwrap_err()
            .contains("selection_mode")
    );

    let empty = json!([{ "id": "q1", "prompt": "1?", "options": [] }]);
    assert!(
        normalize_request(&args(empty), "s", "r", "t")
            .unwrap_err()
            .contains("候选方案")
    );

    let bad_id = json!([{ "id": "a b", "prompt": "1?", "options": options() }]);
    assert!(
        normalize_request(&args(bad_id), "s", "r", "t")
            .unwrap_err()
            .contains("不合法")
    );

    let bad_stage = json!({ "topic": "x", "stage": "unknown", "questions": single_question("single", true, true) });
    assert!(
        normalize_request(&bad_stage, "s", "r", "t")
            .unwrap_err()
            .contains("stage")
    );
}

#[test]
fn recommended_unknown_option_is_dropped_not_trusted() {
    let raw = json!([{
        "id": "q1",
        "prompt": "1?",
        "options": [{ "id": "a", "title": "A" }],
        "recommended": ["a", "ghost"]
    }]);
    let req = normalize_request(&args(raw), "s", "r", "t").unwrap();
    assert_eq!(req.questions[0].recommended, vec!["a"]);
}

#[test]
fn required_answer_must_select_or_explain() {
    let req =
        normalize_request(&args(single_question("single", true, true)), "s", "r", "t").unwrap();
    let err = validate_answers(&req, &[], "").unwrap_err();
    assert!(err.contains("需要选择"));

    // 仅填写补充也可通过(开放表达)
    let (answers, note) = validate_answers(
        &req,
        &[DecisionAnswer {
            question_id: "stack".into(),
            selected: vec![],
            custom: "用现有项目栈".into(),
        }],
        "",
    )
    .unwrap();
    assert_eq!(answers[0].custom, "用现有项目栈");
    assert!(note.is_empty());
}

#[test]
fn optional_question_can_be_left_empty_but_not_fake_selected() {
    let req =
        normalize_request(&args(single_question("single", false, true)), "s", "r", "t").unwrap();
    let (answers, _) = validate_answers(&req, &[], "").unwrap();
    assert!(answers[0].selected.is_empty());
    assert!(answers[0].custom.is_empty());
}

#[test]
fn rejects_unknown_option_unknown_question_and_multi_on_single() {
    let req =
        normalize_request(&args(single_question("single", true, true)), "s", "r", "t").unwrap();
    let unknown_opt = validate_answers(
        &req,
        &[DecisionAnswer {
            question_id: "stack".into(),
            selected: vec!["go".into()],
            custom: String::new(),
        }],
        "",
    )
    .unwrap_err();
    assert!(unknown_opt.contains("未知选项"));

    let unknown_q = validate_answers(
        &req,
        &[DecisionAnswer {
            question_id: "ghost".into(),
            selected: vec![],
            custom: String::new(),
        }],
        "",
    )
    .unwrap_err();
    assert!(unknown_q.contains("未知问题"));

    let multi = validate_answers(
        &req,
        &[DecisionAnswer {
            question_id: "stack".into(),
            selected: vec!["rust".into(), "ts".into()],
            custom: String::new(),
        }],
        "",
    )
    .unwrap_err();
    assert!(multi.contains("单选"));
}

#[test]
fn open_mode_accepts_text_and_rejects_selection() {
    let raw = json!([{ "id": "q1", "prompt": "还有什么要求?", "selection_mode": "open" }]);
    let req = normalize_request(&args(raw), "s", "r", "t").unwrap();
    let (answers, _) = validate_answers(
        &req,
        &[DecisionAnswer {
            question_id: "q1".into(),
            selected: vec![],
            custom: "控制在 2000 字".into(),
        }],
        "面向初学者",
    )
    .unwrap();
    assert_eq!(answers[0].custom, "控制在 2000 字");

    let bad = validate_answers(
        &req,
        &[DecisionAnswer {
            question_id: "q1".into(),
            selected: vec!["a".into()],
            custom: String::new(),
        }],
        "",
    )
    .unwrap_err();
    assert!(bad.contains("开放回答"));
}

#[test]
fn rejects_overlong_custom_and_custom_when_disallowed() {
    let req =
        normalize_request(&args(single_question("single", true, false)), "s", "r", "t").unwrap();
    let disallowed = validate_answers(
        &req,
        &[DecisionAnswer {
            question_id: "stack".into(),
            selected: vec!["rust".into()],
            custom: "补充".into(),
        }],
        "",
    )
    .unwrap_err();
    assert!(disallowed.contains("不接受自定义补充"));

    let long = "x".repeat(4001);
    let req2 =
        normalize_request(&args(single_question("single", true, true)), "s", "r", "t").unwrap();
    assert!(
        validate_answers(
            &req2,
            &[DecisionAnswer {
                question_id: "stack".into(),
                selected: vec!["rust".into()],
                custom: long,
            }],
            "",
        )
        .is_err()
    );
}

#[test]
fn summary_distinguishes_user_choice_from_auto_assumption() {
    let req =
        normalize_request(&args(single_question("single", true, true)), "s", "r", "t").unwrap();
    let answers = vec![DecisionAnswer {
        question_id: "stack".into(),
        selected: vec!["rust".into()],
        custom: "只做后端".into(),
    }];
    let user = summary_text(&req, "user", &answers, "整体从简");
    assert!(user.contains("按你的决策"));
    assert!(user.contains("Rust(补充:只做后端)"));
    assert!(user.contains("整体从简"));

    let auto = summary_text(&req, "auto_decide", &[], "");
    assert!(auto.contains("自动决策"));
    assert!(auto.contains("不是用户选择"));
    // 自动决策不能把「模型自行选择」写成「由你决定」
    assert!(auto.contains("由模型选择"));
    assert!(!auto.contains("由你决定"));

    let cancelled = summary_text(&req, "cancelled", &[], "");
    assert!(cancelled.contains("取消"));
}

#[test]
fn explicit_auto_phrases_are_recognized() {
    for text in [
        "这次别问我,直接做",
        "技术栈由你决定",
        "你自己决定就行",
        "这个会话不用询问决策",
        "You decide the stack, don't ask me",
    ] {
        assert!(explicit_auto_hint(text), "应识别:{text}");
    }
    for text in ["请给出三个方案", "按最佳实践实现", "这个选择让我来"] {
        assert!(!explicit_auto_hint(text), "不应误判:{text}");
    }
}

mod store_tests {
    use super::*;
    use crate::decision::{
        DecisionMode, DecisionRequest, DecisionResolution, DecisionStore, normalize_request,
        sample_request,
    };

    fn request() -> DecisionRequest {
        let raw = json!([{ "id": "q1", "prompt": "1?", "options": [{ "id": "a", "title": "A" }] }]);
        normalize_request(&args(raw), "s-1", "r-1", "t-1").unwrap()
    }

    fn resolution() -> DecisionResolution {
        DecisionResolution {
            resolution: "user".into(),
            answers: vec![],
            note: String::new(),
            summary: "ok".into(),
            resolved: "2026-01-01T00:00:00+08:00".into(),
        }
    }

    #[tokio::test]
    async fn register_then_resolve_once() {
        let store = DecisionStore::default();
        let req = request();
        let id = req.decision_id.clone();
        let mut rx = store.register(req);
        assert_eq!(store.pending_for("s-1", None).len(), 1);
        assert!(store.resolve(&id, resolution()));
        // 二次 resolve 必须失败(幂等)
        assert!(!store.resolve(&id, resolution()));
        let got = rx.try_recv().expect("应收到解决结果");
        assert_eq!(got.resolution, "user");
        assert!(store.pending_for("s-1", None).is_empty());
    }

    #[tokio::test]
    async fn pending_is_isolated_per_session() {
        let store = DecisionStore::default();
        let req = request();
        let _rx = store.register(req);
        assert_eq!(store.pending_for("s-1", None).len(), 1);
        assert!(store.pending_for("s-2", None).is_empty());
    }

    #[tokio::test]
    async fn pending_is_isolated_per_branch() {
        let store = DecisionStore::default();
        let mut req = request();
        req.branch_id = "b1".into();
        let _rx = store.register(req);
        assert_eq!(store.pending_for("s-1", Some("b1")).len(), 1);
        assert!(store.pending_for("s-1", Some("b2")).is_empty());
    }

    #[test]
    fn run_mode_is_task_scoped() {
        let store = DecisionStore::default();
        assert_eq!(store.run_mode("r-1"), None);
        store.mark_run_auto("r-1");
        assert_eq!(store.run_mode("r-1"), Some(DecisionMode::Auto));
        store.clear_run("r-1");
        assert_eq!(store.run_mode("r-1"), None);
    }

    #[test]
    fn sample_request_shape() {
        let req = sample_request(vec![]);
        assert_eq!(req.session_id, "s-1");
    }
}
