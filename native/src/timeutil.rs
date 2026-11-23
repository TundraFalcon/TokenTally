//! 时间工具：本地日期/时间格式化、ISO8601 解析、日期加减。
//!
//! 口径与 Python 版一致：日期一律按**本地时区**换算（日志时间戳是 UTC）。

use std::time::{SystemTime, UNIX_EPOCH};

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct SystemTimeW {
    year: u16,
    month: u16,
    day_of_week: u16,
    day: u16,
    hour: u16,
    minute: u16,
    second: u16,
    milliseconds: u16,
}

extern "system" {
    fn SystemTimeToTzSpecificLocalTime(
        tz: *const core::ffi::c_void,
        utc: *const SystemTimeW,
        local: *mut SystemTimeW,
    ) -> i32;
}

/// Howard Hinnant 的 civil_from_days：1970-01-01 起的天数 → 年月日。
pub fn civil_from_days(z: i64) -> (i32, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    ((if m <= 2 { y + 1 } else { y }) as i32, m, d)
}

/// 年月日 → 1970-01-01 起的天数。
pub fn days_from_civil(y: i32, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y } as i64;
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as u64;
    let mp = if m > 2 { m - 3 } else { m + 9 } as u64;
    let doy = (153 * mp + 2) / 5 + d as u64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe as i64 - 719_468
}

fn utc_system_time(secs: f64) -> SystemTimeW {
    let whole = secs.floor() as i64;
    let days = whole.div_euclid(86_400);
    let rem = whole.rem_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    SystemTimeW {
        year: y as u16,
        month: m as u16,
        day_of_week: 0,
        day: d as u16,
        hour: (rem / 3600) as u16,
        minute: ((rem % 3600) / 60) as u16,
        second: (rem % 60) as u16,
        milliseconds: ((secs.fract().abs()) * 1000.0) as u16,
    }
}

/// epoch 秒 → 本地时间 (年, 月, 日, 时, 分, 秒)。
pub fn local_parts(secs: f64) -> (i32, u32, u32, u32, u32, u32) {
    let utc = utc_system_time(secs);
    let mut local = SystemTimeW::default();
    let ok = unsafe { SystemTimeToTzSpecificLocalTime(core::ptr::null(), &utc, &mut local) } != 0;
    let v = if ok { local } else { utc };
    (
        v.year as i32,
        v.month as u32,
        v.day as u32,
        v.hour as u32,
        v.minute as u32,
        v.second as u32,
    )
}

pub fn date_of(secs: f64) -> String {
    let (y, m, d, ..) = local_parts(secs);
    format!("{:04}-{:02}-{:02}", y, m, d)
}

pub fn hms_of(secs: f64) -> String {
    let (_, _, _, h, mi, s) = local_parts(secs);
    format!("{:02}:{:02}:{:02}", h, mi, s)
}

pub fn now() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

/// 本地今天 (年, 月, 日) 与星期（0=周一）。
pub fn today() -> (String, u32) {
    let (y, m, d, ..) = local_parts(now());
    let days = days_from_civil(y, m, d);
    // 1970-01-01 是周四；换算到「周一=0」
    let weekday = ((days + 3).rem_euclid(7)) as u32;
    (format!("{:04}-{:02}-{:02}", y, m, d), weekday)
}

pub fn add_days(date: &str, delta: i64) -> String {
    let (y, m, d) = parse_date(date);
    let (ny, nm, nd) = civil_from_days(days_from_civil(y, m, d) + delta);
    format!("{:04}-{:02}-{:02}", ny, nm, nd)
}

pub fn parse_date(s: &str) -> (i32, u32, u32) {
    let bytes = s.as_bytes();
    let get = |a: usize, b: usize| -> u32 {
        s.get(a..b)
            .and_then(|v| v.parse::<u32>().ok())
            .unwrap_or(1)
    };
    if bytes.len() < 10 {
        return (1970, 1, 1);
    }
    (get(0, 4) as i32, get(5, 7), get(8, 10))
}

pub fn month_start(date: &str) -> String {
    let (y, m, _) = parse_date(date);
    format!("{:04}-{:02}-01", y, m)
}

/// 解析 ISO8601（日志里形如 2026-11-22T18:43:50.123456Z 或带 +08:00）。
pub fn parse_iso(s: &str) -> Option<f64> {
    if s.len() < 19 {
        return None;
    }
    let y: i32 = s.get(0..4)?.parse().ok()?;
    let m: u32 = s.get(5..7)?.parse().ok()?;
    let d: u32 = s.get(8..10)?.parse().ok()?;
    let h: i64 = s.get(11..13)?.parse().ok()?;
    let mi: i64 = s.get(14..16)?.parse().ok()?;
    let sec: i64 = s.get(17..19)?.parse().ok()?;
    let rest = &s[19..];
    // 小数秒
    let mut frac = 0.0f64;
    let mut tail = rest;
    if let Some(stripped) = rest.strip_prefix('.') {
        let digits: String = stripped.chars().take_while(|c| c.is_ascii_digit()).collect();
        if !digits.is_empty() {
            frac = digits.parse::<f64>().ok()? / 10f64.powi(digits.len() as i32);
            tail = &stripped[digits.len()..];
        }
    }
    // 时区偏移
    let mut offset = 0i64;
    if tail.ends_with('Z') || tail.ends_with('z') {
        offset = 0;
    } else if tail.len() >= 6 {
        let sign = if tail.starts_with('-') { -1 } else { 1 };
        let oh: i64 = tail.get(1..3)?.parse().ok()?;
        let om: i64 = tail.get(4..6)?.parse().ok()?;
        offset = sign * (oh * 3600 + om * 60);
    }
    let days = days_from_civil(y, m, d);
    let secs = days * 86_400 + h * 3600 + mi * 60 + sec - offset;
    Some(secs as f64 + frac)
}

/// 本地日期字符串（"YYYY-MM-DD"）→ 该日 0 点的时间戳，用于范围过滤。
#[allow(dead_code)]
pub fn date_ge(a: &str, b: &str) -> bool {
    a >= b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn civil_roundtrip() {
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(days_from_civil(2026, 11, 23)), (2026, 11, 23));
    }

    #[test]
    fn iso_parse() {
        let a = parse_iso("1970-01-01T00:00:00Z").unwrap();
        assert!((a - 0.0).abs() < 0.001);
        let b = parse_iso("1970-01-01T08:00:00+08:00").unwrap();
        assert!((b - 0.0).abs() < 0.001);
        let c = parse_iso("2026-11-22T18:43:50.5Z").unwrap();
        assert!((c - 1_795_373_030.5).abs() < 0.01);
    }

    #[test]
    fn month_and_week() {
        assert_eq!(month_start("2026-11-23"), "2026-11-01");
        assert_eq!(add_days("2026-11-23", -22), "2026-11-01");
    }
}
