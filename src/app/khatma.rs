use std::path::PathBuf;

use chrono::{Local, NaiveDate};
use serde::{Deserialize, Serialize};

use super::streak::{load_json, save_json, DayLog};

/// Total number of ayahs in the Quran (Hafs / Madani count).
pub(super) const TOTAL_AYAHS: usize = 6236;

/// Number of ayahs in each of the 114 Surahs (1-indexed by position `surah - 1`).
const SURAH_AYAHS: [usize; 114] = [
    7, 286, 200, 176, 120, 165, 206, 75, 129, 109, 123, 111, 43, 52, 99, 128, 111, 110, 98, 135,
    112, 78, 118, 64, 77, 227, 93, 88, 69, 60, 34, 30, 73, 54, 45, 83, 182, 88, 75, 85, 54, 53, 89,
    59, 37, 35, 38, 29, 18, 45, 60, 49, 62, 55, 78, 96, 29, 22, 24, 13, 14, 11, 11, 18, 12, 12, 30,
    52, 52, 44, 28, 28, 20, 56, 40, 31, 50, 40, 46, 42, 29, 19, 36, 25, 22, 17, 19, 26, 30, 20, 15,
    21, 11, 8, 8, 19, 5, 8, 8, 11, 11, 8, 3, 9, 5, 4, 7, 3, 6, 3, 5, 4, 5, 6,
];

/// Max forward jump (in ayahs) auto-applied from a Mushaf bookmark click.
/// Larger jumps (e.g. reading Al-Kahf on Friday) offer a manual confirmation button instead.
pub(super) const AUTO_ADVANCE_LIMIT: usize = 600;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Portion {
    /// 0-based inclusive global ayah index where today's wird begins.
    pub(super) from: usize,
    /// 0-based exclusive global ayah index where today's wird ends.
    pub(super) to: usize,
}

/// Converts a 0-based global ayah index to 1-based `(surah, ayah)`.
pub(super) fn ayah_at(global: usize) -> (usize, usize) {
    let mut remaining = global.min(TOTAL_AYAHS - 1);
    for (index, &count) in SURAH_AYAHS.iter().enumerate() {
        if remaining < count {
            return (index + 1, remaining + 1);
        }
        remaining -= count;
    }
    (114, SURAH_AYAHS[113])
}

