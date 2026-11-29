use std::collections::HashMap;
use std::io;
use std::path::Path;

use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

use super::{Category, Zikr};
use crate::app::streak::{load_json, save_json, DayLog};

#[derive(Debug, Default, Serialize, Deserialize)]
pub(super) struct Session {
    selected: Option<String>,
    counts: HashMap<String, u8>,
}

impl Session {
    pub(super) fn selected_index(&self, list: &[Zikr]) -> usize {
        list.iter()
            .position(|zikr| Some(zikr.id) == self.selected.as_deref())
            .unwrap_or(0)
    }

    pub(super) fn select(&mut self, zikr: &Zikr) {
        self.selected = Some(zikr.id.to_owned());
    }

    pub(super) fn count(&self, zikr: &Zikr) -> u8 {
        self.counts
            .get(zikr.id)
            .copied()
            .unwrap_or(0)
            .min(zikr.count)
    }

    pub(super) fn record(&mut self, zikr: &Zikr) {
        let updated = self.count(zikr).saturating_add(1).min(zikr.count);
        self.counts.insert(zikr.id.to_owned(), updated);
    }

    pub(super) fn undo(&mut self, zikr: &Zikr) {
        let updated = self.count(zikr).saturating_sub(1);
        if updated == 0 {
            self.counts.remove(zikr.id);
        } else {
            self.counts.insert(zikr.id.to_owned(), updated);
        }
    }

    pub(super) fn completed(&self, list: &[Zikr]) -> usize {
        list.iter()
            .filter(|zikr| self.count(zikr) == zikr.count)
            .count()
    }

    pub(super) fn started(&self, list: &[Zikr]) -> bool {
        list.iter().any(|zikr| self.count(zikr) > 0)
    }

