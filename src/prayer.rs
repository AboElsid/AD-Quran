use serde::{Deserialize, Serialize};
use std::io::Cursor;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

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
    MethodPreset { id: 13, name_ar: "رئاسة الشؤون الدينية (تركيا)" },
    MethodPreset { id: 2, name_ar: "الجمعية الإسلامية لأمريكا الشمالية" },
];

#[derive(Clone, Copy, Debug)]
pub struct LocalNow {
    pub year: u16,
    pub month: u16,
    pub day: u16,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}

impl LocalNow {
    pub fn now() -> Self {
        #[cfg(windows)]
        {
            #[repr(C)]
            struct SystemTime {
                w_year: u16,
                w_month: u16,
                w_day_of_week: u16,
                w_day: u16,
                w_hour: u16,
                w_minute: u16,
                w_second: u16,
                w_milliseconds: u16,
            }
            extern "system" {
                fn GetLocalTime(lp: *mut SystemTime);
            }
            let mut st = SystemTime {
                w_year: 2026,
                w_month: 1,
                w_day_of_week: 0,
                w_day: 1,
                w_hour: 0,
                w_minute: 0,
                w_second: 0,
                w_milliseconds: 0,
            };
            unsafe { GetLocalTime(&mut st) };
            Self {
                year: st.w_year,
                month: st.w_month,
                day: st.w_day,
                hour: st.w_hour as u8,
                minute: st.w_minute as u8,
                second: st.w_second as u8,
            }
        }
        #[cfg(not(windows))]
        {
            let secs = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs();
            let sod = (secs % 86400) as u32;
            Self {
                year: 2026,
                month: 1,
                day: 1,
                hour: (sod / 3600) as u8,
                minute: ((sod % 3600) / 60) as u8,
                second: (sod % 60) as u8,
            }
        }
    }

    pub fn date_key(&self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }

