use super::{LikedEpisode, LikedItem};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

pub fn cache_root() -> PathBuf {
    let dir = dirs::cache_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("AD-Quran");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BackupBundle {
    pub settings: AppSettings,
    pub liked: Vec<LikedItem>,
    pub liked_eps: Vec<LikedEpisode>,
    pub progress: HashMap<String, f32>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SavedTrack {
    Surah { rec_id: u32, num: usize },
    Podcast { pod_id: String, ep_idx: usize, title: String, url: String },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LastPlayback {
    pub track: SavedTrack,
    #[serde(default)]
    pub duration_secs: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AppSettings {
    pub enhance: bool,
    pub autoplay: bool,
    #[serde(default = "default_true")]
    pub discord_rpc: bool,
    #[serde(default)]
    pub last_rec_idx: usize,
    #[serde(default = "default_surah")]
    pub last_surah: usize,
    #[serde(default)]
    pub last_playback: Option<LastPlayback>,
    #[serde(default)]
    pub downloads: Vec<SavedTrack>,
    #[serde(default)]
    pub reading_position: Option<(usize, usize)>,
    #[serde(default)]
    pub mono: bool,
    #[serde(default)]
    pub eq_enabled: bool,
    #[serde(default = "default_eq")]
    pub eq_gains: [f32; 6],
    #[serde(default = "default_zoom")]
    pub zoom: f32,
    #[serde(default = "default_mushaf_size")]
    pub mushaf_size: f32,
    #[serde(default = "default_true")]
    pub show_now_panel: bool,
    #[serde(default = "default_true")]
    pub close_to_tray: bool,
    #[serde(default = "default_prayer_city")]
    pub prayer_city: String,
    #[serde(default = "default_prayer_country")]
    pub prayer_country: String,
    #[serde(default = "default_prayer_city_ar")]
    pub prayer_city_ar: String,
    #[serde(default = "default_prayer_method")]
    pub prayer_method: u8,
    #[serde(default)]
    pub prayer_coordinates: Option<crate::prayer::Coordinates>,
    #[serde(default)]
    pub prayer_taskbar: bool,
    #[serde(default)]
    pub prayer_taskbar_offset: u16,
    #[serde(default = "default_true")]
    pub prayer_adhan_alert: bool,
    #[serde(default = "default_prayer_alert_mask")]
    pub prayer_alert_mask: u8,
    #[serde(default)]
    pub prayer_adhan_audio: bool,
}

fn default_true() -> bool { true }
fn default_surah() -> usize { 18 }
fn default_eq() -> [f32; 6] { [0.0; 6] }
fn default_zoom() -> f32 { 1.0 }
fn default_mushaf_size() -> f32 { 32.0 }
fn default_prayer_city() -> String { "Cairo".into() }
fn default_prayer_country() -> String { "Egypt".into() }
fn default_prayer_city_ar() -> String { "القاهرة، مصر".into() }
fn default_prayer_method() -> u8 { 5 }
fn default_prayer_alert_mask() -> u8 { crate::prayer::ALL_PRAYER_ALERTS }

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            enhance: false,
            autoplay: true,
            discord_rpc: true,
            last_rec_idx: 0,
            last_surah: 18,
            last_playback: None,
            downloads: Vec::new(),
            reading_position: None,
            mono: false,
            eq_enabled: false,
            eq_gains: [0.0; 6],
            zoom: 1.0,
            mushaf_size: 32.0,
            show_now_panel: true,
            close_to_tray: true,
            prayer_city: default_prayer_city(),
            prayer_country: default_prayer_country(),
            prayer_city_ar: default_prayer_city_ar(),
            prayer_method: default_prayer_method(),
            prayer_coordinates: None,
            prayer_taskbar: false,
            prayer_taskbar_offset: 0,
            prayer_adhan_alert: true,
            prayer_alert_mask: default_prayer_alert_mask(),
            prayer_adhan_audio: false,
        }
    }
}

pub fn dir_size_bytes(dir: &std::path::Path) -> u64 {
    let Ok(rd) = std::fs::read_dir(dir) else { return 0; };
    let mut total = 0u64;
    for entry in rd.flatten() {
        let p = entry.path();
        if p.is_dir() {
            total += dir_size_bytes(&p);
        } else if let Ok(m) = entry.metadata() {
            total += m.len();
        }
    }
    total
}

pub fn format_size_mb(bytes: u64) -> String {
    if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    }
}

pub fn offline_audio_bytes() -> u64 {
    dir_size_bytes(&cache_root().join("audio_cache"))
}

pub fn clear_offline_audio() {
    let dir = cache_root().join("audio_cache");
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
}

pub fn temp_cache_bytes() -> u64 {
    let r = cache_root();
    dir_size_bytes(&r.join("img_cache"))
        + dir_size_bytes(&r.join("podcasts"))
        + dir_size_bytes(&r.join("surah_data"))
        + dir_size_bytes(&r.join("ayat_timing"))
}

pub fn load_settings() -> AppSettings {
    let p = cache_root().join("settings.json");
    std::fs::read_to_string(p).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}
pub fn save_settings(s: &AppSettings) {
    let p = cache_root().join("settings.json");
    if let Ok(j) = serde_json::to_string_pretty(s) { let _ = std::fs::write(p, j); }
}

pub fn load_liked() -> Vec<LikedItem> {
    let p = cache_root().join("liked.json");
    std::fs::read_to_string(p).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}
pub fn save_liked(items: &[LikedItem]) {
    let p = cache_root().join("liked.json");
    if let Ok(j) = serde_json::to_string_pretty(items) { let _ = std::fs::write(p, j); }
}

pub fn load_liked_episodes() -> Vec<LikedEpisode> {
    let p = cache_root().join("liked_episodes.json");
    std::fs::read_to_string(p).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}
pub fn save_liked_episodes(items: &[LikedEpisode]) {
    let p = cache_root().join("liked_episodes.json");
    if let Ok(j) = serde_json::to_string_pretty(items) { let _ = std::fs::write(p, j); }
}

pub fn load_progress() -> HashMap<String, f32> {
    let p = cache_root().join("progress.json");
    std::fs::read_to_string(p).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}
pub fn save_progress(map: &HashMap<String, f32>) {
    let p = cache_root().join("progress.json");
    if let Ok(j) = serde_json::to_string_pretty(map) { let _ = std::fs::write(p, j); }
}

pub fn backup_file_path() -> PathBuf {
    dirs::desktop_dir()
        .or_else(dirs::document_dir)
        .unwrap_or_else(cache_root)
        .join("AD-Quran-Backup.json")
}

pub fn export_backup(bundle: &BackupBundle) -> Result<PathBuf, String> {
    let path = backup_file_path();
    let json = serde_json::to_string_pretty(bundle).map_err(|e| e.to_string())?;
    std::fs::write(&path, json).map_err(|e| e.to_string())?;
    Ok(path)
}

pub fn import_backup() -> Result<(BackupBundle, PathBuf), String> {
    let path = backup_file_path();
    let s = std::fs::read_to_string(&path).map_err(|_| "لم يتم العثور على ملف AD-Quran-Backup.json على سطح المكتب".to_string())?;
    let b: BackupBundle = serde_json::from_str(&s).map_err(|_| "صيغة ملف النسخة الاحتياطية غير صالحة".to_string())?;
    Ok((b, path))
}
