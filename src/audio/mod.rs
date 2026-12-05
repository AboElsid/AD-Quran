mod denoise;
mod dsp;
mod mp3;
mod offline;
mod play;
mod seek;
mod stream;
#[cfg(test)]
mod tests;

use dsp::EnhanceSource;
use mp3::{find_mp3_sync, id3v2_size, mp3_duration};
pub use offline::{Downloads, DownloadStatus};
use rodio::{Decoder, OutputStream, OutputStreamHandle, Sink, Source};
use std::io::{Cursor, Read};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use stream::{StreamReader, StreamShared};

/// Minimum bytes to buffer before starting playback (~64 KB ≈ 2–4 seconds of MP3).
const PREBUFFER_BYTES: usize = 64 * 1024;

pub fn audio_cache_path(url: &str) -> PathBuf {
    let dir = crate::data::cache_root().join("audio_cache");
    let _ = std::fs::create_dir_all(&dir);
    let mut h: u64 = 14695981039346656037;
    for b in url.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(1099511628211);
    }
    dir.join(format!("{:016x}.mp3", h))
}

pub struct AudioEngine {
    _stream: Option<OutputStream>,
    handle: Option<OutputStreamHandle>,
    sink: Arc<Mutex<Option<Arc<Sink>>>>,
    active_stream: Arc<Mutex<Option<Arc<StreamShared>>>>,
    current_url: Option<String>,
    play_gen: Arc<AtomicU64>,
    seek_gen: Arc<AtomicU64>,
    pub enhance: Arc<AtomicBool>,
    pub mono: Arc<AtomicBool>,
    pub eq_enabled: Arc<AtomicBool>,
    pub eq_gains: Arc<Mutex<[f32; 6]>>,
    pub eq_dirty: Arc<AtomicBool>,
    pub loading: Arc<AtomicBool>,
    pub seeking: Arc<AtomicBool>,
    desired_paused: Arc<AtomicBool>,
    is_cached: Arc<AtomicBool>,
    /// Track length in milliseconds (0 = unknown). Filled once headers are decoded.
    pub total_ms: Arc<AtomicU64>,
    /// Byte length of the full MP3 file (from HTTP Content-Length or cache).
    file_total_bytes: Arc<AtomicU64>,
    /// Byte offset where MP3 audio frames begin (past any ID3v2 tag).
    audio_start_byte: Arc<AtomicU64>,
    /// Starting byte offset of the active HTTP stream (0 = full stream from start).
    stream_start_byte: Arc<AtomicU64>,
    /// Base playback timestamp in ms when playing from an HTTP Range offset.
    pos_offset_ms: Arc<AtomicU64>,
    /// Target timestamp in ms while an async seek is in progress.
    seek_target_ms: Arc<AtomicU64>,
    pub volume: f32,
    pub speed: f32,
    pub muted: bool,
    pub started_at: Option<Instant>,
    pub paused_elapsed: Duration,
}

impl AudioEngine {
    pub fn new(enhance_on: bool, mono_on: bool, eq_on: bool, gains: [f32; 6]) -> Self {
        let (stream, handle) = match OutputStream::try_default() {
            Ok((s, h)) => (Some(s), Some(h)),
            Err(_) => (None, None),
        };
        Self {
            _stream: stream,
            handle,
            sink: Arc::new(Mutex::new(None)),
            active_stream: Arc::new(Mutex::new(None)),
            current_url: None,
            play_gen: Arc::new(AtomicU64::new(0)),
            seek_gen: Arc::new(AtomicU64::new(0)),
            enhance: Arc::new(AtomicBool::new(enhance_on)),
            mono: Arc::new(AtomicBool::new(mono_on)),
            eq_enabled: Arc::new(AtomicBool::new(eq_on)),
            eq_gains: Arc::new(Mutex::new(gains)),
            eq_dirty: Arc::new(AtomicBool::new(false)),
            loading: Arc::new(AtomicBool::new(false)),
            seeking: Arc::new(AtomicBool::new(false)),
            desired_paused: Arc::new(AtomicBool::new(false)),
            is_cached: Arc::new(AtomicBool::new(false)),
            total_ms: Arc::new(AtomicU64::new(0)),
            file_total_bytes: Arc::new(AtomicU64::new(0)),
            audio_start_byte: Arc::new(AtomicU64::new(0)),
            stream_start_byte: Arc::new(AtomicU64::new(0)),
            pos_offset_ms: Arc::new(AtomicU64::new(0)),
            seek_target_ms: Arc::new(AtomicU64::new(0)),
            volume: 0.9,
            speed: 1.0,
            muted: false,
            started_at: None,
            paused_elapsed: Duration::ZERO,
        }
    }