    pub fn secs_since_midnight(&self) -> u32 {
        self.hour as u32 * 3600 + self.minute as u32 * 60 + self.second as u32
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PrayerEntry {
    pub key: String,
    pub name_ar: String,
    pub hour: u8,
    pub minute: u8,
    pub is_fard: bool,
}

impl PrayerEntry {
    pub fn secs_since_midnight(&self) -> u32 {
        self.hour as u32 * 3600 + self.minute as u32 * 60
    }

    pub fn time_12h_ar(&self) -> String {
        format_12h_ar(self.hour, self.minute)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PrayerDay {
    pub cache_key: String,
    pub hijri_ar: String,
    pub gregorian: String,
    pub entries: Vec<PrayerEntry>,
}

#[derive(Clone, Debug)]
pub struct PrayerStatus {
    pub next_idx: usize,
    pub next_name_ar: String,
    pub next_time_ar: String,
    pub remaining_secs: u32,
    pub progress: f32,
    pub is_tomorrow: bool,
}

impl PrayerStatus {
    pub fn countdown_hms(&self) -> String {
        let h = self.remaining_secs / 3600;
        let m = (self.remaining_secs % 3600) / 60;
        let s = self.remaining_secs % 60;
        format!("{:02}:{:02}:{:02}", h, m, s)
    }
}

pub fn format_12h_ar(hour: u8, minute: u8) -> String {
    let suffix = if hour < 12 { "ص" } else { "م" };
    let h12 = match hour % 12 {
        0 => 12,
        h => h,
    };
    format!("{:02}:{:02} {}", h12, minute, suffix)
}

fn parse_hhmm(raw: &str) -> Option<(u8, u8)> {
    let clean = raw.trim().split_whitespace().next()?;
    let mut parts = clean.split(':');
    let h: u8 = parts.next()?.parse().ok()?;
    let m: u8 = parts.next()?.parse().ok()?;
    if h < 24 && m < 60 {
        Some((h, m))
    } else {
        None
    }
}

pub fn parse_aladhan_json(body: &str, cache_key: String) -> Option<PrayerDay> {
    let v: serde_json::Value = serde_json::from_str(body).ok()?;
    let data = v.get("data")?;
    let t = data.get("timings")?;

    let specs = [
        ("Fajr", "الفجر", true),
        ("Sunrise", "الشروق", false),
        ("Dhuhr", "الظهر", true),
        ("Asr", "العصر", true),
        ("Maghrib", "المغرب", true),
        ("Isha", "العشاء", true),
    ];

    let mut entries = Vec::with_capacity(6);
    for (k, ar, is_fard) in specs {
        let raw = t.get(k)?.as_str()?;
        let (hour, minute) = parse_hhmm(raw)?;
        entries.push(PrayerEntry {
            key: k.to_string(),
            name_ar: ar.to_string(),
            hour,
            minute,
            is_fard,
        });
    }

    let hijri = data.get("date").and_then(|d| d.get("hijri"));
    let weekday_ar = hijri
        .and_then(|h| h.get("weekday"))
        .and_then(|w| w.get("ar"))
        .and_then(|s| s.as_str())
        .unwrap_or("");
    let h_day = hijri.and_then(|h| h.get("day")).and_then(|s| s.as_str()).unwrap_or("");
    let h_month = hijri
        .and_then(|h| h.get("month"))
        .and_then(|m| m.get("ar"))
        .and_then(|s| s.as_str())
        .unwrap_or("");
    let h_year = hijri.and_then(|h| h.get("year")).and_then(|s| s.as_str()).unwrap_or("");
    let hijri_ar = if !h_day.is_empty() && !h_month.is_empty() {
        format!("{} {} {} {} هـ", weekday_ar, h_day, h_month, h_year).trim().to_string()
    } else {
        String::new()
    };

    let gregorian = data
        .get("date")
        .and_then(|d| d.get("readable"))
        .and_then(|s| s.as_str())
        .unwrap_or("")
        .to_string();

    Some(PrayerDay {
        cache_key,
        hijri_ar,
        gregorian,
        entries,
    })
}

pub fn compute_status(day: &PrayerDay, now: LocalNow) -> Option<PrayerStatus> {
    if day.entries.is_empty() {
        return None;
    }
    let now_s = now.secs_since_midnight();
    for (i, e) in day.entries.iter().enumerate() {
        let target_s = e.secs_since_midnight();
        if target_s > now_s {
            let prev_s = if i > 0 {
                day.entries[i - 1].secs_since_midnight()
            } else {
                0
            };
            let span = target_s.saturating_sub(prev_s).max(1);
            let done = now_s.saturating_sub(prev_s);
            return Some(PrayerStatus {
                next_idx: i,
                next_name_ar: e.name_ar.clone(),
                next_time_ar: e.time_12h_ar(),
                remaining_secs: target_s - now_s,
                progress: (done as f32 / span as f32).clamp(0.0, 1.0),
                is_tomorrow: false,
            });
        }
    }
    // Past Isha -> countdown to tomorrow's Fajr
    let fajr = &day.entries[0];
    let isha_s = day.entries.last().map(|e| e.secs_since_midnight()).unwrap_or(0);
    let fajr_s = fajr.secs_since_midnight();
    let remaining = (86400 - now_s) + fajr_s;
    let total_night = (86400 - isha_s) + fajr_s;
    let done = now_s.saturating_sub(isha_s);
    Some(PrayerStatus {
        next_idx: 0,
        next_name_ar: fajr.name_ar.clone(),
        next_time_ar: fajr.time_12h_ar(),
        remaining_secs: remaining,
        progress: (done as f32 / total_night.max(1) as f32).clamp(0.0, 1.0),
        is_tomorrow: true,
    })
}

fn cache_path() -> PathBuf {
    crate::data::cache_root().join("prayer_cache.json")
}

fn url_encode_simple(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => out.push(b as char),
            b' ' => out.push_str("%20"),
            other => out.push_str(&format!("%{:02X}", other)),
        }
    }
    out
}

pub struct PrayerManager {
    pub day: Arc<Mutex<Option<PrayerDay>>>,
    pub loading: Arc<AtomicBool>,
    pub error: Arc<Mutex<Option<String>>>,
    active_key: String,
    last_adhan_key: String,
    adhan_playing: Arc<AtomicBool>,
    adhan_stop: Arc<AtomicBool>,
}

impl PrayerManager {
    pub fn new() -> Self {
        let cached: Option<PrayerDay> = std::fs::read_to_string(cache_path())
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok());
        Self {
            day: Arc::new(Mutex::new(cached)),
            loading: Arc::new(AtomicBool::new(false)),
            error: Arc::new(Mutex::new(None)),
            active_key: String::new(),
            last_adhan_key: String::new(),
            adhan_playing: Arc::new(AtomicBool::new(false)),
            adhan_stop: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn ensure_loaded(&mut self, city: &str, country: &str, method: u8) {
        let now = LocalNow::now();
        let key = format!("{}|{}|{}|{}", now.date_key(), city.trim(), country.trim(), method);
        if self.active_key == key {
            return;
        }
        // Already loaded from disk cache for this exact key?
        if let Ok(g) = self.day.lock() {
            if let Some(d) = g.as_ref() {
                if d.cache_key == key {
                    self.active_key = key;
                    return;
                }
            }
        }
        self.active_key = key.clone();
        self.fetch_async(city.trim().to_string(), country.trim().to_string(), method, key);
    }

    pub fn force_refresh(&mut self, city: &str, country: &str, method: u8) {
        let now = LocalNow::now();
        let key = format!("{}|{}|{}|{}", now.date_key(), city.trim(), country.trim(), method);
        self.active_key = key.clone();
        self.fetch_async(city.trim().to_string(), country.trim().to_string(), method, key);
    }

    fn fetch_async(&self, city: String, country: String, method: u8, key: String) {
        self.loading.store(true, Ordering::SeqCst);
        if let Ok(mut e) = self.error.lock() {
            *e = None;
        }
        let day_arc = self.day.clone();
        let loading = self.loading.clone();
        let err_arc = self.error.clone();
        std::thread::spawn(move || {
            let url = format!(
                "https://api.aladhan.com/v1/timingsByCity?city={}&country={}&method={}",
                url_encode_simple(&city),
                url_encode_simple(&country),
                method
            );
            let agent = ureq::AgentBuilder::new()
                .timeout_connect(Duration::from_secs(8))
                .timeout_read(Duration::from_secs(10))
                .build();
            match agent.get(&url).set("User-Agent", "AD-Quran/2.5").call() {
                Ok(resp) => match resp.into_string() {
                    Ok(body) => {
                        if let Some(parsed) = parse_aladhan_json(&body, key) {
                            if let Ok(json) = serde_json::to_string(&parsed) {
                                let _ = std::fs::write(cache_path(), json);
                            }
                            if let Ok(mut g) = day_arc.lock() {
                                *g = Some(parsed);
                            }
                        } else if let Ok(mut e) = err_arc.lock() {
                            *e = Some("تعذر قراءة مواقيت هذه المدينة — تأكد من اسم المدينة والدولة.".into());
                        }
                    }
                    Err(_) => {
                        if let Ok(mut e) = err_arc.lock() {
                            *e = Some("تعذر قراءة استجابة الخادم.".into());
                        }
                    }
                },
                Err(_) => {
                    if let Ok(mut e) = err_arc.lock() {
                        *e = Some("لا يوجد اتصال بالإنترنت لتحديث المواقيت.".into());
                    }
                }
            }
            loading.store(false, Ordering::SeqCst);
        });
    }

    pub fn snapshot(&self) -> Option<PrayerDay> {
        self.day.lock().ok().and_then(|g| g.clone())
    }

    pub fn error_text(&self) -> Option<String> {
        self.error.lock().ok().and_then(|g| g.clone())
    }

    /// Returns `Some(prayer_name_ar)` exactly once when the current local minute hits a fard prayer.
    pub fn check_adhan_trigger(&mut self) -> Option<String> {
        let now = LocalNow::now();
        let day = self.snapshot()?;
        for e in &day.entries {
            if !e.is_fard {
                continue;
            }
            if e.hour == now.hour && e.minute == now.minute && now.second <= 15 {
                let trig = format!("{}|{}", now.date_key(), e.key);
                if self.last_adhan_key != trig {
                    self.last_adhan_key = trig;
                    return Some(e.name_ar.clone());
                }
            }
        }
        None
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

    #[test]
    fn parses_aladhan_json_and_computes_countdown() {
        let sample = r#"{
            "code": 200,
            "data": {
                "timings": {
                    "Fajr": "05:00",
                    "Sunrise": "06:32",
                    "Dhuhr": "11:43",
                    "Asr": "14:36",
                    "Maghrib": "16:55",
                    "Isha": "18:17"
                },
                "date": {
                    "readable": "29 Nov 2026",
                    "hijri": {
                        "day": "19",
                        "weekday": { "ar": "الاحد" },
                        "month": { "ar": "جُمادى الآخرة" },
                        "year": "1448"
                    }
                }
            }
        }"#;
        let day = parse_aladhan_json(sample, "2026-11-29|Cairo|Egypt|5".into()).unwrap();
        assert_eq!(day.entries.len(), 6);
        assert_eq!(day.entries[3].name_ar, "العصر");
        assert_eq!(day.entries[3].time_12h_ar(), "02:36 م");

        let mid = LocalNow { year: 2026, month: 11, day: 29, hour: 12, minute: 0, second: 0 };
        let st = compute_status(&day, mid).unwrap();
        assert_eq!(st.next_name_ar, "العصر");
        assert_eq!(st.countdown_hms(), "02:36:00");
        assert!(!st.is_tomorrow);

        let late = LocalNow { year: 2026, month: 11, day: 29, hour: 23, minute: 0, second: 0 };
        let st2 = compute_status(&day, late).unwrap();
        assert_eq!(st2.next_name_ar, "الفجر");
        assert_eq!(st2.countdown_hms(), "06:00:00");
        assert!(st2.is_tomorrow);
    }
}
