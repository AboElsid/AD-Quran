mod adhan;
mod calendar;
mod places;

use adhan::AdhanAudio;
use calendar::{PrayerQuery, PrayerSchedule};
pub use calendar::{PrayerSnapshot, PrayerStatus};
pub use places::{Coordinates, CITY_PRESETS, METHOD_PRESETS};
use chrono::Utc;
use std::path::PathBuf;
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

pub const ALERT_PRAYERS: [(&str, &str); 5] = [
    ("Fajr", "الفجر"),
    ("Dhuhr", "الظهر"),
    ("Asr", "العصر"),
    ("Maghrib", "المغرب"),
    ("Isha", "العشاء"),
];
pub const ALL_PRAYER_ALERTS: u8 = (1 << ALERT_PRAYERS.len()) - 1;

#[derive(Clone)]
pub struct PrayerDisplay(Arc<Mutex<PrayerFeed>>);

impl PrayerDisplay {
    fn new() -> Self {
        let cached = std::fs::read_to_string(cache_path()).ok()
            .and_then(|text| serde_json::from_str(&text).ok());
        Self(Arc::new(Mutex::new(PrayerFeed { cached, ..Default::default() })))
    }

    pub fn snapshot(&self) -> Option<PrayerSnapshot> {
        self.0.lock().ok()?.schedule.as_ref()?.snapshot(Utc::now())
    }

    pub fn recent_adhan(&self, last: &mut String, mask: u8) -> Option<&'static str> {
        let feed = self.0.lock().ok()?;
        let schedule = feed.schedule.as_ref()?;
        schedule.recent_adhan(Utc::now(), last, mask)
    }

    #[cfg(windows)]
    pub fn tick(&self) {
        self.0.lock().unwrap().tick(false);
    }
}

fn cache_path() -> PathBuf {
    crate::data::cache_root().join("prayer_schedule.json")
}

#[derive(Default)]
struct PrayerFeed {
    query: Option<PrayerQuery>,
    schedule: Option<PrayerSchedule>,
    cached: Option<PrayerSchedule>,
    request: Option<mpsc::Receiver<Result<PrayerSchedule, String>>>,
    attempted_at: Option<Instant>,
    error: Option<String>,
}

impl PrayerFeed {
    fn select(&mut self, query: PrayerQuery) {
        if self.query.as_ref().is_some_and(|current| current.key == query.key) {
            return;
        }
        self.schedule = self.cached.as_ref().filter(|schedule| schedule.key == query.key).cloned();
        self.query = Some(query);
        self.request = None;
        self.attempted_at = None;
        self.error = None;
    }

    fn tick(&mut self, refresh: bool) {
        let Some(query) = &self.query else { return; };
        if let Some(request) = &self.request {
            match request.try_recv() {
                Ok(Ok(schedule)) => {
                    if let Ok(json) = serde_json::to_string(&schedule) {
                        let path = cache_path();
                        let partial = path.with_extension(format!("{}.tmp", std::process::id()));
                        if std::fs::write(&partial, json).and_then(|_| std::fs::rename(&partial, path)).is_err() {
                            let _ = std::fs::remove_file(partial);
                        }
                    }
                    self.cached = Some(schedule.clone());
                    self.schedule = Some(schedule);
                    self.request = None;
                }
                Ok(Err(error)) => {
                    self.error = Some(error);
                    self.request = None;
                }
                Err(mpsc::TryRecvError::Empty) => return,
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.error = Some("تعذر تحديث المواقيت. حاول مرة أخرى.".into());
                    self.request = None;
                }
            }
        }

        if !refresh && (self.schedule.as_ref().is_some_and(|s| s.covers_offline_week(Utc::now()))
            || self.attempted_at.is_some_and(|at| at.elapsed() < Duration::from_secs(120))) {
            return;
        }
        let query = query.clone();
        let cached = self.schedule.clone();
        self.attempted_at = Some(Instant::now());
        self.error = None;
        let (sender, receiver) = mpsc::channel();
        self.request = Some(receiver);
        std::thread::spawn(move || {
            let _ = sender.send(query.fetch(cached, refresh));
        });
    }
}

pub struct PrayerManager {
    display: PrayerDisplay,
    last_adhan_key: String,
    adhan: AdhanAudio,
}

impl PrayerManager {
    pub fn new() -> Self {
        Self {
            display: PrayerDisplay::new(),
            last_adhan_key: String::new(),
            adhan: AdhanAudio::default(),
        }
    }

    pub fn sync(&self, settings: &crate::data::AppSettings, refresh: bool) {
        let mut feed = self.display.0.lock().unwrap();
        feed.select(PrayerQuery::new(settings));
        feed.tick(refresh);
    }

    pub fn snapshot(&self) -> Option<PrayerSnapshot> {
        self.display.snapshot()
    }

    pub fn cached_days(&self) -> usize {
        self.display.0.lock().ok().and_then(|feed| {
            feed.schedule.as_ref().map(|schedule| schedule.cached_days(Utc::now()))
        }).unwrap_or(0)
    }

    pub fn display(&self) -> PrayerDisplay {
        self.display.clone()
    }

    pub fn loading(&self) -> bool {
        self.display.0.lock().unwrap().request.is_some()
    }

    pub fn error_text(&self) -> Option<String> {
        self.display.0.lock().ok()?.error.clone()
    }

    pub fn check_adhan_trigger(&mut self, mask: u8) -> Option<&'static str> {
        self.display.recent_adhan(&mut self.last_adhan_key, mask)
    }

    pub fn is_adhan_playing(&self) -> bool {
        self.adhan.is_playing()
    }

    pub fn stop_adhan(&self) {
        self.adhan.stop();
    }

    pub fn play_adhan(&self) {
        self.adhan.play();
    }
}
