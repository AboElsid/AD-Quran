use std::io::Cursor;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use rodio::{Decoder, OutputStream, OutputStreamHandle, Sink, Source};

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

pub fn download_offline(url: String) {
    let path = audio_cache_path(&url);
    if path.exists() { return; }
    std::thread::spawn(move || {
        if let Ok(resp) = ureq::get(&url).set("User-Agent", "AD-Quran/2.0").call() {
            let mut buf = Vec::new();
            use std::io::Read;
            if resp.into_reader().read_to_end(&mut buf).is_ok() && !buf.is_empty() {
                let _ = std::fs::write(&path, &buf);
            }
        }
    });
}

pub fn remove_offline(url: &str) {
    let _ = std::fs::remove_file(audio_cache_path(url));
}

/// Real-time audio enhancer for old recordings (High-pass + Low-pass + Presence + Soft Limiter).
struct EnhanceSource<S: Source<Item = f32>> {
    inner: S,
    enabled: Arc<AtomicBool>,
    hp_prev_x: f32,
    hp_prev_y: f32,
    lp_prev_y: f32,
}

impl<S: Source<Item = f32>> EnhanceSource<S> {
    fn new(inner: S, enabled: Arc<AtomicBool>) -> Self {
        Self { inner, enabled, hp_prev_x: 0.0, hp_prev_y: 0.0, lp_prev_y: 0.0 }
    }
}

impl<S: Source<Item = f32>> Iterator for EnhanceSource<S> {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        let x = self.inner.next()?;
        if !self.enabled.load(Ordering::Relaxed) {
            return Some(x);
        }
        // Simple 1-pole high-pass (~85Hz) to cut rumble/hum
        let hp = 0.985 * (self.hp_prev_y + x - self.hp_prev_x);
        self.hp_prev_x = x;
        self.hp_prev_y = hp;
        // 1-pole low-pass (~7.5kHz) to cut tape hiss
        let lp = self.lp_prev_y + 0.55 * (hp - self.lp_prev_y);
        self.lp_prev_y = lp;
        // Gentle vocal gain + soft tanh limiter
        let boosted = (lp * 1.35).tanh();
        Some(boosted)
    }
}

impl<S: Source<Item = f32>> Source for EnhanceSource<S> {
    fn current_frame_len(&self) -> Option<usize> { self.inner.current_frame_len() }
    fn channels(&self) -> u16 { self.inner.channels() }
    fn sample_rate(&self) -> u32 { self.inner.sample_rate() }
    fn total_duration(&self) -> Option<Duration> { self.inner.total_duration() }
    fn try_seek(&mut self, pos: Duration) -> Result<(), rodio::source::SeekError> {
        self.hp_prev_x = 0.0;
        self.hp_prev_y = 0.0;
        self.lp_prev_y = 0.0;
        self.inner.try_seek(pos)
    }
}

pub struct AudioEngine {
    _stream: Option<OutputStream>,
    handle: Option<OutputStreamHandle>,
    sink: Arc<Mutex<Option<Sink>>>,
    pub enhance: Arc<AtomicBool>,
    pub loading: Arc<AtomicBool>,
    /// Track length in milliseconds (0 = unknown). Filled once the file is decoded.
    pub total_ms: Arc<AtomicU64>,
    pub volume: f32,
    pub speed: f32,
    pub muted: bool,
    pub started_at: Option<Instant>,
    pub paused_elapsed: Duration,
}

impl AudioEngine {
    pub fn new(enhance_on: bool) -> Self {
        let (stream, handle) = match OutputStream::try_default() {
            Ok((s, h)) => (Some(s), Some(h)),
            Err(_) => (None, None),
        };
        Self {
            _stream: stream,
            handle,
            sink: Arc::new(Mutex::new(None)),
            enhance: Arc::new(AtomicBool::new(enhance_on)),
            loading: Arc::new(AtomicBool::new(false)),
            total_ms: Arc::new(AtomicU64::new(0)),
            volume: 0.9,
            speed: 1.0,
            muted: false,
            started_at: None,
            paused_elapsed: Duration::ZERO,
        }
    }

    pub fn play_url(&mut self, url: String) {
        self.stop();
        let Some(handle) = self.handle.clone() else { return; };
        let sink_arc = self.sink.clone();
        let enhance = self.enhance.clone();
        let loading = self.loading.clone();
        let total_ms = self.total_ms.clone();
        total_ms.store(0, Ordering::SeqCst);
        let vol = if self.muted { 0.0 } else { self.volume };
        let spd = self.speed;
        loading.store(true, Ordering::SeqCst);
        self.started_at = Some(Instant::now());
        self.paused_elapsed = Duration::ZERO;

        std::thread::spawn(move || {
            let cache_path = audio_cache_path(&url);
            let buf = std::fs::read(&cache_path).ok().filter(|b| !b.is_empty()).unwrap_or_else(|| {
                let mut b = Vec::new();
                if let Ok(resp) = ureq::get(&url).set("User-Agent", "AD-Quran/2.0").call() {
                    use std::io::Read;
                    let _ = resp.into_reader().read_to_end(&mut b);
                }
                b
            });
            loading.store(false, Ordering::SeqCst);
            if buf.is_empty() { return; }
            let estimated = mp3_duration(&buf);
            if let Ok(dec) = Decoder::new(Cursor::new(buf)) {
                let dur = dec.total_duration().or(estimated);
                total_ms.store(dur.map(|d| d.as_millis() as u64).unwrap_or(0), Ordering::SeqCst);
                if let Ok(s) = Sink::try_new(&handle) {
                    s.set_volume(vol);
                    s.set_speed(spd);
                    let src = EnhanceSource::new(dec.convert_samples::<f32>(), enhance);
                    s.append(src);
                    if let Ok(mut guard) = sink_arc.lock() {
                        *guard = Some(s);
                    }
                }
            }
        });
    }

