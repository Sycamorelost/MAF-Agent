//! 补充检索预算(P1-1):每轮对话最多 2 次「问题导向」的补检。
//!
//! 准备阶段已由系统按查询规划完成一次检索;模型在推理中若发现某个概念/选项缺证据,
//! 可以再发起有限的补充检索,但不能退化成「反复搜答案」。
//! 预算按会话记账,由 `mcp_collect_tools` 在每轮请求开始时重置。

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

/// 每轮允许的补充检索次数。
pub(crate) const SUPPLEMENT_LIMIT: u8 = 2;

static BUDGET: OnceLock<Mutex<HashMap<String, u8>>> = OnceLock::new();

fn budget() -> &'static Mutex<HashMap<String, u8>> {
    BUDGET.get_or_init(|| Mutex::new(HashMap::new()))
}

fn key(session_id: Option<&str>) -> Option<String> {
    session_id
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

/// 新一轮请求开始:恢复本会话的补检额度。
pub(crate) fn reset(session_id: Option<&str>) {
    let Some(key) = key(session_id) else {
        return;
    };
    if let Ok(mut map) = budget().lock() {
        map.insert(key, SUPPLEMENT_LIMIT);
    }
}

/// 申请一次补检:成功返回剩余次数;用尽(或拿不到锁)返回 None。
pub(crate) fn try_consume(session_id: Option<&str>) -> Option<u8> {
    let key = key(session_id)?;
    let mut map = budget().lock().ok()?;
    let left = map.entry(key).or_insert(SUPPLEMENT_LIMIT);
    if *left == 0 {
        return None;
    }
    *left -= 1;
    Some(*left)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn budget_is_two_per_round_and_resets() {
        let sid = Some("budget-test-session");
        reset(sid);
        assert_eq!(try_consume(sid), Some(1));
        assert_eq!(try_consume(sid), Some(0));
        assert_eq!(try_consume(sid), None);
        reset(sid);
        assert_eq!(try_consume(sid), Some(1));
    }

    #[test]
    fn sessions_are_isolated_and_missing_session_is_rejected() {
        reset(Some("budget-a"));
        reset(Some("budget-b"));
        assert_eq!(try_consume(Some("budget-a")), Some(1));
        assert_eq!(try_consume(Some("budget-b")), Some(1));
        assert_eq!(try_consume(None), None);
        assert_eq!(try_consume(Some("  ")), None);
    }

    proptest! {
        /// 任意会话 id:连续申请必然恰好耗尽 SUPPLEMENT_LIMIT 次,剩余次数严格递减。
        #[test]
        fn budget_monotonic_and_bounded(chars in prop::collection::vec(prop::char::range('a', 'z'), 1..10)) {
            // 两条 proptest 共用全局预算表,前缀必须隔离,否则并发下会互相 reset 造成假失败
            let id = format!("prop-mono-{}", chars.into_iter().collect::<String>());
            reset(Some(&id));
            let mut seen: Vec<u8> = Vec::new();
            while let Some(left) = try_consume(Some(&id)) {
                seen.push(left);
                prop_assert!(seen.len() <= 16, "预算恢复异常,次数不收敛");
            }
            prop_assert_eq!(seen.len(), SUPPLEMENT_LIMIT as usize);
            prop_assert!(seen.windows(2).all(|w| w[1] < w[0]));
        }

        /// 任意会话 id:reset 之后额度必须完全恢复。
        #[test]
        fn reset_restores_budget(chars in prop::collection::vec(prop::char::range('a', 'z'), 1..10)) {
            let id = format!("prop-reset-{}", chars.into_iter().collect::<String>());
            reset(Some(&id));
            for _ in 0..SUPPLEMENT_LIMIT {
                let _ = try_consume(Some(&id));
            }
            prop_assert_eq!(try_consume(Some(&id)), None);
            reset(Some(&id));
            prop_assert_eq!(try_consume(Some(&id)), Some(SUPPLEMENT_LIMIT - 1));
        }

        /// 全空白的会话 id 一律视为缺失,不能凭空占用预算。
        #[test]
        fn blank_session_is_rejected(n in 1usize..6) {
            let blank = " ".repeat(n);
            prop_assert_eq!(try_consume(Some(&blank)), None);
            prop_assert_eq!(try_consume(Some(&format!("\t{blank}\n"))), None);
        }
    }
}
