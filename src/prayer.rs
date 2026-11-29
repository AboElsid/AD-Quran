use chrono::{DateTime, NaiveDate, TimeZone, Timelike, Utc};
use chrono_tz::Tz;
use serde::{Deserialize, Serialize};
use std::io::Cursor;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

pub const ADHAN_AUDIO_URL: &str = "https://cdn.aladhan.com/audio/adhans/a1.mp3";

#[derive(Clone, Copy)]
pub struct CityPreset {
    pub ar: &'static str,
    pub city: &'static str,
    pub country: &'static str,
    pub method: u8,
}

pub const CITY_PRESETS: &[CityPreset] = &[
    CityPreset { ar: "القاهرة، مصر", city: "Cairo", country: "Egypt", method: 5 },
    CityPreset { ar: "الإسكندرية، مصر", city: "Alexandria", country: "Egypt", method: 5 },
    CityPreset { ar: "الجيزة، مصر", city: "Giza", country: "Egypt", method: 5 },
    CityPreset { ar: "المنصورة، مصر", city: "Mansoura", country: "Egypt", method: 5 },
    CityPreset { ar: "مكة المكرمة، السعودية", city: "Makkah", country: "Saudi Arabia", method: 4 },
    CityPreset { ar: "المدينة المنورة، السعودية", city: "Madinah", country: "Saudi Arabia", method: 4 },
    CityPreset { ar: "الرياض، السعودية", city: "Riyadh", country: "Saudi Arabia", method: 4 },
    CityPreset { ar: "جدة، السعودية", city: "Jeddah", country: "Saudi Arabia", method: 4 },
    CityPreset { ar: "الدمام، السعودية", city: "Dammam", country: "Saudi Arabia", method: 4 },
    CityPreset { ar: "دبي، الإمارات", city: "Dubai", country: "UAE", method: 16 },
    CityPreset { ar: "أبوظبي، الإمارات", city: "Abu Dhabi", country: "UAE", method: 16 },
    CityPreset { ar: "الدوحة، قطر", city: "Doha", country: "Qatar", method: 10 },
    CityPreset { ar: "الكويت، الكويت", city: "Kuwait City", country: "Kuwait", method: 9 },
    CityPreset { ar: "المنامة، البحرين", city: "Manama", country: "Bahrain", method: 8 },
    CityPreset { ar: "مسقط، عُمان", city: "Muscat", country: "Oman", method: 8 },
    CityPreset { ar: "عمّان، الأردن", city: "Amman", country: "Jordan", method: 3 },
    CityPreset { ar: "القدس، فلسطين", city: "Jerusalem", country: "Palestine", method: 3 },
    CityPreset { ar: "بيروت، لبنان", city: "Beirut", country: "Lebanon", method: 3 },
    CityPreset { ar: "دمشق، سوريا", city: "Damascus", country: "Syria", method: 3 },
    CityPreset { ar: "بغداد، العراق", city: "Baghdad", country: "Iraq", method: 3 },
    CityPreset { ar: "الرباط، المغرب", city: "Rabat", country: "Morocco", method: 3 },
    CityPreset { ar: "الدار البيضاء، المغرب", city: "Casablanca", country: "Morocco", method: 3 },
    CityPreset { ar: "الجزائر، الجزائر", city: "Algiers", country: "Algeria", method: 19 },
    CityPreset { ar: "تونس، تونس", city: "Tunis", country: "Tunisia", method: 18 },
    CityPreset { ar: "الخرطوم، السودان", city: "Khartoum", country: "Sudan", method: 5 },
    CityPreset { ar: "إسطنبول، تركيا", city: "Istanbul", country: "Turkey", method: 13 },
    CityPreset { ar: "لندن، بريطانيا", city: "London", country: "UK", method: 3 },
];

#[derive(Clone, Copy)]
pub struct MethodPreset {
    pub id: u8,
    pub name_ar: &'static str,
}

