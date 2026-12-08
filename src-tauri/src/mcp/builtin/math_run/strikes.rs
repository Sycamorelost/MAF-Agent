//! 同一脚本的连续失败计数：3 次即拒绝，对应「最多自动修复 2 轮」。

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

fn strikes() -> &'static Mutex<HashMap<String, u8>> {
    static STRIKES: OnceLock<Mutex<HashMap<String, u8>>> = OnceLock::new();
    STRIKES.get_or_init(|| Mutex::new(HashMap::new()))
}

pub(super) fn strike_count(key: &str) -> u8 {
    strikes()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .get(key)
        .copied()
        .unwrap_or(0)
}

pub(super) fn note_failure(key: &str) {
    let mut map = strikes().lock().unwrap_or_else(|e| e.into_inner());
    let count = map.entry(key.to_string()).or_insert(0);
    *count = count.saturating_add(1).min(3);
}

pub(super) fn note_success(key: &str) {
    strikes()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .remove(key);
}
