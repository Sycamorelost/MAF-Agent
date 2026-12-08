use super::*;
use crate::db::schema;
use crate::decision::DecisionQuestion;

fn mem() -> Connection {
    let c = Connection::open_in_memory().unwrap();
    schema::migrate(&c).unwrap();
    c
}

fn request() -> DecisionRequest {
    DecisionRequest {
        decision_id: "d-1".into(),
        session_id: "s-1".into(),
        branch_id: "main".into(),
        run_id: "r-1".into(),
        tool_call_id: "t-1".into(),
        topic: "技术方案".into(),
        stage: "planning".into(),
        source: "model".into(),
        questions: vec![DecisionQuestion {
            id: "stack".into(),
            prompt: "技术栈?".into(),
            context: None,
            required: true,
            selection_mode: "single".into(),
            allow_custom: true,
            options: vec![crate::decision::DecisionOption {
                id: "rust".into(),
                title: "Rust".into(),
                description: None,
            }],
            recommended: vec!["rust".into()],
            recommended_reason: None,
        }],
        created: "2026-01-01T00:00:00+08:00".into(),
    }
}

fn resolution() -> DecisionResolution {
    DecisionResolution {
        resolution: "user".into(),
        answers: vec![DecisionAnswer {
            question_id: "stack".into(),
            selected: vec!["rust".into()],
            custom: "只写后端".into(),
        }],
        note: "整体从简".into(),
        summary: "已按你的决策继续".into(),
        resolved: "2026-01-01T00:01:00+08:00".into(),
    }
}

#[test]
fn pending_roundtrip_and_resolve_once() {
    let conn = mem();
    let req = request();
    insert_pending(&conn, &req).unwrap();
    // 重复写入不覆盖
    insert_pending(&conn, &req).unwrap();
    assert_eq!(pending_for(&conn, "s-1", None).unwrap().len(), 1);
    assert!(pending_for(&conn, "s-2", None).unwrap().is_empty());

    assert!(resolve(&conn, "d-1", &resolution(), "resolved").unwrap());
    // 二次解决返回 false(幂等)
    assert!(!resolve(&conn, "d-1", &resolution(), "resolved").unwrap());
    assert!(pending_for(&conn, "s-1", None).unwrap().is_empty());

    let rec = get(&conn, "d-1").unwrap().unwrap();
    assert_eq!(rec.status, "resolved");
    assert_eq!(rec.resolution, "user");
    assert_eq!(rec.branch_id, "main");
    assert_eq!(rec.answers.len(), 1);
    assert_eq!(rec.note, "整体从简");
    assert_eq!(rec.questions[0].options[0].id, "rust");
    let recent = recent(&conn, "s-1", 5, None).unwrap();
    assert_eq!(recent.len(), 1);
}

#[test]
fn branch_scope_isolates_cards_and_summaries() {
    let conn = mem();
    let mut a = request();
    a.branch_id = "b1".into();
    insert_pending(&conn, &a).unwrap();
    let mut b = request();
    b.decision_id = "d-2".into();
    b.branch_id = "b2".into();
    insert_pending(&conn, &b).unwrap();

    // 分支内只看到自己的卡
    let p1 = pending_for(&conn, "s-1", Some("b1")).unwrap();
    assert_eq!(p1.len(), 1);
    assert_eq!(p1[0].decision_id, "d-1");
    assert_eq!(pending_for(&conn, "s-1", Some("b2")).unwrap().len(), 1);
    // 不传分支 = 会话全量(清理/管理场景)
    assert_eq!(pending_for(&conn, "s-1", None).unwrap().len(), 2);

    // 新卡只取代同分支的旧卡,另一分支不受影响
    assert_eq!(
        cancel_stale_pending(&conn, "s-1", "b1", "d-new").unwrap(),
        1
    );
    assert_eq!(pending_for(&conn, "s-1", Some("b2")).unwrap().len(), 1);

    resolve(&conn, "d-2", &resolution(), "resolved").unwrap();
    // 摘要同样按分支隔离:cancelled 的旧卡留在 b1,d-2 只出现在 b2
    let r1 = recent(&conn, "s-1", 5, Some("b1")).unwrap();
    assert_eq!(r1.len(), 1);
    assert_eq!(r1[0].decision_id, "d-1");
    let r2 = recent(&conn, "s-1", 5, Some("b2")).unwrap();
    assert_eq!(r2.len(), 1);
    assert_eq!(r2[0].decision_id, "d-2");
}

#[test]
fn cancel_pending_marks_cancelled() {
    let conn = mem();
    insert_pending(&conn, &request()).unwrap();
    assert_eq!(cancel_pending_for(&conn, "s-1").unwrap(), 1);
    let rec = get(&conn, "d-1").unwrap().unwrap();
    assert_eq!(rec.status, "cancelled");
    assert!(
        recent(&conn, "s-1", 5, None).unwrap()[0]
            .summary
            .contains("取消")
    );
}

#[test]
fn stale_pending_is_superseded_but_kept_one_stays() {
    let conn = mem();
    let mut a = request();
    insert_pending(&conn, &a).unwrap();
    a.decision_id = "d-2".into();
    insert_pending(&conn, &a).unwrap();
    // 新请求 d-2 出现后,只有 d-2 保持 pending
    assert_eq!(
        cancel_stale_pending(&conn, "s-1", "main", "d-2").unwrap(),
        1
    );
    let pending = pending_for(&conn, "s-1", Some("main")).unwrap();
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].decision_id, "d-2");
    let old = get(&conn, "d-1").unwrap().unwrap();
    assert_eq!(old.status, "cancelled");
}