pub const METHOD_PRESETS: &[MethodPreset] = &[
    MethodPreset { id: 5, name_ar: "الهيئة المصرية العامة للمساحة" },
    MethodPreset { id: 4, name_ar: "جامعة أم القرى (مكة المكرمة)" },
    MethodPreset { id: 3, name_ar: "رابطة العالم الإسلامي" },
    MethodPreset { id: 16, name_ar: "دبي" },
    MethodPreset { id: 8, name_ar: "منطقة الخليج" },
    MethodPreset { id: 9, name_ar: "الكويت" },
    MethodPreset { id: 10, name_ar: "قطر" },
    MethodPreset { id: 18, name_ar: "تونس" },
    MethodPreset { id: 19, name_ar: "الجزائر" },
    MethodPreset { id: 13, name_ar: "رئاسة الشؤون الدينية (تركيا)" },
    MethodPreset { id: 2, name_ar: "الجمعية الإسلامية لأمريكا الشمالية" },
];

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Coordinates {
    latitude: f64,
    longitude: f64,
}

impl Coordinates {
    pub fn new(latitude: f64, longitude: f64) -> Option<Self> {
        if !(-90.0..=90.0).contains(&latitude) || !(-180.0..=180.0).contains(&longitude) {
            return None;
        }
        Some(Self {
            latitude: (latitude * 100.0).round() / 100.0,
            longitude: (longitude * 100.0).round() / 100.0,
        })
    }
}

#[derive(Clone)]
struct PrayerQuery {
    key: String,
    city: String,
    country: String,
    coordinates: Option<Coordinates>,
    method: u8,
}

impl PrayerQuery {
    fn new(settings: &crate::data::AppSettings) -> Self {
        let city = settings.prayer_city.trim().to_string();
        let country = settings.prayer_country.trim().to_string();
        let method = settings.prayer_method;
        let coordinates = settings
            .prayer_coordinates
            .and_then(|c| Coordinates::new(c.latitude, c.longitude));
        let key = match coordinates {
            Some(c) => format!("gps|{:.2}|{:.2}|{method}", c.latitude, c.longitude),
            None => format!("city|{city}|{country}|{method}"),
        };
        Self { key, city, country, coordinates, method }
    }

    fn fetch_day(
        &self,
        agent: &ureq::Agent,
        date: Option<NaiveDate>,
    ) -> Result<(PrayerDay, Tz), String> {
        let endpoint = if self.coordinates.is_some() { "timings" } else { "timingsByCity" };
        let mut url = format!("https://api.aladhan.com/v1/{endpoint}");
        if let Some(date) = date {
            url.push_str(&format!("/{}", date.format("%d-%m-%Y")));
        }
        let req = agent.get(&url).set("User-Agent", "AD-Quran/2.5")
            .query("method", &self.method.to_string())
            .query("iso8601", "true");
        let req = match self.coordinates {
            Some(c) => req
                .query("latitude", &format!("{:.2}", c.latitude))
                .query("longitude", &format!("{:.2}", c.longitude)),
            None => req.query("city", &self.city).query("country", &self.country),
        };
        let resp = req.call().map_err(|err| match err {
            ureq::Error::Status(400 | 404, _) => "تعذر العثور على الموقع. راجع اسم المدينة والدولة.".to_string(),
            _ => "تعذر الاتصال بخدمة المواقيت. حاول مرة أخرى.".to_string(),
        })?;
        let data = resp.into_json::<serde_json::Value>()
            .map_err(|_| "تعذر قراءة استجابة خدمة المواقيت.".to_string())?;
        let (day, zone) = parse_aladhan_day(&data)
            .ok_or_else(|| "تعذر قراءة مواقيت هذا الموقع.".to_string())?;
        if date.is_some_and(|date| day.date != date) {
            return Err("لم ترجع الخدمة مواقيت التاريخ المطلوب.".into());
        }
        Ok((day, zone))
    }

