use std::{
    sync::Mutex,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use chrono::{Datelike, Local, NaiveDate, TimeZone};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_notification::{Action, ActionType, NotificationExt};

/// 与前端 `ReminderItem` 对应的一次提醒。
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Reminder {
    pub id: String,
    pub label: String,
    /// 触发时刻，本地时间 24 小时制 HH:mm
    pub time: String,
    /// 重复的星期：1=周一 … 7=周日
    #[serde(default)]
    pub days: Vec<u8>,
    /// repeat 为 'monthly' 时使用：每月几号，1~31，可多选
    #[serde(default)]
    pub month_days: Vec<u8>,
    /// repeat 为 'monthly' 时使用：是否包含「月末」（每月最后一天）
    #[serde(default)]
    pub month_end: bool,
    /// 'daily'、'monthly' 或 'once'
    pub repeat: String,
    /// 仅一次时的目标日期 YYYY-MM-DD
    #[serde(default)]
    pub date: String,
    pub enabled: bool,
    #[serde(default)]
    pub last_fired_at: i64,
}

/// 调度器持有的全部状态：提醒列表与稍后提醒队列。
#[derive(Default)]
pub struct Reminders {
    inner: Mutex<ReminderState>,
}

#[derive(Default)]
struct ReminderState {
    items: Vec<Reminder>,
    /// 稍后提醒：提醒 id 与推迟到的触发时刻（毫秒时间戳）
    snoozes: Vec<(String, i64)>,
}

/// 提醒触发时通知前端的事件名，前端据此更新卡片状态。
pub const FIRED_EVENT: &str = "reminder-fired";

/// 每次轮询的间隔。一分钟级的提醒用一秒轮询足够，且能覆盖秒级对齐。
const TICK: Duration = Duration::from_secs(1);
/// 「稍后提醒」推迟的时长。
const SNOOZE_MILLIS: i64 = 10 * 60 * 1000;
/// 错过触发时刻后的补触发窗口：一小时内仍然会提醒一次。
const CATCHUP_MILLIS: i64 = 60 * 60 * 1000;

fn now_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or_default()
}

fn lock<'a>(state: &'a Mutex<ReminderState>) -> std::sync::MutexGuard<'a, ReminderState> {
    state.lock().unwrap_or_else(|e| e.into_inner())
}

/// 解析 HH:mm，格式非法时返回 None。
fn parse_time(value: &str) -> Option<(u32, u32)> {
    let (hour, minute) = value.trim().split_once(':')?;
    let hour = hour.trim().parse::<u32>().ok()?;
    let minute = minute.trim().parse::<u32>().ok()?;
    if hour > 23 || minute > 59 {
        return None;
    }
    Some((hour, minute))
}

/// 星期：周一 = 1 … 周日 = 7。
fn iso_weekday(date: NaiveDate) -> u8 {
    date.weekday().number_from_monday() as u8
}

/// 判断某一天是否命中月度提醒。
///
/// 按真实日历逐日匹配：29/30/31 号在短月里根本不会被遍历到，因此自动跳过；
/// 「月末」= 该月最后一天。与 31 号同时选中时指向同一天，只会产生一个候选，
/// 因此同一天只会提醒一次。
fn monthly_hit(reminder: &Reminder, date: NaiveDate) -> bool {
    let day = date.day() as u8;
    let is_last_day = date.with_day(u32::from(date.num_days_in_month())) == Some(date);
    reminder.month_days.contains(&day) || (reminder.month_end && is_last_day)
}

