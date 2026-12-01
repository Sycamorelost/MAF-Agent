//! 最终答复前的补轮:保留 assistant 正文/思考,再注入一条 system 指令。

use crate::provider::{ChatMessage, ChatRequest};

pub(super) fn inject(
    req: &mut ChatRequest,
    assistant_text: &mut String,
    reasoning_text: &mut String,
    instruction: String,
) {
    req.messages.push(ChatMessage {
        role: "assistant".into(),
        content: std::mem::take(assistant_text),
        reasoning_content: if reasoning_text.is_empty() {
            None
        } else {
            Some(std::mem::take(reasoning_text))
        },
        ..Default::default()
    });
    req.messages.push(ChatMessage {
        role: "system".into(),
        content: instruction,
        ..Default::default()
    });
}
