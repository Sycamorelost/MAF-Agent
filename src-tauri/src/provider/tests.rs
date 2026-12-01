use super::{StreamChunk, SubagentEvent};

#[test]
fn subagent_chunk_uses_stable_snake_case_protocol() {
    let chunk = StreamChunk::Subagent {
        event: SubagentEvent {
            task_id: "a1".into(),
            parent_id: None,
            role: "explorer".into(),
            title: "定位".into(),
            status: "running".into(),
            depth: 1,
            current_action: Some("读取文件".into()),
            elapsed_ms: 42,
            receipt: None,
        },
    };
    let value = serde_json::to_value(chunk).unwrap();
    assert_eq!(value["type"], "subagent");
    assert_eq!(value["event"]["task_id"], "a1");
    assert_eq!(value["event"]["elapsed_ms"], 42);
    let decoded: StreamChunk = serde_json::from_value(value).unwrap();
    let StreamChunk::Subagent { event } = decoded else {
        panic!("子代理 chunk 必须可重放反序列化");
    };
    assert_eq!(event.current_action.as_deref(), Some("读取文件"));
}
