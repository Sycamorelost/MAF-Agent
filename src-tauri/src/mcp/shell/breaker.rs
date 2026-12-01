//! 同一命令连续超时熔断:避免模型对同一条挂死命令反复重试、白等超时。

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

/// 连续超时多少次后熔断。
const TRIP_THRESHOLD: u32 = 3;
/// 计数表上限:超过整体清空(键含命令行,数量可能很多,防泄漏)。
const MAX_KEYS: usize = 512;

fn table() -> &'static Mutex<HashMap<String, u32>> {
    static TABLE: OnceLock<Mutex<HashMap<String, u32>>> = OnceLock::new();
    TABLE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// key = `session_id` + `\x01` + 命令行。
pub fn key(session_id: Option<&str>, line: &str) -> String {
    format!("{}\u{1}{line}", session_id.unwrap_or("-"))
}

/// 记录一次超时,返回累计次数。
pub fn note_timeout(key: &str) -> u32 {
    let mut t = table().lock().unwrap_or_else(|e| e.into_inner());
    if t.len() > MAX_KEYS {
        t.clear();
    }
    let n = t.entry(key.to_string()).or_insert(0);
    *n += 1;
    *n
}

/// 命令成功结束 → 计数清零。
pub fn note_success(key: &str) {
    table()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .remove(key);
}

/// ≥3 次时返回提示文案(同时把计数清零,允许用户修正后重试)。
pub fn take_tripped(key: &str) -> Option<String> {
    let mut t = table().lock().unwrap_or_else(|e| e.into_inner());
    let n = t.get(key).copied().unwrap_or(0);
    if n < TRIP_THRESHOLD {
        return None;
    }
    t.remove(key);
    Some(format!(
        "同一命令已连续超时 {n} 次,已熔断,本次不再执行。\n\
         [提示] 该命令很可能在等待交互输入或属于常驻进程;请改用非交互参数、显式缩小范围\
         (如 `tail -n 200`、限定目录/文件),或更换方案,不要重复提交同一命令"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trips_after_three_consecutive_timeouts() {
        let k = key(Some("s1"), "npm run build");
        assert_eq!(note_timeout(&k), 1);
        assert_eq!(note_timeout(&k), 2);
        assert_eq!(note_timeout(&k), 3);
        let msg = take_tripped(&k).expect("连续 3 次超时后必须熔断");
        assert!(msg.contains('3'), "实际:{msg}");
        assert!(take_tripped(&k).is_none(), "熔断后计数必须归零");
        assert_eq!(note_timeout(&k), 1, "归零后重新从 1 开始计次");
        note_success(&k);
    }

    #[test]
    fn success_resets_counter() {
        let k = key(None, "git status");
        note_timeout(&k);
        note_timeout(&k);
        note_success(&k);
        assert_eq!(note_timeout(&k), 1);
        note_success(&k);
        assert!(take_tripped(&k).is_none(), "成功后必须重新计次");
    }

    #[test]
    fn keys_are_independent() {
        let ks: Vec<String> = (0..4).map(|i| key(Some("s"), &format!("cmd{i}"))).collect();
        for k in &ks[..3] {
            note_timeout(k);
            note_timeout(k);
            note_timeout(k);
        }
        assert!(take_tripped(&ks[3]).is_none(), "其它 key 不应被牵连");
        assert!(take_tripped(&ks[0]).is_some());
        for k in &ks[1..] {
            note_success(k);
        }
    }
}