    /// True while initial buffering OR an asynchronous seek is in progress.
    pub fn is_loading(&self) -> bool {
        self.loading.load(Ordering::Relaxed) || self.seeking.load(Ordering::Relaxed)
    }

    pub fn set_eq_gains(&self, gains: [f32; 6]) {
        if let Ok(mut g) = self.eq_gains.lock() {
            *g = gains;
        }
        self.eq_dirty.store(true, Ordering::Release);
    }

    pub fn stop(&mut self) {
        self.play_gen.fetch_add(1, Ordering::SeqCst);
        self.seek_gen.fetch_add(1, Ordering::SeqCst);
        if let Ok(mut g) = self.active_stream.lock() {
            if let Some(st) = g.take() {
                st.cancel();
            }
        }
        if let Ok(mut g) = self.sink.lock() {
            if let Some(s) = g.take() {
                s.stop();
            }
        }
        self.loading.store(false, Ordering::SeqCst);
        self.seeking.store(false, Ordering::SeqCst);
        self.desired_paused.store(false, Ordering::SeqCst);
        self.is_cached.store(false, Ordering::SeqCst);
        self.started_at = None;
        self.paused_elapsed = Duration::ZERO;
        self.total_ms.store(0, Ordering::SeqCst);
        self.file_total_bytes.store(0, Ordering::SeqCst);
        self.audio_start_byte.store(0, Ordering::SeqCst);
        self.stream_start_byte.store(0, Ordering::SeqCst);
        self.pos_offset_ms.store(0, Ordering::SeqCst);
        self.seek_target_ms.store(0, Ordering::SeqCst);
    }

    pub fn is_paused(&self) -> bool {
        if self.seeking.load(Ordering::Relaxed) {
            return self.desired_paused.load(Ordering::Relaxed);
        }
        self.sink.lock().ok().and_then(|g| g.as_ref().map(|s| s.is_paused())).unwrap_or(true)
    }

    pub fn has_sink(&self) -> bool {
        self.sink.lock().is_ok_and(|sink| sink.is_some())
    }

    pub fn is_finished(&self) -> bool {
        if self.is_loading() { return false; }
        self.sink.lock().ok().and_then(|g| g.as_ref().map(|s| s.empty())).unwrap_or(false)
    }

    pub fn toggle_pause(&mut self) {
        if let Ok(g) = self.sink.lock() {
            if let Some(s) = g.as_ref() {
                if s.is_paused() {
                    s.play();
                    self.desired_paused.store(false, Ordering::SeqCst);
                    self.started_at = Some(Instant::now());
                } else {
                    s.pause();
                    self.desired_paused.store(true, Ordering::SeqCst);
                    if let Some(st) = self.started_at.take() {
                        self.paused_elapsed += st.elapsed();
                    }
                }
            }
        }
    }

    pub fn set_speed(&mut self, sp: f32) {
        self.speed = sp;
        if let Ok(g) = self.sink.lock() {
            if let Some(s) = g.as_ref() { s.set_speed(sp); }
        }
    }

    #[allow(dead_code)]
    pub fn cycle_speed(&mut self) {
        let next = if self.speed < 1.1 { 1.25 } else if self.speed < 1.4 { 1.5 } else { 1.0 };
        self.set_speed(next);
    }

    pub fn set_volume(&mut self, v: f32) {
        self.volume = v.clamp(0.0, 1.0);
        let eff = if self.muted { 0.0 } else { self.volume };
        if let Ok(g) = self.sink.lock() {
            if let Some(s) = g.as_ref() { s.set_volume(eff); }
        }
    }

    pub fn toggle_mute(&mut self) {
        self.muted = !self.muted;
        self.set_volume(self.volume);
    }

    pub fn total_secs(&self) -> u64 { self.total_ms.load(Ordering::Relaxed) / 1000 }

    pub fn elapsed_f32(&self) -> f32 {
        if self.seeking.load(Ordering::Relaxed) {
            return self.seek_target_ms.load(Ordering::Relaxed) as f32 / 1000.0;
        }
        if self.loading.load(Ordering::Relaxed) {
            return self.pos_offset_ms.load(Ordering::Relaxed) as f32 / 1000.0;
        }
        let base = self.pos_offset_ms.load(Ordering::Relaxed) as f32 / 1000.0;
        if let Ok(g) = self.sink.lock() {
            if let Some(s) = g.as_ref() {
                return base + s.get_pos().as_secs_f32();
            }
        }
        base
    }
}
