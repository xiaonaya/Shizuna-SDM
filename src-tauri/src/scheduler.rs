use crate::settings::{Settings, SpeedSchedule, SpeedWindow};
use chrono::{DateTime, Datelike, Local, Timelike};
use parking_lot::RwLock;
use sdm_engine::Engine;
use std::sync::Arc;
use std::time::Duration;

fn minutes(value: &str) -> Option<u32> {
    let (hour, minute) = value.split_once(':')?;
    let hour: u32 = hour.trim().parse().ok()?;
    let minute: u32 = minute.trim().parse().ok()?;
    if hour > 23 || minute > 59 {
        return None;
    }
    Some(hour * 60 + minute)
}

fn window_matches(window: &SpeedWindow, now: DateTime<Local>) -> bool {
    let (Some(start), Some(end)) = (minutes(&window.start), minutes(&window.end)) else {
        return false;
    };
    let day = now.weekday().num_days_from_monday() as u8 + 1;
    let previous = if day == 1 { 7 } else { day - 1 };
    let current = now.hour() * 60 + now.minute();
    if start == end {
        return false;
    }
    if start < end {
        window.days.contains(&day) && current >= start && current < end
    } else {
        // Overnight window: the tail belongs to the previous day's rule.
        (window.days.contains(&day) && current >= start)
            || (window.days.contains(&previous) && current < end)
    }
}

pub fn effective_limit(schedule: &SpeedSchedule, manual_bps: u64, now: DateTime<Local>) -> u64 {
    if !schedule.enabled {
        return manual_bps;
    }
    schedule
        .windows
        .iter()
        .rev()
        .find(|window| window_matches(window, now))
        .map(|window| window.limit_bps)
        .unwrap_or(schedule.fallback_limit_bps)
}

pub fn apply_now(settings: &Settings, engine: &Engine) {
    let limit = effective_limit(
        &settings.speed_schedule,
        settings.global_limit_bps,
        Local::now(),
    );
    engine.set_global_limit(if limit == 0 { None } else { Some(limit) });
}

pub fn spawn(settings: Arc<RwLock<Settings>>, engine: Engine) {
    tauri::async_runtime::spawn(async move {
        let mut tick = tokio::time::interval(Duration::from_secs(30));
        loop {
            tick.tick().await;
            let (schedule, manual) = {
                let settings = settings.read();
                (settings.speed_schedule.clone(), settings.global_limit_bps)
            };
            let limit = effective_limit(&schedule, manual, Local::now());
            engine.set_global_limit(if limit == 0 { None } else { Some(limit) });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn at(hour: u32, minute: u32, weekday_offset: i64) -> DateTime<Local> {
        let base = Local
            .with_ymd_and_hms(2026, 12, 7, hour, minute, 0)
            .unwrap(); // Monday
        base + chrono::Duration::days(weekday_offset)
    }

    #[test]
    fn day_and_overnight_windows() {
        let mut schedule = SpeedSchedule::default();
        schedule.enabled = true;
        schedule.windows = vec![
            SpeedWindow {
                id: "night".into(),
                days: vec![1, 2, 3, 4, 5, 6, 7],
                start: "02:00".into(),
                end: "08:00".into(),
                limit_bps: 0,
            },
            SpeedWindow {
                id: "overnight".into(),
                days: vec![5],
                start: "23:00".into(),
                end: "01:00".into(),
                limit_bps: 1_000_000,
            },
        ];
        assert_eq!(effective_limit(&schedule, 9, at(3, 0, 0)), 0);
        assert_eq!(
            effective_limit(&schedule, 9, at(9, 0, 0)),
            schedule.fallback_limit_bps
        );
        assert_eq!(effective_limit(&schedule, 9, at(23, 30, 4)), 1_000_000);
        assert_eq!(effective_limit(&schedule, 9, at(0, 30, 5)), 1_000_000);
    }

    #[test]
    fn disabled_uses_manual_limit() {
        let schedule = SpeedSchedule::default();
        assert_eq!(
            effective_limit(&schedule, 5_000_000, at(3, 0, 0)),
            5_000_000
        );
    }
}
