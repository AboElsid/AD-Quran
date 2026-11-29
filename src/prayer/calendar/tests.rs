use super::*;
use crate::prayer::ALL_PRAYER_ALERTS;
use serde_json::json;

fn cairo_calendar_item(date: NaiveDate, fajr: &str) -> serde_json::Value {
    let time = |time: &str| format!("{date}T{time}:00+02:00");
    json!({
        "timings": {
            "Fajr": time(fajr), "Sunrise": time("06:32"), "Dhuhr": time("11:43"),
            "Asr": time("14:36"), "Maghrib": time("16:55"), "Isha": time("18:17")
        },
        "date": { "gregorian": { "date": date.format("%d-%m-%Y").to_string() } },
        "meta": { "timezone": "Africa/Cairo" }
    })
}

fn cairo_day(day: u32, fajr: &str) -> (PrayerDay, Tz) {
    let date = NaiveDate::from_ymd_opt(2026, 11, day).unwrap();
    parse_aladhan_day(&cairo_calendar_item(date, fajr)).unwrap()
}

#[test]
fn cached_calendar_stays_usable_offline_across_a_year_boundary() {
    let start = NaiveDate::from_ymd_opt(2026, 12, 29).unwrap();
    let end = start.checked_add_days(Days::new(7)).unwrap();
    let first: Vec<_> = (0..3)
        .map(|day| cairo_calendar_item(start + Days::new(day), "05:00"))
        .collect();
    let second: Vec<_> = (3..8)
        .map(|day| cairo_calendar_item(start + Days::new(day), "05:01"))
        .collect();
    let mut schedule = PrayerSchedule {
        key: "cairo".into(),
        timezone: chrono_tz::Africa::Cairo,
        days: vec![],
    };
    schedule.merge_calendar(&json!({ "data": first }), start, end);
    schedule.merge_calendar(&json!({ "data": second }), start, end);
    let restored: PrayerSchedule =
        serde_json::from_value(serde_json::to_value(schedule).unwrap()).unwrap();
    let now = Utc.with_ymd_and_hms(2026, 12, 29, 12, 0, 0).unwrap();
    assert!(restored.covers_offline_week(now));
    assert_eq!(restored.cached_days(now), 8);
    let offline_now = Utc.with_ymd_and_hms(2027, 1, 4, 2, 0, 0).unwrap();
    assert_eq!(
        restored
            .snapshot(offline_now)
            .unwrap()
            .status
            .unwrap()
            .next_time_short,
        "5:01 ص"
    );
}

#[test]
fn prayer_alerts_respect_selection_and_fire_once_per_prayer() {
    let (today, timezone) = cairo_day(29, "05:00");
    let schedule = PrayerSchedule {
        key: "cairo".into(),
        timezone,
        days: vec![today],
    };
    let mut last = String::new();
    let fajr = Utc.with_ymd_and_hms(2026, 11, 29, 3, 0, 1).unwrap();
    let dhuhr = Utc.with_ymd_and_hms(2026, 11, 29, 9, 43, 2).unwrap();
    assert_eq!(schedule.recent_adhan(fajr, &mut last, 0b00010), None);
    assert_eq!(
        schedule.recent_adhan(dhuhr, &mut last, 0b00010),
        Some("الظهر")
    );
    assert_eq!(
        schedule.recent_adhan(dhuhr, &mut last, ALL_PRAYER_ALERTS),
        None
    );
}

#[test]
fn countdown_uses_location_time_and_skips_sunrise() {
    let (today, timezone) = cairo_day(29, "05:00");
    let schedule = PrayerSchedule {
        key: "cairo".into(),
        timezone,
        days: vec![today],
    };
    let now = Utc.with_ymd_and_hms(2026, 11, 29, 4, 0, 0).unwrap();
    let snap = schedule.snapshot(now).unwrap();
    assert_eq!(snap.day.entries.len(), 6);
    let status = snap.status.unwrap();
    assert_eq!(status.next_name_ar, "الظهر");
    assert_eq!(status.countdown_hms(), "05:43:00");
    assert!(!status.is_tomorrow);
}

#[test]
fn countdown_uses_tomorrows_fajr_and_rolls_over_at_local_midnight() {
    let (today, timezone) = cairo_day(29, "05:00");
    let (tomorrow, _) = cairo_day(30, "05:01");
    let schedule = PrayerSchedule {
        key: "cairo".into(),
        timezone,
        days: vec![today, tomorrow],
    };
    let now = Utc.with_ymd_and_hms(2026, 11, 29, 21, 0, 0).unwrap();
    let status = schedule.snapshot(now).unwrap().status.unwrap();
    assert_eq!(status.next_name_ar, "الفجر");
    assert_eq!(status.next_time_short, "5:01 ص");
    assert_eq!(status.countdown_hm(), "06:01");
    assert!(status.is_tomorrow);
    let after_midnight = Utc.with_ymd_and_hms(2026, 11, 29, 22, 0, 0).unwrap();
    let snap = schedule.snapshot(after_midnight).unwrap();
    assert_eq!(
        snap.day.date,
        NaiveDate::from_ymd_opt(2026, 11, 30).unwrap()
    );
    assert!(!snap.status.unwrap().is_tomorrow);
}