/// Converts 1-based `(surah, ayah)` to a 0-based global ayah index.
pub(super) fn global_ayah(surah: usize, ayah: usize) -> usize {
    let surah = surah.clamp(1, SURAH_AYAHS.len());
    let before: usize = SURAH_AYAHS[..surah - 1].iter().sum();
    before + ayah.clamp(1, SURAH_AYAHS[surah - 1]) - 1
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Plan {
    pub(super) days: u32,
    pub(super) start: NaiveDate,
    /// Number of ayahs completed from the start of the Quran (`0..=TOTAL_AYAHS`).
    pub(super) read: usize,
    /// Snapshot date used to keep today's portion bounds steady while reading today.
    day_date: NaiveDate,
    day_start: usize,
    #[serde(default)]
    pub(super) wird_days: DayLog,
    #[serde(default)]
    pub(super) finished: Option<NaiveDate>,
}

impl Plan {
    pub(super) fn new(days: u32, today: NaiveDate) -> Self {
        Self {
            days: days.clamp(1, 730),
            start: today,
            read: 0,
            day_date: today,
            day_start: 0,
            wird_days: DayLog::default(),
            finished: None,
        }
    }

    pub(super) fn roll_to(&mut self, today: NaiveDate) {
        if self.finished.is_none() && today > self.day_date {
            self.day_date = today;
            self.day_start = self.read.min(TOTAL_AYAHS);
        }
    }

    pub(super) fn percent(&self) -> f32 {
        (self.read.min(TOTAL_AYAHS) as f32 / TOTAL_AYAHS as f32).clamp(0.0, 1.0)
    }

    /// 1-based day number inside the plan.
    pub(super) fn day_number(&self, today: NaiveDate) -> u32 {
        (today - self.start).num_days().max(0) as u32 + 1
    }

    pub(super) fn days_left(&self, today: NaiveDate) -> u32 {
        if self.finished.is_some() || self.read >= TOTAL_AYAHS {
            return 0;
        }
        let elapsed = (today - self.start).num_days().max(0) as u32;
        self.days.saturating_sub(elapsed)
    }

    pub(super) fn portion(&self, today: NaiveDate) -> Portion {
        if self.finished.is_some() || self.read >= TOTAL_AYAHS {
            return Portion {
                from: TOTAL_AYAHS - 1,
                to: TOTAL_AYAHS,
            };
        }
        let from = if today == self.day_date {
            self.day_start.min(TOTAL_AYAHS - 1)
        } else {
            self.read.min(TOTAL_AYAHS - 1)
        };
        let remaining_days = self.days_left(today).max(1) as usize;
        let remaining_ayahs = TOTAL_AYAHS.saturating_sub(from);
        let daily_target = remaining_ayahs.div_ceil(remaining_days).max(1);
        let to = (from + daily_target).min(TOTAL_AYAHS);
        Portion { from, to }
    }

    pub(super) fn wird_done(&self, today: NaiveDate) -> bool {
        self.finished.is_some()
            || self.read >= TOTAL_AYAHS
            || self.wird_days.contains(today)
            || self.read >= self.portion(today).to
    }

    pub(super) fn next_ayah(&self) -> (usize, usize) {
        ayah_at(self.read.min(TOTAL_AYAHS - 1))
    }

    /// Advances progress up to `read_end` (exclusive count `1..=TOTAL_AYAHS`).
    /// Returns true if the plan was updated.
    pub(super) fn advance_to(&mut self, read_end: usize, today: NaiveDate) -> bool {
        self.roll_to(today);
        let target = read_end.min(TOTAL_AYAHS);
        if target <= self.read {
            return false;
        }
        let portion_to = self.portion(today).to;
        self.read = target;
        if self.read >= portion_to {
            self.wird_days.mark(today);
        }
        if self.read >= TOTAL_AYAHS && self.finished.is_none() {
            self.finished = Some(today);
        }
        true
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct KhatmaState {
    #[serde(default)]
    pub(super) plan: Option<Plan>,
    #[serde(default)]
    pub(super) completed: u32,
}

pub(super) struct Khatma {
    pub(super) state: KhatmaState,
    path: PathBuf,
    pub(super) setup: Setup,
    pub(super) custom_days: u32,
    pub(super) save_failed: bool,
}

#[derive(Default)]
pub(super) enum Setup {
    #[default]
    Closed,
    Choosing,
    ConfirmRestart(u32),
}

impl Khatma {
    pub(super) fn new() -> Self {
        Self::load(super::cache_root().join("khatma.json"))
    }

    fn load(path: PathBuf) -> Self {
        let mut state: KhatmaState = load_json(&path);
        if let Some(plan) = state.plan.as_mut() {
            plan.roll_to(Self::today());
        }
        Self {
            state,
            path,
            setup: Setup::Closed,
            custom_days: 30,
            save_failed: false,
        }
    }

    pub(super) fn today() -> NaiveDate {
        Local::now().date_naive()
    }

    pub(super) fn start(&mut self, days: u32) {
        self.state.plan = Some(Plan::new(days, Self::today()));
        self.save();
    }

    pub(super) fn save(&mut self) {
        self.save_failed = save_json(&self.path, &self.state).is_err();
    }

    /// Records reading up to `(surah, ayah)` when within sequential range, or if `force` is set.
    /// Returns true when `state` changed.
    pub(super) fn record(&mut self, surah: usize, ayah: usize, force: bool) -> bool {
        let Some(plan) = self.state.plan.as_ref() else {
            return false;
        };
        if plan.finished.is_some() {
            return false;
        }
        let read_end = global_ayah(surah, ayah) + 1;
        if !force && read_end.saturating_sub(plan.read) > AUTO_ADVANCE_LIMIT {
            return false;
        }
        self.advance(read_end, Self::today())
    }

    /// Marks today's wird complete (e.g. when read from a physical Mushaf).
    pub(super) fn complete_today(&mut self) {
        let Some(plan) = self.state.plan.as_ref() else {
            return;
        };
        let today = Self::today();
        self.advance(plan.portion(today).to, today);
    }

    fn advance(&mut self, read_end: usize, today: NaiveDate) -> bool {
        let Some(plan) = self.state.plan.as_mut() else {
            return false;
        };
        if plan.finished.is_some() || !plan.advance_to(read_end, today) {
            return false;
        }
        if plan.finished.is_some() {
            self.state.completed = self.state.completed.saturating_add(1);
        }
        self.save();
        true
    }

    /// Returns `Some((surah, ayah))` if the active plan is > AUTO_ADVANCE_LIMIT behind `(surah, ayah)`.
    pub(super) fn far_jump_target(&self, surah: usize, ayah: usize) -> Option<(usize, usize)> {
        let plan = self.state.plan.as_ref()?;
        if plan.finished.is_some() {
            return None;
        }
        let read_end = global_ayah(surah, ayah) + 1;
        (read_end.saturating_sub(plan.read) > AUTO_ADVANCE_LIMIT).then_some((surah, ayah))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(d: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 11, d).unwrap()
    }

    #[test]
    fn surah_ayah_counts_sum_to_6236_and_roundtrip() {
        assert_eq!(SURAH_AYAHS.iter().sum::<usize>(), TOTAL_AYAHS);
        assert_eq!(ayah_at(0), (1, 1));
        assert_eq!(ayah_at(6), (1, 7));
        assert_eq!(ayah_at(7), (2, 1));
        assert_eq!(ayah_at(TOTAL_AYAHS - 1), (114, 6));
        for idx in [0, 6, 7, 292, 2000, 6235] {
            let (s, a) = ayah_at(idx);
            assert_eq!(global_ayah(s, a), idx);
        }
    }

    #[test]
    fn missed_day_redistributes_remaining_ayahs_across_days_left() {
        let d1 = day(1);
        let mut plan = Plan::new(30, d1);
        let p1 = plan.portion(d1);
        assert_eq!(p1.from, 0);
        assert_eq!(p1.to, 6236_usize.div_ceil(30)); // 208 ayahs

        // User misses day 1 completely and opens on day 2 (29 days left).
        let d2 = day(2);
        plan.roll_to(d2);
        let p2 = plan.portion(d2);
        assert_eq!(p2.from, 0);
        assert_eq!(p2.to, 6236_usize.div_ceil(29)); // 216 ayahs
        assert!(!plan.wird_done(d2));
    }

    #[test]
    fn reading_within_day_keeps_portion_bounds_and_updates_streak() {
        let d1 = day(1);
        let mut plan = Plan::new(30, d1);
        let p1 = plan.portion(d1);
        assert!(plan.advance_to(100, d1));
        // Portion bounds stay stable during the same day so progress bar advances cleanly.
        assert_eq!(plan.portion(d1), p1);
        assert!(!plan.wird_done(d1));

        assert!(plan.advance_to(p1.to, d1));
        assert!(plan.wird_done(d1));
        assert_eq!(plan.wird_days.streak(d1), 1);

        let d2 = day(2);
        plan.roll_to(d2);
        let p2 = plan.portion(d2);
        assert_eq!(p2.from, p1.to);
        assert!(plan.advance_to(p2.to, d2));
        assert_eq!(plan.wird_days.streak(d2), 2);
    }

    #[test]
    fn completing_khatma_marks_finished_and_persists_roundtrip() {
        let d1 = day(1);
        let mut state = KhatmaState {
            plan: Some(Plan::new(7, d1)),
            completed: 0,
        };
        let plan = state.plan.as_mut().unwrap();
        assert!(plan.advance_to(TOTAL_AYAHS, d1));
        assert_eq!(plan.finished, Some(d1));
        assert_eq!(plan.days_left(d1), 0);
        assert!((plan.percent() - 1.0).abs() < f32::EPSILON);

        let json = serde_json::to_vec(&state).unwrap();
        let restored: KhatmaState = serde_json::from_slice(&json).unwrap();
        assert_eq!(restored, state);
    }

    #[test]
    fn bookmarks_and_manual_completion_restore_progress_and_count_a_finish_once() {
        let path =
            std::env::temp_dir().join(format!("ad-quran-khatma-{}.json", std::process::id()));
        let mut khatma = Khatma::load(path.clone());
        khatma.start(30);
        assert!(!khatma.save_failed);

        let (surah, ayah) = ayah_at(AUTO_ADVANCE_LIMIT - 1);
        assert_eq!(khatma.far_jump_target(surah, ayah), None);
        assert!(khatma.record(surah, ayah, false));
        assert!(!khatma.record(1, 1, false));

        let (surah, ayah) = ayah_at(2 * AUTO_ADVANCE_LIMIT);
        assert_eq!(khatma.far_jump_target(surah, ayah), Some((surah, ayah)));
        assert!(!khatma.record(surah, ayah, false));
        let mut restored = Khatma::load(path.clone());
        assert_eq!(
            restored.state.plan.as_ref().unwrap().read,
            AUTO_ADVANCE_LIMIT
        );
        assert!(restored.record(surah, ayah, true));
        assert_eq!(
            restored.state.plan.as_ref().unwrap().next_ayah(),
            ayah_at(2 * AUTO_ADVANCE_LIMIT + 1)
        );

        restored.start(1);
        restored.complete_today();
        restored.complete_today();
        assert!(!restored.record(114, 6, true));
        let mut restored = Khatma::load(path.clone());
        assert_eq!(restored.state.completed, 1);
        assert!(restored.state.plan.as_ref().unwrap().finished.is_some());
        restored.start(15);
        assert_eq!(restored.state.completed, 1);
        assert_eq!(restored.state.plan.as_ref().unwrap().next_ayah(), (1, 1));
        assert!(!restored.save_failed);
        std::fs::remove_file(path).unwrap();
    }
}
