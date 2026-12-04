//! Canonical Mon–Fri [07:00,15:00) UTC. No admission or authorization clock.
use chrono::{DateTime, Datelike, Duration, SecondsFormat, Timelike, Utc, Weekday};
use serde::Serialize;
#[derive(Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum WindowState {
    Open,
    Closed,
    Unavailable,
}
#[derive(Serialize)]
pub struct Availability {
    pub policy_version: u64,
    pub time_zone: Option<&'static str>,
    pub window_state: WindowState,
    pub next_window_start: Option<String>,
}
pub(crate) fn project(now: DateTime<Utc>, staff_verified: bool) -> Availability {
    let mut result = Availability {
        policy_version: 1,
        time_zone: Some("UTC"),
        window_state: WindowState::Unavailable,
        next_window_start: None,
    };
    if !staff_verified {
        return result;
    }
    let weekday = !matches!(now.weekday(), Weekday::Sat | Weekday::Sun);
    if weekday && (7..15).contains(&now.hour()) {
        result.window_state = WindowState::Open;
        return result;
    }
    result.window_state = WindowState::Closed;
    for days in 0..=7 {
        let date = now.date_naive() + Duration::days(days);
        if matches!(date.weekday(), Weekday::Sat | Weekday::Sun) {
            continue;
        }
        let start = date.and_hms_opt(7, 0, 0).expect("constant").and_utc();
        if start > now {
            result.next_window_start = Some(start.to_rfc3339_opts(SecondsFormat::Secs, true));
            break;
        }
    }
    result
}
