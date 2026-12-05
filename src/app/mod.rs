mod azkar;
mod cards;
mod catalog;
mod khatma;
mod model;
mod navigation;
mod panels;
mod playback;
mod prayer_alerts;
mod prayer_view;
mod startup;
mod streak;
mod ui;
mod update;
mod views;

use crate::{audio, data, discord, location, mushaf, prayer, updater};
#[cfg(windows)]
use crate::{prayer_taskbar, tray};
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

use eframe::egui::{
    self, pos2, vec2, Align, Align2, Color32, CursorIcon, FontData, FontDefinitions, FontFamily, FontId, Id, Layout,
    Margin, Mesh, Painter, Pos2, Rect, Rounding, Sense, Shadow, Shape, Stroke, Vec2,
};

use audio::AudioEngine;
use model::{LyricsMode, Track, View};
use ui::*;
use data::{
    ar, ar_count, cache_root, export_backup, fetch_ayat_timing, fetch_podcast_episodes,
    fetch_surah_ayahs, format_size_mb, import_backup, load_liked, load_liked_episodes, load_progress, load_settings,
    offline_audio_bytes, save_liked, save_liked_episodes, save_progress, save_settings, surah_cover, temp_cache_bytes,
    AppSettings, AyahItem, AyahTiming, BackupBundle, Episode, ImageStore, LastPlayback, LikedEpisode, LikedItem, SavedTrack, PODCASTS, RECITERS,
    SURAHS,
};

const FONT_BYTES: &[u8] = include_bytes!("../ui/font.ttf");
const LOGO_SVG: &[u8] = include_bytes!("../../quran-logo.svg");
const GEOMETRIC_PATTERN: &[u8] = include_bytes!("../ui/geometric-pattern.png");

#[allow(dead_code)]
enum Art<'a> {
    Surah(usize, usize),
    Photo(&'a str, &'a str, bool),
    Heart,
}

enum CardArt<'a> {
    Surah(usize, Color32),
    Photo(&'a str, &'a str),
    Circle(&'a str, &'a str),
}

enum CardAction {
    Open,
    Play,
    Reciter,
}

struct AdQuranApp {
    view: View,
    search: String,
    active_rec: usize,
    selected_reciter_surah: Option<usize>,
    track: Option<Track>,
    repeat: bool,
    scrub: Option<f32>,
    settings: AppSettings,
    liked: Vec<LikedItem>,
    liked_eps: Vec<LikedEpisode>,
    progress: HashMap<String, f32>,
    last_prog_save: std::time::Instant,
    lyrics_mode: LyricsMode,
    ayah_cache: Arc<Mutex<HashMap<usize, Vec<AyahItem>>>>,
    ayah_loading: Arc<Mutex<HashMap<usize, bool>>>,
    timing_cache: Arc<Mutex<HashMap<(u32, usize), Vec<AyahTiming>>>>,
    timing_loading: Arc<Mutex<HashMap<(u32, usize), bool>>>,
    last_active_ayah: usize,
    backup_msg: Option<(String, bool)>,
    mushaf: mushaf::MushafRenderer,
    images: ImageStore,
    logo_tex: Option<egui::TextureHandle>,
    pattern_tex: Option<egui::TextureHandle>,
    now_panel_override: Option<bool>,
    audio: AudioEngine,
    downloads: audio::Downloads,
    discord: discord::DiscordRpc,
    updater: updater::Updater,
    show_update_notes: bool,
    sleep_until: Option<std::time::Instant>,
    azkar: azkar::Azkar,
    khatma: khatma::Khatma,
    pod_eps: Arc<Mutex<HashMap<String, Vec<Episode>>>>,
    pod_loading: Arc<Mutex<HashMap<String, bool>>>,
    prayer: prayer::PrayerManager,
    #[cfg(windows)]
    taskbar_prayer: Option<prayer_taskbar::PrayerTaskbar>,
    #[cfg(windows)]
    tray: Option<tray::Tray>,
    force_exit: bool,
    prayer_city_buf: String,
    prayer_country_buf: String,
    prayer_location_request: Option<location::LocationRequest>,
    prayer_location_error: Option<&'static str>,
    prayer_location_expanded: bool,
    adhan_banner: Option<(String, std::time::Instant)>,
    resume_after_adhan: bool,
    reading_surah: usize,
    reading_jump: Option<usize>,
    pending_khatma_mark: Option<(usize, usize)>,
}

pub(super) use startup::run;