    pub(super) fn next_unfinished(&self, list: &[Zikr], selected: usize) -> Option<usize> {
        (1..list.len())
            .map(|step| (selected + step) % list.len())
            .find(|&index| self.count(&list[index]) < list[index].count)
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub(super) struct DailyProgress {
    date: NaiveDate,
    pub(super) category: Category,
    pub(super) prayer: usize,
    morning: Session,
    evening: Session,
    bedtime: Session,
    #[serde(default)]
    daily: Session,
    after_prayer: [Session; 5],
}

impl DailyProgress {
    pub(super) fn new(date: NaiveDate) -> Self {
        Self {
            date,
            category: Category::Morning,
            prayer: 0,
            morning: Session::default(),
            evening: Session::default(),
            bedtime: Session::default(),
            daily: Session::default(),
            after_prayer: Default::default(),
        }
    }

    pub(super) fn load(path: &Path, date: NaiveDate) -> Self {
        let mut saved = std::fs::read(path)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Self>(&bytes).ok())
            .unwrap_or_else(|| Self::new(date));
        saved.prayer = saved.prayer.min(saved.after_prayer.len() - 1);
        saved
    }

    pub(super) fn save(&self, path: &Path) -> io::Result<()> {
        save_json(path, self)
    }

    pub(super) fn date(&self) -> NaiveDate {
        self.date
    }

    pub(super) fn roll_to(&mut self, date: NaiveDate) -> bool {
        if self.date == date {
            return false;
        }
        let category = self.category;
        *self = Self::new(date);
        self.category = category;
        true
    }

    pub(super) fn session(&self, category: Category) -> &Session {
        match category {
            Category::Morning => &self.morning,
            Category::Evening => &self.evening,
            Category::AfterPrayer => &self.after_prayer[self.prayer],
            Category::Bedtime => &self.bedtime,
            Category::Daily => &self.daily,
        }
    }

    pub(super) fn current(&mut self) -> &mut Session {
        match self.category {
            Category::Morning => &mut self.morning,
            Category::Evening => &mut self.evening,
            Category::AfterPrayer => &mut self.after_prayer[self.prayer],
            Category::Bedtime => &mut self.bedtime,
            Category::Daily => &mut self.daily,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct AzkarStreak {
    #[serde(default)]
    daily: DayLog,
    #[serde(default)]
    morning: DayLog,
    #[serde(default)]
    evening: DayLog,
}

impl AzkarStreak {
    pub(super) fn load(path: &Path) -> Self {
        load_json(path)
    }

    pub(super) fn save(&self, path: &Path) -> io::Result<()> {
        save_json(path, self)
    }

    pub(super) fn sync(&mut self, progress: &DailyProgress) -> bool {
        let mut changed = false;
        for category in [Category::Morning, Category::Evening] {
            let list = category.list();
            if progress.session(category).completed(list) == list.len() {
                changed |= self.record_completed(category, progress.date());
            }
        }
        changed
    }

    /// Records completion of a category for `date`; returns true if the streak changed.
    pub(super) fn record_completed(&mut self, category: Category, date: NaiveDate) -> bool {
        let updated = match category {
            Category::Morning => self.morning.mark(date),
            Category::Evening => self.evening.mark(date),
            _ => return false,
        };
        let daily_added = self.daily.mark(date);
        updated || daily_added
    }

    pub(super) fn streak(&self, today: NaiveDate) -> u32 {
        self.daily.streak(today)
    }

    pub(super) fn morning_done(&self, today: NaiveDate) -> bool {
        self.morning.contains(today)
    }

    pub(super) fn evening_done(&self, today: NaiveDate) -> bool {
        self.evening.contains(today)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn previous_progress_files_keep_their_counts_when_daily_azkar_are_added() {
        let date = NaiveDate::from_ymd_opt(2026, 11, 29).unwrap();
        let mut previous = DailyProgress::new(date);
        let praise = Category::Morning
            .list()
            .iter()
            .find(|zikr| zikr.id == "glorification")
            .unwrap();
        previous.current().select(praise);
        for _ in 0..33 {
            previous.current().record(praise);
        }
        let mut json = serde_json::to_value(previous).unwrap();
        json.as_object_mut().unwrap().remove("daily");
        let migrated: DailyProgress = serde_json::from_value(json).unwrap();
        let morning = migrated.session(Category::Morning);
        assert_eq!(praise.count, 100);
        assert_eq!(morning.count(praise), 33);
        assert_eq!(
            Category::Morning.list()[morning.selected_index(Category::Morning.list())].id,
            praise.id
        );
        assert_eq!(
            migrated
                .session(Category::Daily)
                .completed(Category::Daily.list()),
            0
        );
    }

    #[test]
    fn progress_restores_independent_sessions_and_rolls_to_the_next_day() {
        let date = NaiveDate::from_ymd_opt(2026, 11, 29).unwrap();
        let directory = std::env::temp_dir().join(format!("ad-quran-azkar-{}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let file = directory.join("progress.json");
        let mut daily = DailyProgress::new(date);
        let morning = Category::Morning.list();
        daily.current().record(&morning[0]);
        daily.current().record(&morning[0]);
        daily.current().select(&morning[2]);
        daily.save(&file).unwrap();

        daily.category = Category::Evening;
        assert_eq!(daily.current().count(&Category::Evening.list()[0]), 0);
        daily.category = Category::AfterPrayer;
        let prayer_zikr = &Category::AfterPrayer.list()[0];
        daily.current().record(prayer_zikr);
        daily.current().record(prayer_zikr);
        daily.current().undo(prayer_zikr);
        daily.prayer = 2;
        daily.current().record(prayer_zikr);
        daily.current().record(prayer_zikr);
        daily.save(&file).unwrap();

        let mut restored = DailyProgress::load(&file, date);
        assert_eq!(restored.category, Category::AfterPrayer);
        assert_eq!(restored.prayer, 2);
        assert_eq!(restored.current().count(prayer_zikr), 2);
        restored.prayer = 0;
        assert_eq!(restored.current().count(prayer_zikr), 1);
        restored.category = Category::Morning;
        assert_eq!(restored.current().selected_index(morning), 2);
        assert_eq!(restored.current().count(&morning[0]), 1);
        assert_eq!(restored.current().next_unfinished(morning, 0), Some(1));
        assert!(restored.roll_to(date.succ_opt().unwrap()));
        assert_eq!(restored.current().count(&morning[0]), 0);
        assert_eq!(restored.current().selected_index(morning), 0);
        let mut prior_day = DailyProgress::load(&file, date.succ_opt().unwrap());
        assert_eq!(prior_day.date(), date);
        assert!(prior_day.roll_to(date.succ_opt().unwrap()));
        assert_eq!(prior_day.prayer, 0);

        std::fs::remove_file(file).unwrap();
        std::fs::remove_dir(directory).unwrap();
    }

    #[test]
    fn azkar_streak_tracks_morning_and_evening_across_days() {
        let d1 = NaiveDate::from_ymd_opt(2026, 11, 28).unwrap();
        let d2 = d1.succ_opt().unwrap();
        let mut streak = AzkarStreak::default();
        assert_eq!(streak.streak(d1), 0);
        assert!(!streak.record_completed(Category::Bedtime, d1));
        assert!(streak.record_completed(Category::Morning, d1));
        assert!(streak.morning_done(d1));
        assert!(!streak.evening_done(d1));
        assert_eq!(streak.streak(d1), 1);
        assert!(streak.record_completed(Category::Evening, d2));
        assert_eq!(streak.streak(d2), 2);
    }

    #[test]
    fn completed_legacy_session_credits_its_original_day_before_rollover() {
        let date = NaiveDate::from_ymd_opt(2026, 11, 28).unwrap();
        let today = date.succ_opt().unwrap();
        let mut progress = DailyProgress::new(date);
        for zikr in Category::Morning.list() {
            for _ in 0..zikr.count {
                progress.current().record(zikr);
            }
        }
        let mut streak = AzkarStreak::default();
        assert!(streak.sync(&progress));
        assert!(!streak.sync(&progress));
        progress.roll_to(today);
        assert!(streak.morning_done(date));
        assert!(!streak.morning_done(today));
        assert_eq!(streak.streak(today), 1);
    }
}
