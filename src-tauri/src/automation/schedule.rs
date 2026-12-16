//! 到点判定、错过补跑与指数退避(纯函数,便于注入时钟测试)。

use chrono::{DateTime, FixedOffset};

use super::cron;

/// 判定「这是正常到点还是启动后的错过补跑」的容差。
pub const CATCHUP_GRACE_SECS: i64 = 90;
/// 失败重试退避上限:1 小时。
pub const MAX_BACKOFF_MS: u64 = 3_600_000;

/// 调度判定结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    /// 尚未计算过下次时间:只写回,不执行。
    Init(String),
    /// 到点执行;`trigger` = schedule / catchup。
    Due {
        trigger: &'static str,
        scheduled_at: String,
        next_run_at: String,
    },
    /// 未启用、已暂停、非定时计划或未到点。
    Skip,
}

/// 根据计划配置与当前时刻给出调度判定。
///
/// `next_run_at` 为上次写回的 RFC3339 时间;缺失/非法时视为首次初始化。
pub fn decide(
    kind: &str,
    enabled: bool,
    paused: bool,
    schedule: &str,
    timezone: &str,
    next_run_at: Option<&str>,
    now: DateTime<FixedOffset>,
) -> Result<Decision, String> {
    if kind != "schedule" || !enabled || paused {
        return Ok(Decision::Skip);
    }
    // cron 按配置时区的墙钟解释(固定偏移,不依赖时区数据库)
    let now = now.with_timezone(&cron::parse_offset(timezone)?);
    let spec = cron::parse(schedule)?;
    let next = spec
        .next_after(&now)
        .ok_or_else(|| "cron 在 366 天内没有可执行时间".to_string())?;
    let next_str = next.to_rfc3339();
    let Some(raw) = next_run_at.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(Decision::Init(next_str));
    };
    let Ok(planned) = DateTime::parse_from_rfc3339(raw) else {
        return Ok(Decision::Init(next_str));
    };
    if planned > now {
        return Ok(Decision::Skip);
    }
    let late = (now - planned).num_seconds();
    let trigger = if late > CATCHUP_GRACE_SECS {
        "catchup"
    } else {
        "schedule"
    };
    Ok(Decision::Due {
        trigger,
        scheduled_at: planned.to_rfc3339(),
        next_run_at: next_str,
    })
}

/// 第 `attempt` 次失败后的等待时间(0 = 首次失败),2 倍递增并封顶。
pub fn backoff_ms(attempt: u32, base_ms: u64) -> u64 {
    let base = base_ms.max(1_000);
    let factor = 1u64.checked_shl(attempt.min(20)).unwrap_or(u64::MAX);
    base.saturating_mul(factor).min(MAX_BACKOFF_MS)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn tz() -> FixedOffset {
        FixedOffset::east_opt(8 * 3600).unwrap()
    }

    fn at(h: u32, m: u32) -> DateTime<FixedOffset> {
        tz().with_ymd_and_hms(2026, 12, 9, h, m, 0).unwrap()
    }

    #[test]
    fn first_seen_initializes_next_run_only() {
        let d = decide(
            "schedule",
            true,
            false,
            "0 9 * * *",
            "+08:00",
            None,
            at(8, 0),
        )
        .unwrap();
        match d {
            Decision::Init(next) => assert!(next.contains("T09:00:00")),
            other => panic!("期望 Init,得到 {other:?}"),
        }
    }

    #[test]
    fn due_now_and_missed_catchup() {
        let planned = at(9, 0).to_rfc3339();
        let due = decide(
            "schedule",
            true,
            false,
            "0 9 * * *",
            "+08:00",
            Some(&planned),
            at(9, 0),
        )
        .unwrap();
        assert!(matches!(
            due,
            Decision::Due {
                trigger: "schedule",
                ..
            }
        ));

        let missed = decide(
            "schedule",
            true,
            false,
            "0 9 * * *",
            "+08:00",
            Some(&planned),
            at(15, 30),
        )
        .unwrap();
        match missed {
            Decision::Due { trigger, .. } => assert_eq!(trigger, "catchup"),
            other => panic!("期望补跑,得到 {other:?}"),
        }
    }

    #[test]
    fn disabled_paused_file_and_future_are_skipped() {
        let planned = at(9, 0).to_rfc3339();
        let base = at(9, 0);
        assert_eq!(
            decide(
                "schedule",
                false,
                false,
                "0 9 * * *",
                "local",
                Some(&planned),
                base
            )
            .unwrap(),
            Decision::Skip
        );
        assert_eq!(
            decide(
                "schedule",
                true,
                true,
                "0 9 * * *",
                "local",
                Some(&planned),
                base
            )
            .unwrap(),
            Decision::Skip
        );
        assert_eq!(
            decide(
                "file",
                true,
                false,
                "0 9 * * *",
                "local",
                Some(&planned),
                base
            )
            .unwrap(),
            Decision::Skip
        );
        let future = at(10, 0).to_rfc3339();
        assert_eq!(
            decide(
                "schedule",
                true,
                false,
                "0 9 * * *",
                "local",
                Some(&future),
                base
            )
            .unwrap(),
            Decision::Skip
        );
    }

    #[test]
    fn timezone_and_bad_cron_are_reported() {
        let d = decide(
            "schedule",
            true,
            false,
            "0 9 * * *",
            "+25:00",
            None,
            at(8, 0),
        );
        assert!(d.is_err());
        assert!(decide("schedule", true, false, "bad", "local", None, at(8, 0)).is_err());
    }

    #[test]
    fn exponential_backoff_is_capped() {
        assert_eq!(backoff_ms(0, 30_000), 30_000);
        assert_eq!(backoff_ms(1, 30_000), 60_000);
        assert_eq!(backoff_ms(2, 30_000), 120_000);
        assert_eq!(backoff_ms(20, 30_000), MAX_BACKOFF_MS);
        assert_eq!(backoff_ms(3, 10), 8_000); // 下限 1s
    }
}
