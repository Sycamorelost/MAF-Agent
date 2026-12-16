//! 本地 5 段 cron 解析与下一次触发时间计算(不联网、无外部依赖)。
//!
//! 支持 `分 时 日 月 周`;字段语法:`*` / `n` / `a-b` / `*/n` / `a-b/n` / `a,b,c`。
//! 周字段 0 与 7 均表示周日。日期与星期同时受限时按「或」匹配(与常见 cron 一致)。
//! 时区用固定偏移(`+08:00` / `UTC` / `local`)表示,避免引入时区数据库。

use std::collections::BTreeSet;

use chrono::{DateTime, Datelike, FixedOffset, Timelike};

/// 解析后的 cron 表达式。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CronSpec {
    minutes: Vec<u32>,
    hours: Vec<u32>,
    days: Vec<u32>,
    months: Vec<u32>,
    weekdays: Vec<u32>,
    dom_any: bool,
    dow_any: bool,
}

fn parse_field(spec: &str, min: u32, max: u32, name: &str) -> Result<(Vec<u32>, bool), String> {
    let any = spec.trim() == "*";
    let mut out = BTreeSet::new();
    for part in spec.split(',') {
        let part = part.trim();
        if part.is_empty() {
            return Err(format!("{name} 字段含空项"));
        }
        let (range, step) = match part.split_once('/') {
            Some((r, s)) => {
                let step: u32 = s.parse().map_err(|_| format!("{name} 步长非法:{s}"))?;
                if step == 0 {
                    return Err(format!("{name} 步长不能为 0"));
                }
                (r, Some(step))
            }
            None => (part, None),
        };
        let (lo, hi) = if range == "*" {
            (min, max)
        } else if let Some((a, b)) = range.split_once('-') {
            (
                a.parse::<u32>()
                    .map_err(|_| format!("{name} 起点非法:{a}"))?,
                b.parse::<u32>()
                    .map_err(|_| format!("{name} 终点非法:{b}"))?,
            )
        } else {
            let v: u32 = range
                .parse()
                .map_err(|_| format!("{name} 取值非法:{range}"))?;
            // `5/15` 表示从 5 开始按步长到上界
            if step.is_some() { (v, max) } else { (v, v) }
        };
        if lo < min || hi > max || lo > hi {
            return Err(format!("{name} 超出范围 {min}-{max}:{part}"));
        }
        let step = step.unwrap_or(1);
        let mut v = lo;
        while v <= hi {
            out.insert(v);
            v += step;
        }
    }
    if out.is_empty() {
        return Err(format!("{name} 字段没有有效取值"));
    }
    Ok((out.into_iter().collect(), any))
}

/// 解析 5 段 cron 表达式;非法输入返回可读原因。
pub fn parse(expr: &str) -> Result<CronSpec, String> {
    let fields: Vec<&str> = expr.split_whitespace().collect();
    if fields.len() != 5 {
        return Err(format!(
            "cron 需要 5 段(分 时 日 月 周),收到 {} 段",
            fields.len()
        ));
    }
    let (minutes, _) = parse_field(fields[0], 0, 59, "分钟")?;
    let (hours, _) = parse_field(fields[1], 0, 23, "小时")?;
    let (days, dom_any) = parse_field(fields[2], 1, 31, "日期")?;
    let (months, _) = parse_field(fields[3], 1, 12, "月份")?;
    let (raw_weekdays, dow_any) = parse_field(fields[4], 0, 7, "星期")?;
    let weekdays: Vec<u32> = raw_weekdays.iter().map(|d| d % 7).collect();
    Ok(CronSpec {
        minutes,
        hours,
        days,
        months,
        weekdays,
        dom_any,
        dow_any,
    })
}

impl CronSpec {
    /// 给定时刻是否命中(秒忽略)。
    pub fn matches(&self, dt: &DateTime<FixedOffset>) -> bool {
        if !self.minutes.contains(&dt.minute())
            || !self.hours.contains(&dt.hour())
            || !self.months.contains(&dt.month())
        {
            return false;
        }
        let dom = self.days.contains(&dt.day());
        let dow = self.weekdays.contains(&dt.weekday().num_days_from_sunday());
        match (self.dom_any, self.dow_any) {
            (true, true) => true,
            (false, true) => dom,
            (true, false) => dow,
            // 两者都受限:任一命中即可(常见 cron 语义)
            (false, false) => dom || dow,
        }
    }

    /// 严格晚于 `after` 的下一次触发时间(最多向后找 366 天)。
    pub fn next_after(&self, after: &DateTime<FixedOffset>) -> Option<DateTime<FixedOffset>> {
        let mut ts = (after.timestamp() / 60 + 1) * 60;
        for _ in 0..=527_040u32 {
            let dt = DateTime::from_timestamp(ts, 0)?
                .with_timezone(after.offset())
                .with_second(0)?;
            if self.matches(&dt) {
                return Some(dt);
            }
            ts += 60;
        }
        None
    }
}

