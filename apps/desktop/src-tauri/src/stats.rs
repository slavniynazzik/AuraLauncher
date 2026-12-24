use aura_shared::Stats;
use chrono::{DateTime, Datelike, Duration, Local, NaiveDate};
use serde_json::Value;

/// Sessions shorter than this are not counted as playtime (crashes during startup).
pub const MIN_PLAY_SECONDS: u64 = 10;

pub fn empty_stats() -> Stats {
    Stats::default()
}

pub fn local_date_key(date: DateTime<Local>) -> String {
    date.format("%Y-%m-%d").to_string()
}

/// True for a real calendar date in YYYY-MM-DD form (rejects e.g. 2026-13-01 or 2026-02-30).
pub fn is_valid_date_key(key: &str) -> bool {
    let bytes = key.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return false;
    }
    if !bytes
        .iter()
        .enumerate()
        .all(|(index, byte)| index == 4 || index == 7 || byte.is_ascii_digit())
    {
        return false;
    }
    let year: i32 = key[0..4].parse().unwrap_or(0);
    let month: u32 = key[5..7].parse().unwrap_or(0);
    let day: u32 = key[8..10].parse().unwrap_or(0);
    NaiveDate::from_ymd_opt(year, month, day).is_some()
}

fn round_positive(value: f64) -> Option<u64> {
    if value.is_finite() && value > 0.0 {
        Some(value.round() as u64)
    } else {
        None
    }
}

pub fn sanitize_stats(value: &Value) -> Stats {
    let Some(map) = value.as_object() else {
        return empty_stats();
    };

    let total_seconds = map
        .get("totalSeconds")
        .and_then(Value::as_f64)
        .and_then(round_positive)
        .unwrap_or(0);
    let sessions = map
        .get("sessions")
        .and_then(Value::as_f64)
        .and_then(round_positive)
        .unwrap_or(0);

    let mut daily = std::collections::BTreeMap::new();
    if let Some(entries) = map.get("daily").and_then(Value::as_object) {
        for (key, seconds) in entries {
            if !is_valid_date_key(key) {
                continue;
            }
            if let Some(seconds) = seconds.as_f64().and_then(round_positive) {
                daily.insert(key.clone(), seconds);
            }
        }
    }

    Stats {
        total_seconds,
        sessions,
        daily,
    }
}

/// Adds a finished play session; returns a new Stats object (does not mutate the input).
pub fn add_play_session(stats: &Stats, seconds: f64, date: DateTime<Local>) -> Stats {
    let safe_seconds = if seconds.is_finite() {
        seconds.max(0.0).round() as u64
    } else {
        0
    };
    if safe_seconds == 0 {
        return stats.clone();
    }
    let key = local_date_key(date);
    let mut next = stats.clone();
    next.total_seconds += safe_seconds;
    next.sessions += 1;
    *next.daily.entry(key).or_insert(0) += safe_seconds;
    next
}

/// Seconds played during the current ISO week (Monday..Sunday, local time).
pub fn seconds_this_week(stats: &Stats, now: DateTime<Local>) -> u64 {
    let today = now.date_naive();
    let weekday = today.weekday().num_days_from_monday() as i64;
    let start = today - Duration::days(weekday);
    let mut total = 0u64;
    for offset in 0..7 {
        let day = start + Duration::days(offset);
        if day > today {
            break;
        }
        if day.year() < 0 {
            continue;
        }
        let key = format!("{:04}-{:02}-{:02}", day.year(), day.month(), day.day());
        total += stats.daily.get(&key).copied().unwrap_or(0);
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    use serde_json::json;

    fn local(year: i32, month: u32, day: u32) -> DateTime<Local> {
        Local
            .with_ymd_and_hms(year, month, day, 12, 0, 0)
            .single()
            .unwrap()
    }

    #[test]
    fn formats_local_date_key() {
        assert_eq!(local_date_key(local(2026, 1, 5)), "2026-01-05");
        assert_eq!(local_date_key(local(2026, 12, 31)), "2026-12-31");
    }

    #[test]
    fn validates_calendar_dates() {
        assert!(is_valid_date_key("2026-01-05"));
        assert!(is_valid_date_key("2024-02-29"));
        assert!(!is_valid_date_key("2026-02-29"));
        assert!(!is_valid_date_key("2026-13-01"));
        assert!(!is_valid_date_key("2026-00-10"));
        assert!(!is_valid_date_key("2026-1-5"));
        assert!(!is_valid_date_key("bad"));
        assert!(!is_valid_date_key(""));
    }

    #[test]
    fn sanitizes_garbage_and_keeps_valid_entries() {
        assert_eq!(sanitize_stats(&Value::Null), empty_stats());
        assert_eq!(sanitize_stats(&json!("nope")), empty_stats());
        assert_eq!(
            sanitize_stats(&json!({"totalSeconds": -5, "sessions": null, "daily": []})),
            empty_stats()
        );

        let stats = sanitize_stats(&json!({
            "totalSeconds": 3700.6,
            "sessions": 2.4,
            "daily": {
                "2026-12-20": 120.4,
                "2026-12-21": -1,
                "bad": 10,
                "2026-13-01": 5,
                "2026-02-30": 3,
                "2026-12-22": "10"
            }
        }));
        assert_eq!(stats.total_seconds, 3701);
        assert_eq!(stats.sessions, 2);
        assert_eq!(stats.daily.len(), 1);
        assert_eq!(stats.daily.get("2026-12-20"), Some(&120));
    }

    #[test]
    fn adds_sessions_to_totals_and_the_day() {
        let stats = Stats {
            total_seconds: 100,
            sessions: 1,
            daily: [("2026-12-20".to_string(), 100)].into_iter().collect(),
        };
        let next = add_play_session(&stats, 59.6, local(2026, 12, 20));
        assert_eq!(next.total_seconds, 160);
        assert_eq!(next.sessions, 2);
        assert_eq!(next.daily.get("2026-12-20"), Some(&160));
        // Input is not mutated.
        assert_eq!(stats.total_seconds, 100);
        assert_eq!(stats.sessions, 1);

        let later = add_play_session(&next, 30.0, local(2026, 12, 21));
        assert_eq!(later.daily.get("2026-12-21"), Some(&30));

        let unchanged = add_play_session(&later, 0.0, local(2026, 12, 22));
        assert_eq!(unchanged, later);
        assert_eq!(add_play_session(&later, f64::NAN, local(2026, 12, 22)), later);
    }

    #[test]
    fn sums_only_days_of_the_current_week() {
        let mut daily = std::collections::BTreeMap::new();
        daily.insert("2026-12-14".to_string(), 10); // previous week (Mon)
        daily.insert("2026-12-20".to_string(), 20); // Sunday of previous week
        daily.insert("2026-12-21".to_string(), 30); // Monday
        daily.insert("2026-12-23".to_string(), 40); // Wednesday
        daily.insert("2026-12-24".to_string(), 999); // future relative to `now`
        let stats = Stats {
            total_seconds: 1099,
            sessions: 5,
            daily,
        };

        // Wednesday 2026-12-23: Monday 21 + Wednesday 23 (future Thursday ignored).
        assert_eq!(seconds_this_week(&stats, local(2026, 12, 23)), 70);
        // Monday 2026-12-21 12:00: only Monday.
        assert_eq!(seconds_this_week(&stats, local(2026, 12, 21)), 30);
        // Sunday 2026-12-27: all days up to Sunday but no extra days.
        assert_eq!(seconds_this_week(&stats, local(2026, 12, 27)), 30 + 40 + 999);
    }
}