    fn fetch(self, cached: Option<PrayerSchedule>) -> Result<PrayerSchedule, String> {
        let agent = ureq::AgentBuilder::new().timeout(Duration::from_secs(10)).build();
        let mut schedule = if let Some(schedule) = cached {
            schedule
        } else {
            let (day, timezone) = self.fetch_day(&agent, None)?;
            PrayerSchedule { key: self.key.clone(), timezone, days: vec![day] }
        };
        let today = Utc::now().with_timezone(&schedule.timezone).date_naive();
        let tomorrow = today.succ_opt().unwrap();
        if schedule.day(today).is_none() {
            let (day, _) = self.fetch_day(&agent, Some(today))?;
            schedule.days.push(day);
        }
        if schedule.day(tomorrow).is_none() {
            if let Ok((day, _)) = self.fetch_day(&agent, Some(tomorrow)) {
                schedule.days.push(day);
            }
        }
        schedule.days.retain(|day| day.date >= today.pred_opt().unwrap() && day.date <= tomorrow);
        Ok(schedule)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PrayerEntry {
    key: String,
    pub name_ar: String,
    pub hour: u8,
    pub minute: u8,
    pub is_fard: bool,
    pub timestamp: i64,
}

impl PrayerEntry {
    pub fn time_12h_ar(&self) -> String {
        format_12h_ar(self.hour, self.minute)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PrayerDay {
    date: NaiveDate,
    pub hijri_ar: String,
    pub entries: Vec<PrayerEntry>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct PrayerSchedule {
    key: String,
    timezone: Tz,
    days: Vec<PrayerDay>,
}

#[derive(Clone, Debug)]
pub struct PrayerStatus {
    pub next_idx: usize,
    pub next_name_ar: String,
    pub next_time_ar: String,
    pub next_time_short: String,
    pub remaining_secs: u32,
    pub progress: f32,
    pub is_tomorrow: bool,
}

impl PrayerStatus {
    pub fn countdown_hms(&self) -> String {
        let total = self.remaining_secs;
        format!("{:02}:{:02}:{:02}", total / 3600, total / 60 % 60, total % 60)
    }

    pub fn countdown_hm(&self) -> String {
        let total_mins = self.remaining_secs.div_ceil(60);
        format!("{:02}:{:02}", total_mins / 60, total_mins % 60)
    }
}

pub struct PrayerSnapshot {
    pub day: PrayerDay,
    pub status: Option<PrayerStatus>,
    pub timestamp: i64,
}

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

    #[cfg(windows)]
    pub fn tick(&self) {
        self.0.lock().unwrap().tick(false);
    }
}

impl PrayerSchedule {
    fn day(&self, date: NaiveDate) -> Option<&PrayerDay> {
        self.days.iter().find(|day| day.date == date)
    }

    fn covers_today_and_tomorrow(&self, now: DateTime<Utc>) -> bool {
        let date = now.with_timezone(&self.timezone).date_naive();
        self.day(date).is_some() && date.succ_opt().and_then(|date| self.day(date)).is_some()
    }

    fn snapshot(&self, now: DateTime<Utc>) -> Option<PrayerSnapshot> {
        let date = now.with_timezone(&self.timezone).date_naive();
        let day = self.day(date)?;
        let timestamp = now.timestamp();
        let next_day = date.succ_opt().and_then(|date| self.day(date));
        let next_today = day.entries.iter().enumerate()
            .find(|(_, entry)| entry.is_fard && entry.timestamp > timestamp);
        let status = next_today.map(|(idx, entry)| (idx, entry, false)).or_else(|| {
            next_day?.entries.iter().enumerate().find(|(_, e)| e.is_fard)
                .map(|(idx, entry)| (idx, entry, true))
        }).map(|(idx, entry, is_tomorrow)| {
            let previous_day = date.pred_opt().and_then(|date| self.day(date));
            let previous = previous_day.into_iter().chain([day])
                .flat_map(|day| day.entries.iter())
                .filter(|e| e.is_fard && e.timestamp <= timestamp)
                .map(|e| e.timestamp).max()
                .or_else(|| self.timezone.from_local_datetime(&date.and_hms_opt(0, 0, 0)?).earliest()
                    .map(|time| time.timestamp()))
                .unwrap_or(timestamp);
            let span = (entry.timestamp - previous).max(1);
            PrayerStatus {
                next_idx: idx,
                next_name_ar: entry.name_ar.clone(),
                next_time_ar: entry.time_12h_ar(),
                next_time_short: format_12h_ar_short(entry.hour, entry.minute),
                remaining_secs: (entry.timestamp - timestamp).max(0) as u32,
                progress: ((timestamp - previous) as f32 / span as f32).clamp(0.0, 1.0),
                is_tomorrow,
            }
        });
        Some(PrayerSnapshot { day: day.clone(), status, timestamp })
    }
}

fn format_12h_ar(hour: u8, minute: u8) -> String {
    let suffix = if hour < 12 { "ص" } else { "م" };
    let h12 = (hour + 11) % 12 + 1;
    format!("{h12:02}:{minute:02} {suffix}")
}

fn format_12h_ar_short(hour: u8, minute: u8) -> String {
    format_12h_ar(hour, minute).trim_start_matches('0').to_string()
}

fn parse_aladhan_day(response: &serde_json::Value) -> Option<(PrayerDay, Tz)> {
    let data = response.get("data")?;
    let date = NaiveDate::parse_from_str(data["date"]["gregorian"]["date"].as_str()?, "%d-%m-%Y").ok()?;
    let timezone = data["meta"]["timezone"].as_str()?.parse::<Tz>().ok()?;
    let specs = [
        ("Fajr", "الفجر", true),
        ("Sunrise", "الشروق", false),
        ("Dhuhr", "الظهر", true),
        ("Asr", "العصر", true),
        ("Maghrib", "المغرب", true),
        ("Isha", "العشاء", true),
    ];

    let mut entries = Vec::with_capacity(specs.len());
    for (key, name_ar, is_fard) in specs {
        let time = DateTime::parse_from_rfc3339(data["timings"][key].as_str()?).ok()?;
        entries.push(PrayerEntry {
            key: key.to_string(),
            name_ar: name_ar.to_string(),
            hour: time.hour() as u8,
            minute: time.minute() as u8,
            is_fard,
            timestamp: time.timestamp(),
        });
    }

    let hijri = &data["date"]["hijri"];
    let hijri_ar = match (hijri["day"].as_str(), hijri["month"]["ar"].as_str(), hijri["year"].as_str()) {
        (Some(day), Some(month), Some(year)) => format!("{day} {month} {year} هـ"),
        _ => String::new(),
    };
    Some((PrayerDay { date, hijri_ar, entries }, timezone))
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
        self.schedule = self.cached.take().filter(|schedule| schedule.key == query.key);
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
                        let _ = std::fs::write(cache_path(), json);
                    }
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

        if !refresh && (self.schedule.as_ref().is_some_and(|s| s.covers_today_and_tomorrow(Utc::now()))
            || self.attempted_at.is_some_and(|at| at.elapsed() < Duration::from_secs(120))) {
            return;
        }
        let query = query.clone();
        let cached = if refresh { None } else { self.schedule.clone() };
        self.attempted_at = Some(Instant::now());
        self.error = None;
        let (sender, receiver) = mpsc::channel();
        self.request = Some(receiver);
        std::thread::spawn(move || {
            let _ = sender.send(query.fetch(cached));
        });
    }
}

pub struct PrayerManager {
    display: PrayerDisplay,
    last_adhan_key: String,
    adhan_playing: Arc<AtomicBool>,
    adhan_stop: Arc<AtomicBool>,
}

impl PrayerManager {
    pub fn new() -> Self {
        Self {
            display: PrayerDisplay::new(),
            last_adhan_key: String::new(),
            adhan_playing: Arc::new(AtomicBool::new(false)),
            adhan_stop: Arc::new(AtomicBool::new(false)),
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

    pub fn display(&self) -> PrayerDisplay {
        self.display.clone()
    }

    pub fn loading(&self) -> bool {
        self.display.0.lock().unwrap().request.is_some()
    }

    pub fn error_text(&self) -> Option<String> {
        self.display.0.lock().ok()?.error.clone()
    }

    pub fn check_adhan_trigger(&mut self) -> Option<String> {
        let feed = self.display.0.lock().ok()?;
        let schedule = feed.schedule.as_ref()?;
        let snapshot = schedule.snapshot(Utc::now())?;
        let entry = snapshot.day.entries.iter()
            .find(|e| e.is_fard && (0..=15).contains(&(snapshot.timestamp - e.timestamp)))?;
        let trigger = format!("{}|{}|{}", schedule.key, snapshot.day.date, entry.key);
        if self.last_adhan_key == trigger {
            return None;
        }
        self.last_adhan_key = trigger;
        Some(entry.name_ar.clone())
    }

    pub fn is_adhan_playing(&self) -> bool {
        self.adhan_playing.load(Ordering::Relaxed)
    }

    pub fn stop_adhan(&self) {
        self.adhan_stop.store(true, Ordering::SeqCst);
    }

    /// Play Makkah Adhan audio (cached locally after first download) on a dedicated background thread.
    pub fn play_adhan(&self) {
        if self.adhan_playing.swap(true, Ordering::SeqCst) {
            return;
        }
        self.adhan_stop.store(false, Ordering::SeqCst);
        let playing = self.adhan_playing.clone();
        let stop_flag = self.adhan_stop.clone();
        std::thread::spawn(move || {
            let path = crate::audio::audio_cache_path(ADHAN_AUDIO_URL);
            let bytes = if let Ok(b) = std::fs::read(&path) {
                if !b.is_empty() { Some(b) } else { None }
            } else {
                None
            }
            .or_else(|| {
                let agent = ureq::AgentBuilder::new()
                    .timeout_connect(Duration::from_secs(8))
                    .timeout_read(Duration::from_secs(15))
                    .build();
                let resp = agent.get(ADHAN_AUDIO_URL).set("User-Agent", "AD-Quran/2.5").call().ok()?;
                let mut buf = Vec::new();
                use std::io::Read;
                resp.into_reader().read_to_end(&mut buf).ok()?;
                if !buf.is_empty() {
                    let _ = std::fs::write(&path, &buf);
                    Some(buf)
                } else {
                    None
                }
            });

            if let Some(buf) = bytes {
                if !stop_flag.load(Ordering::Acquire) {
                    if let Ok((_stream, handle)) = rodio::OutputStream::try_default() {
                        if let Ok(dec) = rodio::Decoder::new(Cursor::new(buf)) {
                            if let Ok(sink) = rodio::Sink::try_new(&handle) {
                                sink.set_volume(0.9);
                                sink.append(dec);
                                while !sink.empty() {
                                    if stop_flag.load(Ordering::Acquire) {
                                        sink.stop();
                                        break;
                                    }
                                    std::thread::sleep(Duration::from_millis(120));
                                }
                            }
                        }
                    }
                }
            }
            playing.store(false, Ordering::SeqCst);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn cairo_day(day: u32, fajr: &str) -> (PrayerDay, Tz) {
        let date = format!("2026-11-{day:02}");
        let time = |time: &str| format!("{date}T{time}:00+02:00");
        parse_aladhan_day(&json!({
            "data": {
                "timings": {
                    "Fajr": time(fajr), "Sunrise": time("06:32"), "Dhuhr": time("11:43"),
                    "Asr": time("14:36"), "Maghrib": time("16:55"), "Isha": time("18:17")
                },
                "date": { "gregorian": { "date": format!("{day:02}-11-2026") } },
                "meta": { "timezone": "Africa/Cairo" }
            }
        })).unwrap()
    }

    #[test]
    fn countdown_uses_location_time_and_skips_sunrise() {
        let (today, timezone) = cairo_day(29, "05:00");
        let schedule = PrayerSchedule { key: "cairo".into(), timezone, days: vec![today] };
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
        let schedule = PrayerSchedule { key: "cairo".into(), timezone, days: vec![today, tomorrow] };
        let now = Utc.with_ymd_and_hms(2026, 11, 29, 21, 0, 0).unwrap();
        let status = schedule.snapshot(now).unwrap().status.unwrap();
        assert_eq!(status.next_name_ar, "الفجر");
        assert_eq!(status.next_time_short, "5:01 ص");
        assert_eq!(status.countdown_hm(), "06:01");
        assert!(status.is_tomorrow);
        let after_midnight = Utc.with_ymd_and_hms(2026, 11, 29, 22, 0, 0).unwrap();
        let snap = schedule.snapshot(after_midnight).unwrap();
        assert_eq!(snap.day.date, NaiveDate::from_ymd_opt(2026, 11, 30).unwrap());
        assert!(!snap.status.unwrap().is_tomorrow);
    }
}
