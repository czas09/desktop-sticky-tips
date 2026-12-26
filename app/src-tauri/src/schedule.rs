use chrono::{Datelike, Duration, NaiveDate};
use serde::{Deserialize, Serialize};

/// 与前端 `TodoRepeatRule` 一一对应的统一周期规则。
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TodoRepeatRule {
    pub freq: String,
    #[serde(default = "default_ignore")]
    pub holiday: String,
    #[serde(default)]
    pub week_days: Vec<u8>,
    #[serde(default)]
    pub month_days: Vec<u8>,
    #[serde(default)]
    pub month_end: bool,
    #[serde(default = "default_last")]
    pub short_month: String,
    #[serde(default)]
    pub year_day: String,
    #[serde(default = "default_monthly")]
    pub lunar_mode: String,
    #[serde(default = "default_one")]
    pub lunar_month: u8,
    #[serde(default)]
    pub lunar_days: Vec<u8>,
    #[serde(default = "default_one")]
    pub lunar_day: u8,
    #[serde(default)]
    pub lunar_end: bool,
    #[serde(default = "default_last")]
    pub lunar_short_month: String,
    #[serde(default = "default_main")]
    pub leap_policy: String,
}

fn default_ignore() -> String {
    "ignore".into()
}
fn default_last() -> String {
    "last".into()
}
fn default_monthly() -> String {
    "monthly".into()
}
fn default_main() -> String {
    "main".into()
}
fn default_one() -> u8 {
    1
}

/// 中国国务院法定节假日放假与调休补班表（2025–2027），与前端保持一致。
pub fn holiday_kind(date: NaiveDate) -> Option<&'static str> {
    let key = (date.year(), date.month(), date.day());
    match key {
        // 2025
        (2025, 1, 1) | (2025, 1, 28..=31) | (2025, 2, 1..=4)
        | (2025, 4, 4..=6) | (2025, 5, 1..=5) | (2025, 5, 31) | (2025, 6, 1..=2)
        | (2025, 10, 1..=8) => Some("holiday"),
        (2025, 1, 26) | (2025, 2, 8) | (2025, 4, 27) | (2025, 9, 28) | (2025, 10, 11) => {
            Some("workday")
        }
        // 2026
        (2026, 1, 1..=3) | (2026, 2, 15..=23) | (2026, 4, 4..=6)
        | (2026, 5, 1..=5) | (2026, 6, 19..=21) | (2026, 9, 25..=27)
        | (2026, 10, 1..=7) => Some("holiday"),
        (2026, 1, 4) | (2026, 2, 14) | (2026, 2, 28) | (2026, 5, 9)
        | (2026, 9, 20) | (2026, 10, 10) => Some("workday"),
        // 2027
        (2027, 1, 1..=3) | (2027, 2, 5..=11) | (2027, 4, 5)
        | (2027, 5, 1..=3) | (2027, 6, 9) | (2027, 9, 15) | (2027, 10, 1..=7) => Some("holiday"),
        (2027, 1, 31) | (2027, 2, 14) => Some("workday"),
        _ => None,
    }
}

pub fn is_cn_workday(date: NaiveDate) -> bool {
    match holiday_kind(date) {
        Some("workday") => true,
        Some("holiday") => false,
        _ => date.weekday().number_from_monday() <= 5,
    }
}

const LUNAR_INFO: [u32; 201] = [
    0x04bd8,0x04ae0,0x0a570,0x054d5,0x0d260,0x0d950,0x16554,0x056a0,0x09ad0,0x055d2,
    0x04ae0,0x0a5b6,0x0a4d0,0x0d250,0x1d255,0x0b540,0x0d6a0,0x0ada2,0x095b0,0x14977,
    0x04970,0x0a4b0,0x0b4b5,0x06a50,0x06d40,0x1ab54,0x02b60,0x09570,0x052f2,0x04970,
    0x06566,0x0d4a0,0x0ea50,0x06e95,0x05ad0,0x02b60,0x186e3,0x092e0,0x1c8d7,0x0c950,
    0x0d4a0,0x1d8a6,0x0b550,0x056a0,0x1a5b4,0x025d0,0x092d0,0x0d2b2,0x0a950,0x0b557,
    0x06ca0,0x0b550,0x15355,0x04da0,0x0a5d0,0x14573,0x052d0,0x0a9a8,0x0e950,0x06aa0,
    0x0aea6,0x0ab50,0x04b60,0x0aae4,0x0a570,0x05260,0x0f263,0x0d950,0x05b57,0x056a0,
    0x096d0,0x04dd5,0x04ad0,0x0a4d0,0x0d4d4,0x0d250,0x0d558,0x0b540,0x0b5a0,0x195a6,
    0x095b0,0x049b0,0x0a974,0x0a4b0,0x0b27a,0x06a50,0x06d40,0x0af46,0x0ab60,0x09570,
    0x04af5,0x04970,0x064b0,0x074a3,0x0ea50,0x06b58,0x055c0,0x0ab60,0x096d5,0x092e0,
    0x0c960,0x0d954,0x0d4a0,0x0da50,0x07552,0x056a0,0x0abb7,0x025d0,0x092d0,0x0cab5,
    0x0a950,0x0b4a0,0x0baa4,0x0ad50,0x055d9,0x04ba0,0x0a5b0,0x15176,0x052b0,0x0a930,
    0x07954,0x06aa0,0x0ad50,0x05b52,0x04b60,0x0a6e6,0x0a4e0,0x0d260,0x0ea65,0x0d530,
    0x05aa0,0x076a3,0x096d0,0x04bd7,0x04ad0,0x0a4d0,0x1d0b6,0x0d250,0x0d520,0x0dd45,
    0x0b5a0,0x056d0,0x055b2,0x049b0,0x0a577,0x0a4b0,0x0aa50,0x1b255,0x06d20,0x0ada0,
    0x14b63,0x09370,0x049f8,0x04970,0x064b0,0x168a6,0x0ea50,0x06b20,0x1a6c4,0x0aae0,
    0x0a2e0,0x0d2e3,0x0c960,0x0d557,0x0d4a0,0x0da50,0x05d55,0x056a0,0x0a6d0,0x055d4,
    0x052d0,0x0a9b8,0x0a950,0x0b4a0,0x0b6a6,0x0ad50,0x055a0,0x0aba4,0x0a5b0,0x052b0,
    0x0b273,0x06930,0x07337,0x06aa0,0x0ad50,0x14b55,0x04b60,0x0a570,0x054e4,0x0d160,
    0x0e968,0x0d520,0x0daa0,0x16aa6,0x056d0,0x04ae0,0x0a9d4,0x0a2d0,0x0d150,0x0f252,
    0x0d520,
];