    pub fn stop(&mut self) {
        if let Ok(mut g) = self.sink.lock() {
            if let Some(s) = g.take() { s.stop(); }
        }
        self.started_at = None;
        self.paused_elapsed = Duration::ZERO;
        self.total_ms.store(0, Ordering::SeqCst);
    }

    pub fn is_paused(&self) -> bool {
        self.sink.lock().ok().and_then(|g| g.as_ref().map(|s| s.is_paused())).unwrap_or(true)
    }

    pub fn is_finished(&self) -> bool {
        if self.loading.load(Ordering::Relaxed) { return false; }
        self.sink.lock().ok().and_then(|g| g.as_ref().map(|s| s.empty())).unwrap_or(false)
    }

    pub fn toggle_pause(&mut self) {
        if let Ok(g) = self.sink.lock() {
            if let Some(s) = g.as_ref() {
                if s.is_paused() {
                    s.play();
                    self.started_at = Some(Instant::now());
                } else {
                    s.pause();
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
        if self.loading.load(Ordering::Relaxed) { return 0.0; }
        if let Ok(g) = self.sink.lock() {
            if let Some(s) = g.as_ref() {
                return s.get_pos().as_secs_f32();
            }
        }
        0.0
    }

    /// Jump to a position (0.0..=1.0).
    pub fn seek_frac(&mut self, frac: f32) {
        let total = self.total_ms.load(Ordering::Relaxed) as f32 / 1000.0;
        if total <= 0.0 { return; }
        let target = Duration::from_secs_f32((total * frac.clamp(0.0, 1.0)).max(0.0));
        if let Ok(g) = self.sink.lock() {
            if let Some(s) = g.as_ref() {
                if s.try_seek(target).is_ok() {
                    self.paused_elapsed = target;
                    self.started_at = if s.is_paused() { None } else { Some(Instant::now()) };
                }
            }
        }
    }
}


/// Cheap MP3 length estimate (CBR from the first frame, or VBR via the Xing/Info frame count).
fn mp3_duration(d: &[u8]) -> Option<Duration> {
    let mut off = 0usize;
    if d.len() > 10 && &d[0..3] == b"ID3" {
        off = 10 + (((d[6] & 0x7f) as usize) << 21 | ((d[7] & 0x7f) as usize) << 14 | ((d[8] & 0x7f) as usize) << 7 | (d[9] & 0x7f) as usize);
    }
    let mut i = off;
    while i + 4 < d.len() && i < off + 65536 {
        if d[i] == 0xFF && (d[i + 1] & 0xE0) == 0xE0 {
            let ver = (d[i + 1] >> 3) & 3;
            let layer = (d[i + 1] >> 1) & 3;
            let br_idx = (d[i + 2] >> 4) as usize;
            let sr_idx = ((d[i + 2] >> 2) & 3) as usize;
            if ver != 1 && layer == 1 && br_idx != 0 && br_idx != 15 && sr_idx != 3 {
                const BR1: [u32; 15] = [0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320];
                const BR2: [u32; 15] = [0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160];
                const SR1: [u32; 3] = [44100, 48000, 32000];
                let mpeg1 = ver == 3;
                let kbps = if mpeg1 { BR1[br_idx] } else { BR2[br_idx] };
                let sr = SR1[sr_idx] / if ver == 3 { 1 } else if ver == 2 { 2 } else { 4 };
                let spf = if mpeg1 { 1152.0 } else { 576.0 };
                // VBR header?
                let end = (i + 4 + 64).min(d.len());
                if let Some(pos) = d[i..end].windows(4).position(|w| w == b"Xing" || w == b"Info") {
                    let h = i + pos;
                    if h + 12 <= d.len() && d[h + 7] & 1 == 1 {
                        let frames = u32::from_be_bytes([d[h + 8], d[h + 9], d[h + 10], d[h + 11]]) as f64;
                        return Some(Duration::from_secs_f64(frames * spf / sr as f64));
                    }
                }
                let bytes = (d.len() - i) as f64;
                return Some(Duration::from_secs_f64(bytes * 8.0 / (kbps as f64 * 1000.0)));
            }
        }
        i += 1;
    }
    None
}
