#[cfg(test)]
mod tests;

use super::{Coordinates, ALERT_PRAYERS};
use chrono::{DateTime, Datelike, Days, NaiveDate, TimeZone, Timelike, Utc};
use chrono_tz::Tz;
use serde::{Deserialize, Serialize};
use std::time::Duration;

const OFFLINE_DAYS: u64 = 7;
const PREFETCH_DAYS: u64 = 14;

#[derive(Clone)]
pub(super) struct PrayerQuery {
    pub(super) key: String,
    city: String,
    country: String,
    coordinates: Option<Coordinates>,
    method: u8,
}

impl PrayerQuery {
    pub(super) fn new(settings: &crate::data::AppSettings) -> Self {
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
        Self {
            key,
            city,
            country,
            coordinates,
            method,
        }
    }

    fn fetch_day(
        &self,
        agent: &ureq::Agent,
        date: Option<NaiveDate>,
    ) -> Result<(PrayerDay, Tz), String> {
        let endpoint = if self.coordinates.is_some() {
            "timings"
        } else {
            "timingsByCity"
        };
        let mut url = format!("https://api.aladhan.com/v1/{endpoint}");
        if let Some(date) = date {
            url.push_str(&format!("/{}", date.format("%d-%m-%Y")));
        }
        let response = self.request(agent, &url)?;
        let (day, zone) = parse_aladhan_day(&response["data"])
            .ok_or_else(|| "تعذر قراءة مواقيت هذا الموقع.".to_string())?;
        if date.is_some_and(|date| day.date != date) {
            return Err("لم ترجع الخدمة مواقيت التاريخ المطلوب.".into());
        }
        Ok((day, zone))
    }

    fn request(&self, agent: &ureq::Agent, url: &str) -> Result<serde_json::Value, String> {
        let req = agent
            .get(url)
            .set("User-Agent", "AD-Quran/2.5")
            .query("method", &self.method.to_string())
            .query("iso8601", "true");
        let req = match self.coordinates {
            Some(c) => req
                .query("latitude", &format!("{:.2}", c.latitude))
                .query("longitude", &format!("{:.2}", c.longitude)),
            None => req
                .query("city", &self.city)
                .query("country", &self.country),
        };
        let resp = req.call().map_err(|err| match err {
            ureq::Error::Status(400 | 404, _) => {
                "تعذر العثور على الموقع. راجع اسم المدينة والدولة.".to_string()
            }
            _ => "تعذر الاتصال بخدمة المواقيت. حاول مرة أخرى.".to_string(),
        })?;
        resp.into_json::<serde_json::Value>()
            .map_err(|_| "تعذر قراءة استجابة خدمة المواقيت.".to_string())
    }

    fn fetch_month(
        &self,
        agent: &ureq::Agent,
        date: NaiveDate,
    ) -> Result<serde_json::Value, String> {
        let endpoint = if self.coordinates.is_some() {
            "calendar"
        } else {
            "calendarByCity"
        };
        self.request(
            agent,
            &format!(
                "https://api.aladhan.com/v1/{endpoint}/{}/{}",
                date.year(),
                date.month()
            ),
        )
    }