fn leap_month(y: i32) -> u8 {
    (LUNAR_INFO[(y - 1900) as usize] & 0xf) as u8
}
fn leap_days(y: i32) -> i64 {
    if leap_month(y) == 0 {
        0
    } else if (LUNAR_INFO[(y - 1900) as usize] & 0x10000) != 0 {
        30
    } else {
        29
    }
}
fn month_days_lunar(y: i32, m: u8) -> i64 {
    if (LUNAR_INFO[(y - 1900) as usize] & (0x10000 >> m)) != 0 {
        30
    } else {
        29
    }
}
fn l_year_days(y: i32) -> i64 {
    let info = LUNAR_INFO[(y - 1900) as usize];
    let mut sum = 348i64;
    let mut mask = 0x8000u32;
    while mask > 0x8 {
        if (info & mask) != 0 {
            sum += 1;
        }
        mask >>= 1;
    }
    sum + leap_days(y)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LunarDate {
    pub month: u8,
    pub day: u8,
    pub is_leap: bool,
    pub month_len: u8,
    pub is_last: bool,
}

pub fn solar_to_lunar(date: NaiveDate) -> Option<LunarDate> {
    if date.year() < 1900 || date.year() > 2100 {
        return None;
    }
    let base = NaiveDate::from_ymd_opt(1900, 1, 31)?;
    let mut offset = (date - base).num_days();
    if offset < 0 {
        return None;
    }
    let mut year = 1900;
    let mut days_of_year = 0;
    while year < 2101 && offset > 0 {
        days_of_year = l_year_days(year);
        offset -= days_of_year;
        year += 1;
    }
    if offset < 0 {
        offset += days_of_year;
        year -= 1;
    }
    let leap = leap_month(year);
    let mut is_leap = false;
    let mut month = 1u8;
    let mut days_of_month = 0i64;
    while month < 13 && offset > 0 {
        if leap > 0 && month == leap + 1 && !is_leap {
            month -= 1;
            is_leap = true;
            days_of_month = leap_days(year);
        } else {
            days_of_month = month_days_lunar(year, month);
        }
        if is_leap && month == leap + 1 {
            is_leap = false;
        }
        offset -= days_of_month;
        month += 1;
    }
    if offset == 0 && leap > 0 && month == leap + 1 {
        if is_leap {
            is_leap = false;
        } else {
            is_leap = true;
            month -= 1;
        }
    }
    if offset < 0 {
        offset += days_of_month;
        month -= 1;
    }
    let day = (offset + 1) as u8;
    let month_len = if is_leap {
        leap_days(year)
    } else {
        month_days_lunar(year, month)
    } as u8;
    Some(LunarDate {
        month,
        day,
        is_leap,
        month_len,
        is_last: day == month_len,
    })
}

fn matches_base(date: NaiveDate, rule: &TodoRepeatRule) -> bool {
    match rule.freq.as_str() {
        "daily" => true,
        "weekly" => {
            let w = date.weekday().number_from_monday() as u8;
            rule.week_days.is_empty() || rule.week_days.contains(&w)
        }
        "monthly" => {
            let dom = date.day() as u8;
            let last = date.num_days_in_month();
            if rule.month_end && dom == last {
                return true;
            }
            if rule.month_days.contains(&dom) {
                return true;
            }
            rule.short_month == "last" && dom == last && rule.month_days.iter().any(|&d| d > last)
        }
        "yearly" => {
            let mmdd = format!("{:02}-{:02}", date.month(), date.day());
            if mmdd == rule.year_day {
                return true;
            }
            rule.year_day == "02-29"
                && rule.short_month == "last"
                && date.month() == 2
                && date.day() == 28
                && (date + Duration::days(1)).month() == 3
        }
        "lunar" => {
            let Some(lunar) = solar_to_lunar(date) else {
                return false;
            };
            if rule.leap_policy == "main" && lunar.is_leap {
                return false;
            }
            if rule.leap_policy == "leap" && !lunar.is_leap {
                return false;
            }
            if rule.lunar_mode == "yearly" {
                if lunar.month != rule.lunar_month {
                    return false;
                }
                return lunar.day == rule.lunar_day
                    || (rule.lunar_short_month == "last"
                        && lunar.is_last
                        && rule.lunar_day > lunar.month_len);
            }
            if rule.lunar_end && lunar.is_last {
                return true;
            }
            if rule.lunar_days.contains(&lunar.day) {
                return true;
            }
            rule.lunar_short_month == "last"
                && lunar.is_last
                && rule.lunar_days.iter().any(|&d| d > lunar.month_len)
        }
        _ => false,
    }
}

fn shift_date(mut date: NaiveDate, holiday: &str) -> NaiveDate {
    let step = match holiday {
        "shift_next" => 1,
        "shift_prev" => -1,
        _ => return date,
    };
    for _ in 0..30 {
        if is_cn_workday(date) {
            break;
        }
        date += Duration::days(step);
    }
    date
}

/// 判断给定规则（含节假日过滤与顺延/提前）是否在 `target` 当天命中。
pub fn rule_hits_on(rule: &TodoRepeatRule, target: NaiveDate) -> bool {
    if rule.freq == "none" {
        return false;
    }
    match rule.holiday.as_str() {
        "shift_next" | "shift_prev" => {
            // 向前后回溯最多 25 天，看是否有原始命中日经顺延/提前后恰好落在 target。
            for offset in -25i64..=25 {
                let raw = target + Duration::days(offset);
                if matches_base(raw, rule) && shift_date(raw, &rule.holiday) == target {
                    return true;
                }
            }
            false
        }
        "cn_workday" => matches_base(target, rule) && is_cn_workday(target),
        "cn_restday" => matches_base(target, rule) && !is_cn_workday(target),
        _ => matches_base(target, rule),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base_rule(freq: &str) -> TodoRepeatRule {
        TodoRepeatRule {
            freq: freq.into(),
            holiday: "ignore".into(),
            week_days: vec![1, 2, 3, 4, 5],
            month_days: vec![1],
            month_end: false,
            short_month: "last".into(),
            year_day: "01-01".into(),
            lunar_mode: "monthly".into(),
            lunar_month: 1,
            lunar_days: vec![1],
            lunar_day: 1,
            lunar_end: false,
            lunar_short_month: "last".into(),
            leap_policy: "main".into(),
        }
    }

    #[test]
    fn cn_holiday_and_makeup_workday() {
        // 2026-01-01 元旦放假；2026-01-04 周日调休上班
        assert!(!is_cn_workday(NaiveDate::from_ymd_opt(2026, 1, 1).unwrap()));
        assert!(is_cn_workday(NaiveDate::from_ymd_opt(2026, 1, 4).unwrap()));
        let mut r = base_rule("daily");
        r.holiday = "cn_workday".into();
        assert!(!rule_hits_on(&r, NaiveDate::from_ymd_opt(2026, 1, 1).unwrap()));
        assert!(rule_hits_on(&r, NaiveDate::from_ymd_opt(2026, 1, 4).unwrap()));
    }

    #[test]
    fn monthly_shift_next_across_new_year() {
        // 2026-01-01 元旦放假 1~3 日，顺延至 2026-01-04（调休上班周日）
        let mut r = base_rule("monthly");
        r.holiday = "shift_next".into();
        assert!(!rule_hits_on(&r, NaiveDate::from_ymd_opt(2026, 1, 1).unwrap()));
        assert!(rule_hits_on(&r, NaiveDate::from_ymd_opt(2026, 1, 4).unwrap()));
    }

    #[test]
    fn lunar_conversion_matches_spring_festival() {
        // 2026-02-17 是丙午年正月初一
        let l = solar_to_lunar(NaiveDate::from_ymd_opt(2026, 2, 17).unwrap()).unwrap();
        assert_eq!(l.month, 1);
        assert_eq!(l.day, 1);
        assert!(!l.is_leap);
        let mut r = base_rule("lunar");
        r.lunar_mode = "yearly".into();
        r.lunar_month = 1;
        r.lunar_day = 1;
        assert!(rule_hits_on(&r, NaiveDate::from_ymd_opt(2026, 2, 17).unwrap()));
        assert!(!rule_hits_on(&r, NaiveDate::from_ymd_opt(2026, 2, 16).unwrap()));
    }
}