/// 判断某条提醒在给定的本地时刻是否应该触发。
///
/// `fired_today` 表示这条提醒今天是否已经触发过，用于避免同一分钟内重复弹窗，
/// 也用于「仅一次」的判定。
/// 判断某条提醒在给定的本地时刻是否应该触发。
///
/// `fired_today` 表示这条提醒今天是否已经触发过。
///
/// 补触发：触发时刻之后的一段时间内仍可触发，用于覆盖「电脑休眠错过了时间点」
/// 与「程序在这一分钟之后才启动」两种情况。窗口过后就等到下一个周期。
fn should_fire(
    reminder: &Reminder,
    now: chrono::NaiveDateTime,
    fired_today: bool,
    now_millis: i64,
) -> bool {
    if !reminder.enabled || fired_today {
        return false;
    }
    let Some((hour, minute)) = parse_time(&reminder.time) else {
        return false;
    };
    let today = now.date();

    // 今天是否属于这条提醒的触发日
    let scheduled_today = match reminder.repeat.as_str() {
        "once" => match NaiveDate::parse_from_str(&reminder.date, "%Y-%m-%d") {
            Ok(target) => target == today,
            Err(_) => return false,
        },
        // 每月重复：按真实日历逐日匹配。29/30/31 号在短月里不会被遍历到，自动跳过。
        "monthly" => monthly_hit(reminder, today),
        // 每天重复：星期在列表内才触发。空列表视为每天。
        _ => reminder.days.is_empty() || reminder.days.contains(&iso_weekday(today)),
    };
    if !scheduled_today {
        return false;
    }

    // 今天这一时刻对应的毫秒时间戳。
    // 必须按本地时区换算：本地墙上时间转 UTC 会偏移一个时区差。
    let Some(slot) = today.and_hms_opt(hour, minute, 0) else {
        return false;
    };
    let Some(slot_millis) = Local
        .from_local_datetime(&slot)
        .single()
        .map(|moment| moment.timestamp_millis())
    else {
        return false;
    };
    if now_millis < slot_millis {
        // 还没到触发时刻。
        return false;
    }
    // 超过补触发窗口就不再补，等下一个周期。
    now_millis - slot_millis <= CATCHUP_MILLIS
}

/// 计算「下一个提醒」的展示信息：标签、时刻与星期描述。
///
/// 原生层已有 `next_reminder` 命令提供同类信息，这里保留用于测试与将来的原生展示。
#[cfg_attr(not(test), allow(dead_code))]
fn next_occurrence(reminder: &Reminder, now: chrono::NaiveDateTime) -> Option<String> {
    let (hour, minute) = parse_time(&reminder.time)?;
    let today = now.date();
    // 月度提醒的搜索窗口要跨月，62 天足够覆盖两个月边界。
    let span = if reminder.repeat == "monthly" { 62 } else { 7 };
    for offset in 0..=span {
        let date = today + chrono::Duration::days(offset);
        let weekday = iso_weekday(date);
        let matches = match reminder.repeat.as_str() {
            "once" => {
                let target = NaiveDate::parse_from_str(&reminder.date, "%Y-%m-%d").ok()?;
                target == date
            }
            "monthly" => monthly_hit(reminder, date),
            _ => reminder.days.is_empty() || reminder.days.contains(&weekday),
        };
        if !matches {
            continue;
        }
        // 今天该时刻已经过去时继续找下一天，避免显示成已经过的时间。
        if offset == 0 {
            let slot = date.and_hms_opt(hour, minute, 0)?;
            if slot <= now {
                continue;
            }
        }
        let label = if reminder.repeat == "monthly" {
            month_label(date, today)
        } else if date == today {
            "今天".to_owned()
        } else if date == today + chrono::Duration::days(1) {
            "明天".to_owned()
        } else {
            weekday_text(weekday).to_owned()
        };
        return Some(format!("{label} {hour:02}:{minute:02}"));
    }
    None
}

/// 月度提醒的日期文案：同月「12月25日」 / 跨月「下月1日」 / 跨年。
fn month_label(date: NaiveDate, today: NaiveDate) -> String {
    if date.year() == today.year() && date.month() == today.month() {
        format!("{}月{}日", date.month(), date.day())
    } else if date.year() == today.year() {
        format!("下月{}日", date.day())
    } else {
        format!("{}年{}月{}日", date.year(), date.month(), date.day())
    }
}

