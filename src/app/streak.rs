use std::collections::BTreeSet;
use std::io;
use std::path::Path;

use chrono::{Days, NaiveDate};
use serde::{de::DeserializeOwned, Deserialize, Serialize};

/// How many days of history a log keeps; enough for a year-long streak.
const KEEP_DAYS: u64 = 400;

/// The set of days on which a daily goal was completed.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub(super) struct DayLog(BTreeSet<NaiveDate>);

impl DayLog {
    /// Records `date`; returns true when it was not recorded before.
    pub(super) fn mark(&mut self, date: NaiveDate) -> bool {
        let added = self.0.insert(date);
        if let Some(oldest) = date.checked_sub_days(Days::new(KEEP_DAYS)) {
            self.0.retain(|day| *day >= oldest);
        }
        added
    }

    pub(super) fn contains(&self, date: NaiveDate) -> bool {
        self.0.contains(&date)
    }

    /// Consecutive completed days ending today, or yesterday while today is still open.
    pub(super) fn streak(&self, today: NaiveDate) -> u32 {
        let mut day = if self.contains(today) {
            today
        } else {
            match today.pred_opt() {
                Some(day) => day,
                None => return 0,
            }
        };
        let mut count = 0;
        while self.contains(day) {
            count += 1;
            match day.pred_opt() {
                Some(previous) => day = previous,
                None => break,
            }
        }
        count
    }
}

/// Arabic label for a streak length, e.g. "٣ أيام متتالية".
pub(super) fn streak_label(days: u32) -> String {
    match days {
        0 => "ابدأ سلسلتك النهارده".to_owned(),
        1 => "يوم واحد".to_owned(),
        2 => "يومين متتاليين".to_owned(),
        3..=10 => format!("{} أيام متتالية", crate::mushaf::to_arabic_digits(days as usize)),
        _ => format!("{} يوم متتالي", crate::mushaf::to_arabic_digits(days as usize)),
    }
}

pub(super) fn load_json<T: DeserializeOwned + Default>(path: &Path) -> T {
    std::fs::read(path)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

/// Writes through a temporary file so a crash never leaves half a file behind.
pub(super) fn save_json<T: Serialize>(path: &Path, value: &T) -> io::Result<()> {
    let temporary = path.with_extension(format!("{}.tmp", std::process::id()));
    let json = serde_json::to_vec(value).map_err(io::Error::other)?;
    let result = std::fs::write(&temporary, json).and_then(|_| std::fs::rename(&temporary, path));
    if result.is_err() {
        let _ = std::fs::remove_file(temporary);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 11, d).unwrap()
    }

    #[test]
    fn streak_counts_back_from_today_or_yesterday() {
        let mut log = DayLog::default();
        assert_eq!(log.streak(day(20)), 0);
        for d in [15, 17, 18, 19] {
            assert!(log.mark(day(d)));
        }
        assert!(!log.mark(day(19)));
        // Today not done yet: yesterday's streak is still alive.
        assert_eq!(log.streak(day(20)), 3);
        log.mark(day(20));
        assert_eq!(log.streak(day(20)), 4);
        // Missing a whole day breaks it.
        assert_eq!(log.streak(day(22)), 0);
    }

    #[test]
    fn streak_crosses_month_boundaries_and_survives_json() {
        let mut log = DayLog::default();
        log.mark(NaiveDate::from_ymd_opt(2026, 10, 31).unwrap());
        log.mark(day(1));
        let restored: DayLog = serde_json::from_slice(&serde_json::to_vec(&log).unwrap()).unwrap();
        assert_eq!(restored, log);
        assert_eq!(restored.streak(day(1)), 2);
    }

    #[test]
    fn old_days_are_pruned() {
        let mut log = DayLog::default();
        log.mark(NaiveDate::from_ymd_opt(2024, 1, 1).unwrap());
        log.mark(day(1));
        assert!(!log.contains(NaiveDate::from_ymd_opt(2024, 1, 1).unwrap()));
    }
}