/// 解析时区:`local`(本机当前偏移)、`UTC`、`+08:00`、`-05:30`、`UTC+8`。
pub fn parse_offset(tz: &str) -> Result<FixedOffset, String> {
    let raw = tz.trim();
    if raw.is_empty() || raw.eq_ignore_ascii_case("local") {
        return Ok(*chrono::Local::now().offset());
    }
    let up = raw.to_ascii_uppercase();
    let rest = up
        .strip_prefix("UTC")
        .or_else(|| up.strip_prefix("GMT"))
        .unwrap_or(&up)
        .trim();
    if rest.is_empty() {
        return FixedOffset::east_opt(0).ok_or_else(|| "时区非法".to_string());
    }
    let (sign, body) = match rest.as_bytes()[0] {
        b'+' => (1, &rest[1..]),
        b'-' => (-1, &rest[1..]),
        _ => return Err(format!("时区格式非法:{raw}(示例:+08:00 / UTC / local)")),
    };
    let body = body.trim();
    let (h, m) = match body.split_once(':') {
        Some((h, m)) => (
            h.parse::<i32>()
                .map_err(|_| format!("时区小时非法:{raw}"))?,
            m.parse::<i32>()
                .map_err(|_| format!("时区分钟非法:{raw}"))?,
        ),
        None => (
            body.parse::<i32>()
                .map_err(|_| format!("时区小时非法:{raw}"))?,
            0,
        ),
    };
    if !(0..=23).contains(&h) || !(0..=59).contains(&m) {
        return Err(format!("时区超出范围:{raw}"));
    }
    FixedOffset::east_opt(sign * (h * 3600 + m * 60)).ok_or_else(|| format!("时区超出范围:{raw}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn at(h: u32, m: u32) -> DateTime<FixedOffset> {
        FixedOffset::east_opt(8 * 3600)
            .unwrap()
            .with_ymd_and_hms(2026, 12, 9, h, m, 0)
            .unwrap()
    }

    #[test]
    fn daily_next_occurrence_same_day() {
        let spec = parse("0 9 * * *").unwrap();
        let next = spec.next_after(&at(8, 30)).unwrap();
        assert_eq!((next.hour(), next.minute()), (9, 0));
        assert_eq!(next.day(), 9);
    }

    #[test]
    fn step_and_list_fields() {
        let spec = parse("*/15 9-10 * * *").unwrap();
        assert_eq!(spec.next_after(&at(9, 1)).unwrap().minute(), 15);
        let spec = parse("5,35 * * * *").unwrap();
        assert_eq!(spec.next_after(&at(9, 10)).unwrap().minute(), 35);
    }

    #[test]
    fn weekday_or_day_of_month_and_sunday_alias() {
        // 2026-12-09 是周三;周一 0 点应落到 12-14
        let spec = parse("0 0 * * 1").unwrap();
        let next = spec.next_after(&at(12, 0)).unwrap();
        assert_eq!((next.month(), next.day()), (12, 14));
        // 7 与 0 都表示周日
        let sun = parse("0 0 * * 7").unwrap();
        let next = sun.next_after(&at(12, 0)).unwrap();
        assert_eq!(next.weekday(), chrono::Weekday::Sun);
        // 日与周同时受限:任一命中
        let either = parse("0 0 20 * 1").unwrap();
        let next = either.next_after(&at(12, 0)).unwrap();
        assert_eq!(next.day(), 14);
    }

    #[test]
    fn timezone_changes_wall_clock_anchor() {
        let spec = parse("0 9 * * *").unwrap();
        let utc = FixedOffset::east_opt(0).unwrap();
        let base = utc.with_ymd_and_hms(2026, 12, 9, 0, 0, 0).unwrap();
        let next = spec.next_after(&base).unwrap();
        assert_eq!(next.timestamp(), base.timestamp() + 9 * 3600);
        assert_eq!(parse_offset("+08:00").unwrap().local_minus_utc(), 8 * 3600);
        assert_eq!(parse_offset("UTC").unwrap().local_minus_utc(), 0);
        assert_eq!(
            parse_offset("GMT-05:30").unwrap().local_minus_utc(),
            -5 * 3600 - 1800
        );
    }

    #[test]
    fn invalid_expressions_are_rejected() {
        assert!(parse("* * * *").is_err());
        assert!(parse("60 * * * *").is_err());
        assert!(parse("* 24 * * *").is_err());
        assert!(parse("*/0 * * * *").is_err());
        assert!(parse("a * * * *").is_err());
        assert!(parse("* * 0 * *").is_err());
        assert!(parse_offset("8").is_err());
        assert!(parse_offset("+25:00").is_err());
    }
}