    pub(super) fn fetch(
        self,
        cached: Option<PrayerSchedule>,
        refresh: bool,
    ) -> Result<PrayerSchedule, String> {
        let agent = ureq::AgentBuilder::new()
            .timeout(Duration::from_secs(10))
            .build();
        let mut schedule = if let Some(schedule) = cached {
            schedule
        } else {
            let (day, timezone) = self.fetch_day(&agent, None)?;
            PrayerSchedule {
                key: self.key.clone(),
                timezone,
                days: vec![day],
            }
        };
        let today = Utc::now().with_timezone(&schedule.timezone).date_naive();
        let end = today.checked_add_days(Days::new(PREFETCH_DAYS)).unwrap();
        let start = today.pred_opt().unwrap();
        let mut months = vec![today];
        if (end.year(), end.month()) != (today.year(), today.month()) {
            months.push(end);
        }
        let mut calendar_error = None;
        for month in months {
            let missing = (0..=PREFETCH_DAYS).any(|offset| {
                let date = today.checked_add_days(Days::new(offset)).unwrap();
                date.month() == month.month() && schedule.day(date).is_none()
            });
            if refresh || missing {
                match self.fetch_month(&agent, month) {
                    Ok(response) => schedule.merge_calendar(&response, start, end),
                    Err(error) => calendar_error = Some(error),
                }
            }
        }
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
        if refresh {
            if let Some(error) = calendar_error {
                return Err(error);
            }
        }
        schedule
            .days
            .retain(|day| day.date >= start && day.date <= end);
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
pub(super) struct PrayerSchedule {
    pub(super) key: String,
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
        format!(
            "{:02}:{:02}:{:02}",
            total / 3600,
            total / 60 % 60,
            total % 60
        )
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

impl PrayerSchedule {
    fn day(&self, date: NaiveDate) -> Option<&PrayerDay> {
        self.days.iter().find(|day| day.date == date)
    }

    pub(super) fn recent_adhan(
        &self,
        now: DateTime<Utc>,
        last: &mut String,
        mask: u8,
    ) -> Option<&'static str> {
        let date = now.with_timezone(&self.timezone).date_naive();
        let entry = self.day(date)?.entries.iter().find(|entry| {
            entry.is_fard && (0..=15).contains(&(now.timestamp() - entry.timestamp))
        })?;
        let index = ALERT_PRAYERS
            .iter()
            .position(|(key, _)| *key == entry.key)?;
        let trigger = format!("{}|{}|{}", self.key, date, entry.key);
        if *last == trigger {
            return None;
        }
        *last = trigger;
        (mask & (1 << index) != 0).then_some(ALERT_PRAYERS[index].1)
    }

    pub(super) fn covers_offline_week(&self, now: DateTime<Utc>) -> bool {
        self.cached_days(now) as u64 > OFFLINE_DAYS
    }

    pub(super) fn cached_days(&self, now: DateTime<Utc>) -> usize {
        let date = now.with_timezone(&self.timezone).date_naive();
        (0..=PREFETCH_DAYS)
            .take_while(|offset| {
                date.checked_add_days(Days::new(*offset))
                    .and_then(|date| self.day(date))
                    .is_some()
            })
            .count()
    }

    fn merge_calendar(&mut self, response: &serde_json::Value, start: NaiveDate, end: NaiveDate) {
        let Some(days) = response["data"].as_array() else {
            return;
        };
        for (day, timezone) in days.iter().filter_map(parse_aladhan_day) {
            if timezone == self.timezone && (start..=end).contains(&day.date) {
                if let Some(previous) = self
                    .days
                    .iter_mut()
                    .find(|previous| previous.date == day.date)
                {
                    *previous = day;
                } else {
                    self.days.push(day);
                }
            }
        }
    }

    pub(super) fn snapshot(&self, now: DateTime<Utc>) -> Option<PrayerSnapshot> {
        let date = now.with_timezone(&self.timezone).date_naive();
        let day = self.day(date)?;
        let timestamp = now.timestamp();
        let next_day = date.succ_opt().and_then(|date| self.day(date));
        let next_today = day
            .entries
            .iter()
            .enumerate()
            .find(|(_, entry)| entry.is_fard && entry.timestamp > timestamp);
        let status = next_today
            .map(|(idx, entry)| (idx, entry, false))
            .or_else(|| {
                next_day?
                    .entries
                    .iter()
                    .enumerate()
                    .find(|(_, e)| e.is_fard)
                    .map(|(idx, entry)| (idx, entry, true))
            })
            .map(|(idx, entry, is_tomorrow)| {
                let previous_day = date.pred_opt().and_then(|date| self.day(date));
                let previous = previous_day
                    .into_iter()
                    .chain([day])
                    .flat_map(|day| day.entries.iter())
                    .filter(|e| e.is_fard && e.timestamp <= timestamp)
                    .map(|e| e.timestamp)
                    .max()
                    .or_else(|| {
                        self.timezone
                            .from_local_datetime(&date.and_hms_opt(0, 0, 0)?)
                            .earliest()
                            .map(|time| time.timestamp())
                    })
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
        Some(PrayerSnapshot {
            day: day.clone(),
            status,
            timestamp,
        })
    }
}

fn format_12h_ar(hour: u8, minute: u8) -> String {
    let suffix = if hour < 12 { "ص" } else { "م" };
    let h12 = (hour + 11) % 12 + 1;
    format!("{h12:02}:{minute:02} {suffix}")
}

fn format_12h_ar_short(hour: u8, minute: u8) -> String {
    format_12h_ar(hour, minute)
        .trim_start_matches('0')
        .to_string()
}

fn parse_aladhan_day(data: &serde_json::Value) -> Option<(PrayerDay, Tz)> {
    let date =
        NaiveDate::parse_from_str(data["date"]["gregorian"]["date"].as_str()?, "%d-%m-%Y").ok()?;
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
        let raw = data["timings"][key].as_str()?;
        let time = DateTime::parse_from_rfc3339(raw).ok().or_else(|| {
            let time =
                chrono::NaiveTime::parse_from_str(raw.split_whitespace().next()?, "%H:%M").ok()?;
            timezone
                .from_local_datetime(&date.and_time(time))
                .earliest()
                .map(|time| time.fixed_offset())
        })?;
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
    let hijri_ar = match (
        hijri["day"].as_str(),
        hijri["month"]["ar"].as_str(),
        hijri["year"].as_str(),
    ) {
        (Some(day), Some(month), Some(year)) => format!("{day} {month} {year} هـ"),
        _ => String::new(),
    };
    Some((
        PrayerDay {
            date,
            hijri_ar,
            entries,
        },
        timezone,
    ))
}