/// 概括重复规则，与前端 `repeatLabel` 的文案保持一致。
/// 目前供测试与将来原生侧展示使用。
#[cfg_attr(not(test), allow(dead_code))]
pub fn repeat_summary(days: &[u8], repeat: &str) -> String {
    if repeat == "once" {
        return "仅一次".to_owned();
    }
    if repeat == "monthly" {
        return "每月".to_owned();
    }
    match days.len() {
        0 | 7 => "每日".to_owned(),
        5 if days == [1, 2, 3, 4, 5] => "工作日".to_owned(),
        2 if days == [6, 7] => "周末".to_owned(),
        _ => days
            .iter()
            .filter_map(|day| match day {
                1..=7 => Some(weekday_text(*day)),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join(" "),
    }
}

fn weekday_text(weekday: u8) -> &'static str {
    match weekday {
        1 => "周一",
        2 => "周二",
        3 => "周三",
        4 => "周四",
        5 => "周五",
        6 => "周六",
        _ => "周日",
    }
}

/// 注册通知按钮类型并订阅点击事件。
///
/// 桌面端的按钮只有在注册了处理器之后才会显示；不注册的话通知就没有按钮。
fn setup_actions(app: &AppHandle) {
    let actions = ActionType::builder("reminder-actions")
        .actions(vec![
            Action::builder("snooze", "稍后提醒").build(),
            Action::builder("ack", "知道了").build(),
        ])
        .build();
    if let Err(error) = app.notification().register_action_types(vec![actions]) {
        eprintln!("无法注册提醒通知按钮：{error}");
    }
    let handle = app.clone();
    if let Err(error) = app.notification().on_action(move |performed| {
        let notification = performed
            .notification()
            .map(|notification| notification.id().to_string());
        let action = performed.action_id().to_owned();
        let handle = handle.clone();
        tauri::async_runtime::spawn(async move {
            if action == "snooze" {
                if let Some(id) = notification {
                    snooze(&handle, &id);
                }
            }
        });
    }) {
        eprintln!("无法监听提醒通知点击：{error}");
    }
}

/// 通知 id 与提醒 id 一一对应，便于点击按钮后定位。
fn reminder_notification_id(reminder_id: &str) -> i32 {
    reminder_id.bytes().fold(0i32, |acc, byte| {
        acc.wrapping_mul(31).wrapping_add(byte as i32)
    }) & 0x7fff_ffff
}

/// 弹出系统通知。
fn notify(app: &AppHandle, reminder: &Reminder) {
    // 触发时正文直接写提醒名称，不附加「下一次」——刚触发的提醒再说下一次很绕口。
    let body = reminder.label.clone();
    let mut builder = app
        .notification()
        .builder()
        .id(reminder_notification_id(&reminder.id))
        .title(if reminder.label.is_empty() {
            "桌面小贴士提醒".to_owned()
        } else {
            reminder.label.clone()
        })
        .body(body);
    builder = builder.action_type_id("reminder-actions");
    // Windows 的 toast 未指定声音时是静音的，这里显式指定系统提醒音。
    builder = builder.sound("Reminder");
    if let Err(error) = builder.show() {
        eprintln!("无法发送提醒通知：{error}");
    }
}

/// 把某条提醒推迟到十分钟后。
///
/// 通知里带的是提醒 id 的哈希，因此这里按哈希反查真正的提醒 id。
fn snooze(app: &AppHandle, notification_id: &str) {
    let Some(state) = app.try_state::<Reminders>() else {
        return;
    };
    let mut guard = lock(&state.inner);
    let Some(reminder) = guard
        .items
        .iter()
        .find(|item| reminder_notification_id(&item.id).to_string() == notification_id)
    else {
        return;
    };
    let reminder_id = reminder.id.clone();
    let fire_at = now_millis() + SNOOZE_MILLIS;
    guard.snoozes.push((reminder_id.clone(), fire_at));
    drop(guard);
    let _ = app.emit(FIRED_EVENT, reminder_id);
}

/// 调度循环：每秒检查一次，把到点的提醒弹成系统通知。
pub fn spawn_scheduler(app: AppHandle) {
    // 用独立线程轮询，避免依赖异步运行时的定时器 API。
    std::thread::Builder::new()
        .name("reminder-scheduler".into())
        .spawn(move || loop {
            tick(&app);
            std::thread::sleep(TICK);
        })
        .ok();
}

fn tick(app: &AppHandle) {
    let Some(state) = app.try_state::<Reminders>() else {
        return;
    };
    let now = Local::now();
    let now_local = now.naive_local();
    let today = now_local.date();
    let current_millis = now_millis();
    let mut fired: Vec<String> = Vec::new();
    let mut regular = Vec::new();

    {
        let mut guard = lock(&state.inner);
        // 先处理稍后提醒队列
        let current = now_millis();
        let due: Vec<String> = guard
            .snoozes
            .iter()
            .filter(|(_, at)| *at <= current)
            .map(|(id, _)| id.clone())
            .collect();
        guard.snoozes.retain(|(_, at)| *at > current);

        for id in due {
            if let Some(reminder) = guard.items.iter().find(|item| item.id == id) {
                notify(app, reminder);
            }
            fired.push(id);
        }

        // 再检查常规提醒
        for reminder in guard.items.iter_mut() {
            let fired_today = reminder.last_fired_at > 0
                && Local
                    .timestamp_millis_opt(reminder.last_fired_at)
                    .single()
                    .is_some_and(|moment| moment.naive_local().date() == today);
            if !should_fire(reminder, now_local, fired_today, current_millis) {
                continue;
            }
            reminder.last_fired_at = now_millis();
            regular.push(reminder.clone());
        }
    }

    for item in regular {
        if crate::db::record_firing(app, &item).is_ok() {
            notify(app, &item);
            fired.push(item.id);
        }
    }
    // 通知前端刷新卡片上的「已触发」状态
    for id in fired {
        let _ = app.emit(FIRED_EVENT, id);
    }
}

/// 只从已提交的数据库状态刷新调度器。
pub fn sync_reminders(state: State<'_, Reminders>, reminders: Vec<Reminder>) -> Result<(), String> {
    let mut guard = lock(&state.inner);
    // 保留 Rust 侧记录的触发时间，避免前端同步把状态冲掉。
    let previous: Vec<(String, i64)> = guard
        .items
        .iter()
        .map(|item| (item.id.clone(), item.last_fired_at))
        .collect();
    guard.items = reminders;
    for item in guard.items.iter_mut() {
        if let Some((_, fired)) = previous.iter().find(|(id, _)| *id == item.id) {
            if item.last_fired_at == 0 {
                item.last_fired_at = *fired;
            }
        }
    }
    // 已经不存在的提醒，其稍后提醒记录一并清理
    let ids: Vec<String> = guard.items.iter().map(|item| item.id.clone()).collect();
    guard.snoozes.retain(|(id, _)| ids.contains(id));
    Ok(())
}

/// 供前端查询下一次触发时间，浏览器预览模式下也可用。
/// 在已开启的提醒里挑出最近的一次，返回展示文案。
///
/// 按真实触发时刻排序，不能用文案做字符串比较：月度的「12月15日」与「下月1日」
/// 无法用字典序比大小。
fn pick_next(state: &ReminderState, now: chrono::NaiveDateTime) -> Option<String> {
    let mut best: Option<(chrono::NaiveDateTime, String)> = None;
    for reminder in state.items.iter().filter(|item| item.enabled) {
        let Some((hour, minute)) = parse_time(&reminder.time) else {
            continue;
        };
        // 月度提醒的搜索窗口要跨月。
        let span = if reminder.repeat == "monthly" { 62 } else { 7 };
        for offset in 0..=span {
            let date = now.date() + chrono::Duration::days(offset);
            let weekday = iso_weekday(date);
            let matches = match reminder.repeat.as_str() {
                "once" => NaiveDate::parse_from_str(&reminder.date, "%Y-%m-%d")
                    .map(|target| target == date)
                    .unwrap_or(false),
                "monthly" => monthly_hit(reminder, date),
                _ => reminder.days.is_empty() || reminder.days.contains(&weekday),
            };
            if !matches {
                continue;
            }
            let naive = date.and_hms_opt(hour, minute, 0)?;
            let is_today = date == now.date();
            let is_tomorrow = date == now.date() + chrono::Duration::days(1);
            if is_today && naive <= now {
                continue;
            }
            let text = if reminder.repeat == "monthly" {
                month_label(date, now.date())
            } else if is_today {
                "今天".to_owned()
            } else if is_tomorrow {
                "明天".to_owned()
            } else {
                weekday_text(weekday).to_owned()
            };
            let display = format!("{text} {hour:02}:{minute:02}");
            // 按真实触发时刻排序，不能用文案做字符串比较：
            // 月度的「12月15日」与「下月1日」无法用字典序比大小。
            match &best {
                Some((current, _)) if *current <= naive => {}
                _ => best = Some((naive, display)),
            }
            break;
        }
    }
    best.map(|(_, text)| text)
}

#[tauri::command]
pub fn next_reminder(state: State<'_, Reminders>) -> Option<String> {
    let guard = lock(&state.inner);
    pick_next(&guard, Local::now().naive_local())
}

/// 供前端立即触发一次通知，用于验证系统通知是否可用。
#[tauri::command]
pub fn test_reminder(app: AppHandle) -> Result<(), String> {
    let reminder = Reminder {
        id: "test".to_owned(),
        label: "测试提醒".to_owned(),
        time: "00:00".to_owned(),
        days: Vec::new(),
        month_days: Vec::new(),
        month_end: false,
        repeat: "daily".to_owned(),
        date: String::new(),
        enabled: true,
        last_fired_at: 0,
    };
    notify(&app, &reminder);
    Ok(())
}

/// 初始化：注册通知按钮、启动调度循环。
pub fn setup(app: &AppHandle) {
    setup_actions(app);
    spawn_scheduler(app.clone());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reminder(days: Vec<u8>, time: &str, repeat: &str) -> Reminder {
        Reminder {
            id: "r-1".to_owned(),
            label: "测试".to_owned(),
            time: time.to_owned(),
            days,
            month_days: Vec::new(),
            month_end: false,
            repeat: repeat.to_owned(),
            date: String::new(),
            enabled: true,
            last_fired_at: 0,
        }
    }

    /// 构造一条月度提醒。
    fn monthly(month_days: Vec<u8>, month_end: bool, time: &str) -> Reminder {
        let mut item = reminder(Vec::new(), time, "monthly");
        item.month_days = month_days;
        item.month_end = month_end;
        item
    }

    /// 某个日期对应的毫秒时间戳，按本地时区换算。
    fn millis_at_date(year: i32, month: u32, day: u32, time: &str) -> i64 {
        Local
            .from_local_datetime(&at_date(year, month, day, time))
            .single()
            .map(|moment| moment.timestamp_millis())
            .unwrap()
    }

    /// 某个日期的本地时刻。
    fn at_date(year: i32, month: u32, day: u32, time: &str) -> chrono::NaiveDateTime {
        chrono::NaiveDate::from_ymd_opt(year, month, day)
            .unwrap()
            .and_hms_opt(
                time.split(':').next().unwrap().parse().unwrap(),
                time.split(':').nth(1).unwrap().parse().unwrap(),
                0,
            )
            .unwrap()
    }

    fn at(time: &str) -> chrono::NaiveDateTime {
        chrono::NaiveDate::from_ymd_opt(2026, 12, 7)
            .unwrap()
            .and_hms_opt(
                time.split(':').next().unwrap().parse().unwrap(),
                time.split(':').nth(1).unwrap().parse().unwrap(),
                0,
            )
            .unwrap()
    }

    /// 某个本地时刻对应的毫秒时间戳，按本地时区换算。
    fn millis_at(time: &str) -> i64 {
        Local
            .from_local_datetime(&at(time))
            .single()
            .map(|moment| moment.timestamp_millis())
            .unwrap()
    }

    #[test]
    fn a_daily_reminder_fires_on_its_weekdays_only() {
        // 2026-12-07 是周一
        let monday = reminder(vec![1], "07:30", "daily");
        assert!(should_fire(&monday, at("07:30"), false, millis_at("07:30")));
        // 触发时刻之前不触发
        assert!(!should_fire(
            &monday,
            at("07:29"),
            false,
            millis_at("07:29")
        ));
        // 错过一分钟仍在补触发窗口内，会补提醒
        assert!(should_fire(&monday, at("07:31"), false, millis_at("07:31")));
        // 今天已触发过时不重复触发
        assert!(!should_fire(&monday, at("07:30"), true, millis_at("07:30")));
    }

    #[test]
    fn a_reminder_on_other_weekdays_stays_silent() {
        let monday_only = reminder(vec![1], "07:30", "daily");
        // 2026-12-08 是周二
        let tuesday = chrono::NaiveDate::from_ymd_opt(2026, 12, 8)
            .unwrap()
            .and_hms_opt(7, 30, 0)
            .unwrap();
        assert!(!should_fire(
            &monday_only,
            tuesday,
            false,
            millis_at("07:30")
        ));
    }

    #[test]
    fn an_empty_day_list_means_every_day() {
        let daily = reminder(vec![], "07:30", "daily");
        assert!(should_fire(&daily, at("07:30"), false, millis_at("07:30")));
    }

    #[test]
    fn a_one_time_reminder_fires_only_on_its_date() {
        let mut once = reminder(vec![], "09:00", "once");
        once.date = "2026-12-07".to_owned();
        assert!(should_fire(&once, at("09:00"), false, millis_at("09:00")));
        // 已触发过则不再触发
        assert!(!should_fire(&once, at("09:00"), true, millis_at("09:00")));
        // 日期不符不触发
        once.date = "2026-12-08".to_owned();
        assert!(!should_fire(&once, at("09:00"), false, millis_at("09:00")));
    }

    #[test]
    fn a_one_time_reminder_waits_for_its_time_on_the_target_day() {
        let mut once = reminder(vec![], "09:00", "once");
        once.date = "2026-12-07".to_owned();
        // 目标日当天，但还没到 09:00，不得触发
        assert!(!should_fire(&once, at("08:00"), false, millis_at("08:00")));
        // 到点后触发
        assert!(should_fire(&once, at("09:00"), false, millis_at("09:00")));
    }

    #[test]
    fn an_empty_day_list_still_waits_for_the_configured_time() {
        let daily = reminder(vec![], "07:30", "daily");
        // 未到时刻不触发
        assert!(!should_fire(&daily, at("07:29"), false, millis_at("07:29")));
        // 到点触发
        assert!(should_fire(&daily, at("07:30"), false, millis_at("07:30")));
    }

    #[test]
    fn a_missed_reminder_still_fires_within_the_catch_up_window() {
        let daily = reminder(vec![1], "07:30", "daily");
        // 过了 07:30 五分钟，程序这时才启动，仍应补提醒
        assert!(should_fire(&daily, at("07:35"), false, millis_at("07:35")));
        // 超过一小时的补触发窗口后不再补，等下一个周期
        assert!(!should_fire(&daily, at("09:00"), false, millis_at("09:00")));
    }

    #[test]
    fn the_trigger_moment_is_computed_in_local_time() {
        // 本地时间 07:30 对应的毫秒时间戳必须落在同一本地日的 07:30 之前，
        // 若把本地墙上时间当成 UTC 换算，会整体偏移一个时区差而永不触发。
        let daily = reminder(vec![1], "07:30", "daily");
        let moment = millis_at("07:30");
        let local = Local.timestamp_millis_opt(moment).single().unwrap();
        assert_eq!(local.naive_local(), at("07:30"));
        // 到点后应能触发
        assert!(should_fire(&daily, at("07:30"), false, moment));
    }

    #[test]
    fn a_disabled_reminder_never_fires() {
        let mut off = reminder(vec![1], "07:30", "daily");
        off.enabled = false;
        assert!(!should_fire(&off, at("07:30"), false, millis_at("07:30")));
    }

    #[test]
    fn an_invalid_time_is_ignored() {
        let broken = reminder(vec![1], "25:99", "daily");
        assert!(!should_fire(
            &broken,
            at("07:30"),
            false,
            millis_at("07:30")
        ));
    }

    #[test]
    fn the_next_occurrence_skips_days_that_are_not_selected() {
        let monday_only = reminder(vec![1], "07:30", "daily");
        // 2026-12-07 是周一，当天的 07:30 尚未到，应显示今天
        assert_eq!(
            next_occurrence(&monday_only, at("06:00")),
            Some("今天 07:30".to_owned())
        );
        // 过了今天的时刻，则指向下周一
        assert_eq!(
            next_occurrence(&monday_only, at("08:00")),
            Some("周一 07:30".to_owned())
        );
    }

    #[test]
    fn a_monthly_reminder_fires_on_its_selected_days() {
        // 每月 1 号与 15 号，两天都应触发
        let item = monthly(vec![1, 15], false, "09:30");
        assert!(should_fire(
            &item,
            at_date(2026, 12, 1, "09:30"),
            false,
            millis_at_date(2026, 12, 1, "09:30")
        ));
        assert!(should_fire(
            &item,
            at_date(2026, 12, 15, "09:30"),
            false,
            millis_at_date(2026, 12, 15, "09:30")
        ));
        // 未选中的日期不触发
        assert!(!should_fire(
            &item,
            at_date(2026, 12, 2, "09:30"),
            false,
            millis_at_date(2026, 12, 2, "09:30")
        ));
    }

    #[test]
    fn a_monthly_reminder_skips_february_for_day_thirty_one() {
        // 2027 年 2 月只有 28 天，31 号不应触发
        let item = monthly(vec![31], false, "09:30");
        assert!(!should_fire(
            &item,
            at_date(2027, 2, 28, "09:30"),
            false,
            millis_at_date(2027, 2, 28, "09:30")
        ));
        // 但在 3 月 31 号要触发
        assert!(should_fire(
            &item,
            at_date(2027, 3, 31, "09:30"),
            false,
            millis_at_date(2027, 3, 31, "09:30")
        ));
    }

    #[test]
    fn the_month_end_option_fires_on_the_last_day_of_each_month() {
        // 「月末」= 当月最后一天
        let item = monthly(Vec::new(), true, "09:30");
        // 2027 年 2 月 28 天
        assert!(should_fire(
            &item,
            at_date(2027, 2, 28, "09:30"),
            false,
            millis_at_date(2027, 2, 28, "09:30")
        ));
        // 2026 年 2 月 28 天
        assert!(should_fire(
            &item,
            at_date(2026, 2, 28, "09:30"),
            false,
            millis_at_date(2026, 2, 28, "09:30")
        ));
        // 4 月 30 天
        assert!(should_fire(
            &item,
            at_date(2027, 4, 30, "09:30"),
            false,
            millis_at_date(2027, 4, 30, "09:30")
        ));
        // 29 号当天不该触发（只有最后一天）
        assert!(!should_fire(
            &item,
            at_date(2027, 4, 29, "09:30"),
            false,
            millis_at_date(2027, 4, 29, "09:30")
        ));
    }

    #[test]
    fn day_thirty_one_and_month_end_hit_the_same_day_only_once() {
        // 31 号 + 月末 在 31 天的月份里指向同一天，判定的是日期而非命中次数
        let item = monthly(vec![31], true, "09:30");
        let date = NaiveDate::from_ymd_opt(2027, 1, 31).unwrap();
        assert!(monthly_hit(&item, date));
        // 2027 年 2 月没有 31 号，只有月末命中
        let february = NaiveDate::from_ymd_opt(2027, 2, 28).unwrap();
        assert!(monthly_hit(&item, february));
        let february_27 = NaiveDate::from_ymd_opt(2027, 2, 27).unwrap();
        assert!(!monthly_hit(&item, february_27));
    }

    #[test]
    fn the_next_monthly_occurrence_crosses_the_month_boundary() {
        let item = monthly(vec![1, 15], false, "09:30");
        // 同月内的下一个日期用「M月D日」
        assert_eq!(
            next_occurrence(&item, at_date(2026, 12, 1, "10:00")),
            Some("12月15日 09:30".to_owned())
        );
        // 11 月 20 日之后，本月已无 1 号与 15 号，下一次是下月的 1 号
        assert_eq!(
            next_occurrence(&item, at_date(2026, 11, 20, "10:00")),
            Some("下月1日 09:30".to_owned())
        );
        // 跨年时用「YYYY年M月D日」
        assert_eq!(
            next_occurrence(&item, at_date(2026, 12, 20, "10:00")),
            Some("2027年1月1日 09:30".to_owned())
        );
    }

    #[test]
    fn the_next_reminder_picks_the_earliest_by_timestamp() {
        // 两条月度提醒：每月 1 号的 23:00 与每月 15 号的 08:00。
        // 文案无法按字典序比大小（「下月1日」vs「12月15日」），必须按真实时刻排序。
        let mut late = monthly(vec![1], false, "23:00");
        late.id = "r-late".to_owned();
        let mut early = monthly(vec![15], false, "08:00");
        early.id = "r-early".to_owned();
        let mut guard = ReminderState {
            items: vec![late, early],
            snoozes: Vec::new(),
        };
        // 基准时间 2026-11-20：两条提醒的下一次都在 12 月（下个月），
        // 「每月 1 号 23:00」早于「每月 15 号 08:00」。
        // 若按文案字符串比较，「下月15日 08:00」会因字典序
        // （'5' < '日'）排在「下月1日 23:00」之前而选错。
        let best = pick_next(&mut guard, at_date(2026, 11, 20, "10:00"));
        assert_eq!(best, Some("下月1日 23:00".to_owned()));
    }

    #[test]
    fn the_notification_id_is_stable_and_distinct() {
        assert_eq!(
            reminder_notification_id("r-1"),
            reminder_notification_id("r-1")
        );
        assert_ne!(
            reminder_notification_id("r-1"),
            reminder_notification_id("r-2")
        );
        assert!(reminder_notification_id("r-1") > 0);
    }

    #[test]
    fn repeat_labels_describe_the_schedule() {
        assert_eq!(repeat_label_of(&[1, 2, 3, 4, 5, 6, 7], "daily"), "每日");
        assert_eq!(repeat_label_of(&[1, 2, 3, 4, 5], "daily"), "工作日");
        assert_eq!(repeat_label_of(&[6, 7], "daily"), "周末");
        assert_eq!(repeat_label_of(&[], "daily"), "每日");
    }

    fn repeat_label_of(days: &[u8], repeat: &str) -> String {
        repeat_summary(days, repeat)
    }
}
