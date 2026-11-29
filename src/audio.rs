use std::io::{self, Cursor, Read, Seek, SeekFrom};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};
use rodio::{Decoder, OutputStream, OutputStreamHandle, Sink, Source};

mod denoise;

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

pub fn download_offline(url: String) {
    let path = audio_cache_path(&url);
    if path.exists() { return; }
    std::thread::spawn(move || {
        if let Ok(resp) = ureq::get(&url).set("User-Agent", "AD-Quran/2.0").call() {
            let mut buf = Vec::new();
            if resp.into_reader().read_to_end(&mut buf).is_ok() && !buf.is_empty() {
                let _ = std::fs::write(&path, &buf);
            }
        }
    });
}

pub fn remove_offline(url: &str) {
    let _ = std::fs::remove_file(audio_cache_path(url));
}

/// Shared growable buffer for progressive HTTP MP3 streaming.
struct StreamState {
    data: Vec<u8>,
    total_len: Option<u64>,
    finished: bool,
    cancelled: bool,
}

struct StreamShared {
    state: Mutex<StreamState>,
    cvar: Condvar,
}

impl StreamShared {
    fn new(total_len: Option<u64>) -> Arc<Self> {
        let cap = total_len.map(|n| (n as usize).min(2 * 1024 * 1024)).unwrap_or(128 * 1024);
        Arc::new(Self {
            state: Mutex::new(StreamState {
                data: Vec::with_capacity(cap),
                total_len,
                finished: false,
                cancelled: false,
            }),
            cvar: Condvar::new(),
        })
    }

    fn cancel(&self) {
        if let Ok(mut st) = self.state.lock() {
            st.cancelled = true;
            self.cvar.notify_all();
        }
    }

    /// Waits until enough audio frames (past any ID3v2 header) are buffered, or stream ends/cancels.
    fn wait_prebuffer(&self, min_audio_bytes: usize) -> Option<(Vec<u8>, Option<u64>)> {
        let mut st = self.state.lock().ok()?;
        loop {
            if st.cancelled {
                return None;
            }
            let mut needed = min_audio_bytes;
            if st.data.len() >= 10 && &st.data[0..3] == b"ID3" {
                let id3_size = 10
                    + (((st.data[6] & 0x7f) as usize) << 21
                        | ((st.data[7] & 0x7f) as usize) << 14
                        | ((st.data[8] & 0x7f) as usize) << 7
                        | (st.data[9] & 0x7f) as usize);
                // Cap at 512 KB to avoid stalling on malformed/huge tags
                needed = (id3_size + 32 * 1024).min(512 * 1024).max(min_audio_bytes);
            }
            if st.data.len() >= needed || st.finished {
                if st.data.is_empty() {
                    return None;
                }
                let sample_len = st.data.len().min(needed + 16 * 1024);
                return Some((st.data[..sample_len].to_vec(), st.total_len));
            }
            st = self.cvar.wait(st).ok()?;
        }
    }
}

/// `Read + Seek` cursor over a progressively downloaded `StreamShared` buffer.
struct StreamReader {
    shared: Arc<StreamShared>,
    base_offset: usize,
    pos: usize,
}

impl StreamReader {
    fn new(shared: Arc<StreamShared>) -> Self {
        Self { shared, base_offset: 0, pos: 0 }
    }

    fn new_at(shared: Arc<StreamShared>, base_offset: usize) -> Self {
        Self { shared, base_offset, pos: base_offset }
    }
}

impl Read for StreamReader {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if out.is_empty() {
            return Ok(0);
        }
        let mut st = self.shared.state.lock().map_err(|_| io::Error::other("lock poisoned"))?;
        while self.pos >= st.data.len() && !st.finished && !st.cancelled {
            st = self.shared.cvar.wait(st).map_err(|_| io::Error::other("lock poisoned"))?;
        }
        if st.cancelled || self.pos >= st.data.len() {
            return Ok(0);
        }
        let avail = &st.data[self.pos..];
        let n = avail.len().min(out.len());
        out[..n].copy_from_slice(&avail[..n]);
        self.pos += n;
        Ok(n)
    }
}

impl Seek for StreamReader {
    fn seek(&mut self, from: SeekFrom) -> io::Result<u64> {
        let st = self.shared.state.lock().map_err(|_| io::Error::other("lock poisoned"))?;
        let base_off = self.base_offset as i64;
        let cur_virt = (self.pos as i64 - base_off).max(0);
        let virt: i64 = match from {
            SeekFrom::Start(n) => n as i64,
            SeekFrom::Current(d) => cur_virt + d,
            SeekFrom::End(d) => {
                let raw_len = st.total_len.unwrap_or(st.data.len() as u64) as i64;
                (raw_len - base_off).max(0) + d
            }
        };
        if virt < 0 {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "negative seek"));
        }
        self.pos = self.base_offset.saturating_add(virt as usize);
        Ok(virt as u64)
    }
}

/// 2nd-order Biquad IIR filter (Direct Form II Transposed).
#[derive(Clone, Copy)]
struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl Biquad {
    fn highpass(sr: f32, fc: f32, q: f32) -> Self {
        let w0 = 2.0 * std::f32::consts::PI * (fc / sr).clamp(0.0005, 0.45);
        let cos_w = w0.cos();
        let alpha = w0.sin() / (2.0 * q);
        let a0 = 1.0 + alpha;
        Self {
            b0: ((1.0 + cos_w) * 0.5) / a0,
            b1: -(1.0 + cos_w) / a0,
            b2: ((1.0 + cos_w) * 0.5) / a0,
            a1: (-2.0 * cos_w) / a0,
            a2: (1.0 - alpha) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn peaking(sr: f32, fc: f32, q: f32, gain_db: f32) -> Self {
        let a = 10.0_f32.powf(gain_db / 40.0);
        let w0 = 2.0 * std::f32::consts::PI * (fc / sr).clamp(0.0005, 0.45);
        let cos_w = w0.cos();
        let alpha = w0.sin() / (2.0 * q);
        let a0 = 1.0 + alpha / a;
        Self {
            b0: (1.0 + alpha * a) / a0,
            b1: (-2.0 * cos_w) / a0,
            b2: (1.0 - alpha * a) / a0,
            a1: (-2.0 * cos_w) / a0,
            a2: (1.0 - alpha / a) / a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }
}

struct VoiceFinish {
    rumble: Biquad,
    boxiness: Biquad,
    presence: Biquad,
    attack: f32,
    release: f32,
    envelope: f32,
    pause_attack: f32,
    pause_release: f32,
    reference_decay: f32,
    speech_reference: f32,
    pause_envelope: f32,
    pause_gain: f32,
}

impl VoiceFinish {
    fn new(sr: f32) -> Self {
        Self {
            rumble: Biquad::highpass(sr, 76.0, 0.707),
            boxiness: Biquad::peaking(sr, 365.0, 0.85, -2.4),
            presence: Biquad::peaking(sr, 2450.0, 0.95, 3.6),
            attack: 1.0 - (-1.0 / (0.008 * sr)).exp(),
            release: 1.0 - (-1.0 / (0.155 * sr)).exp(),
            envelope: 0.0,
            pause_attack: 1.0 - (-1.0 / (0.0015 * sr)).exp(),
            pause_release: 1.0 - (-1.0 / (0.019 * sr)).exp(),
            reference_decay: (-1.0 / (2.4 * sr)).exp(),
            speech_reference: 0.0,
            pause_envelope: 0.0,
            pause_gain: 1.0,
        }
    }

    fn reset(&mut self) {
        self.rumble.reset();
        self.boxiness.reset();
        self.presence.reset();
        self.envelope = 0.0;
        self.speech_reference = 0.0;
        self.pause_envelope = 0.0;
        self.pause_gain = 1.0;
    }

    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        let y = self.rumble.process(x);
        let y = self.boxiness.process(y);
        let y = self.presence.process(y);

        let level = y.abs();
        let speed = if level > self.envelope { self.attack } else { self.release };
        self.envelope += (level - self.envelope) * speed;
        self.speech_reference = (self.speech_reference * self.reference_decay).max(self.envelope);

        // Expand the last traces of noise in pauses, relative to the recording's own level.
        let pause_speed = if level > self.pause_envelope { self.pause_attack } else { self.pause_release };
        self.pause_envelope += (level - self.pause_envelope) * pause_speed;
        let pause_threshold = (self.speech_reference * 0.045).min(0.015);
        let signal_level = (self.pause_envelope + 0.25 * level) / pause_threshold.max(1.0e-5);
        let signal_level = signal_level.min(1.0);
        let pause_target = 0.28 + 0.72 * signal_level * signal_level;
        let pause_speed = if pause_target > self.pause_gain { self.pause_attack } else { self.pause_release };
        self.pause_gain += (pause_target - self.pause_gain) * pause_speed;

        let gain = if self.envelope > 0.23 {
            0.48 + (0.52 * 0.23) / self.envelope
        } else {
            1.0
        };
        let leveled = y * gain * self.pause_gain * 1.45;
        // Leave the quiet detail linear and round off only the loudest peaks.
        let excess = leveled.abs() - 0.78;
        if excess > 0.0 {
            (0.78 + 0.19 * excess / (0.19 + excess)).copysign(leveled)
        } else {
            leveled
        }
    }
}

pub const EQ_FREQS: [f32; 6] = [60.0, 150.0, 400.0, 1000.0, 2400.0, 15000.0];

/// Enhances fixed-format MP3 decoder samples while keeping the dry and wet paths aligned.
struct EnhanceSource<S: Source<Item = f32>> {
    inner: S,
    enabled: Arc<AtomicBool>,
    mono: Arc<AtomicBool>,
    eq_enabled: Arc<AtomicBool>,
    eq_gains: Arc<Mutex<[f32; 6]>>,
    eq_dirty: Arc<AtomicBool>,
    channels: usize,
    sr: f32,
    step: f32,
    ch_idx: usize,
    denoiser: denoise::Denoiser,
    voice_finish: Vec<VoiceFinish>,
    next_dry: Vec<f32>,
    ready_dry: Vec<f32>,
    ready_wet: Vec<f32>,
    read_pos: usize,
    input_ended: bool,
    eq_bands: Vec<[Biquad; 6]>,
    mix: f32,
    pending_r: Option<f32>,
}

impl<S: Source<Item = f32>> EnhanceSource<S> {
    fn new(
        inner: S,
        enabled: Arc<AtomicBool>,
        mono: Arc<AtomicBool>,
        eq_enabled: Arc<AtomicBool>,
        eq_gains: Arc<Mutex<[f32; 6]>>,
        eq_dirty: Arc<AtomicBool>,
    ) -> Self {
        let channels = (inner.channels() as usize).max(1);
        let sr = (inner.sample_rate() as f32).max(8000.0);
        let mix = if enabled.load(Ordering::Acquire) { 1.0 } else { 0.0 };
        let denoiser = denoise::Denoiser::new(sr, channels);
        let block_samples = denoiser.block_samples();
        let gains = eq_gains.lock().map(|g| *g).unwrap_or([0.0; 6]);
        let eq_bands = (0..channels).map(|_| Self::make_eq(sr, &gains)).collect();
        let step = 1.0 / (0.012 * sr);
        Self {
            inner,
            enabled,
            mono,
            eq_enabled,
            eq_gains,
            eq_dirty,
            channels,
            sr,
            step,
            ch_idx: 0,
            denoiser,
            voice_finish: (0..channels).map(|_| VoiceFinish::new(sr)).collect(),
            next_dry: Vec::with_capacity(block_samples),
            ready_dry: Vec::with_capacity(block_samples),
            ready_wet: vec![0.0; block_samples],
            read_pos: 0,
            input_ended: false,
            eq_bands,
            mix,
            pending_r: None,
        }
    }

    fn next_pair(&mut self) -> Option<(f32, f32)> {
        while self.read_pos == self.ready_dry.len() {
            std::mem::swap(&mut self.next_dry, &mut self.ready_dry);
            self.next_dry.clear();
            self.read_pos = 0;
            if !self.input_ended {
                for _ in 0..self.ready_wet.len() {
                    let Some(x) = self.inner.next() else {
                        self.input_ended = true;
                        break;
                    };
                    self.next_dry.push(x);
                }
            }
            if self.next_dry.is_empty() && self.ready_dry.is_empty() {
                return None;
            }
            self.denoiser.render(&self.next_dry, &mut self.ready_wet);
        }
        let pos = self.read_pos;
        self.read_pos += 1;
        Some((self.ready_dry[pos], self.ready_wet[pos]))
    }

    fn make_eq(sr: f32, gains: &[f32; 6]) -> [Biquad; 6] {
        [
            Biquad::peaking(sr, EQ_FREQS[0], 0.9, gains[0]),
            Biquad::peaking(sr, EQ_FREQS[1], 1.0, gains[1]),
            Biquad::peaking(sr, EQ_FREQS[2], 1.0, gains[2]),
            Biquad::peaking(sr, EQ_FREQS[3], 1.0, gains[3]),
            Biquad::peaking(sr, EQ_FREQS[4], 1.0, gains[4]),
            Biquad::peaking(sr, EQ_FREQS[5], 0.8, gains[5]),
        ]
    }

    #[inline]
    fn process_sample(&mut self, (dry, clean): (f32, f32), ch: usize) -> f32 {
        let wet = self.voice_finish[ch].process(clean);
        if ch == 0 {
            let want = if self.enabled.load(Ordering::Acquire) { 1.0 } else { 0.0 };
            self.mix += (want - self.mix).clamp(-self.step, self.step);
        }
        let mut y = if self.mix <= 0.0001 {
            dry
        } else if self.mix >= 0.9999 {
            wet
        } else {
            dry + (wet - dry) * self.mix
        };

        // 6-Band Real-Time Equalizer
        if self.eq_enabled.load(Ordering::Acquire) {
            if self.eq_dirty.swap(false, Ordering::AcqRel) {
                if let Ok(gains) = self.eq_gains.lock() {
                    let sr = self.sr;
                    for bands in &mut self.eq_bands {
                        for i in 0..6 {
                            let fresh = Biquad::peaking(sr, EQ_FREQS[i], if i == 5 { 0.8 } else { 1.0 }, gains[i]);
                            bands[i].b0 = fresh.b0;
                            bands[i].b1 = fresh.b1;
                            bands[i].b2 = fresh.b2;
                            bands[i].a1 = fresh.a1;
                            bands[i].a2 = fresh.a2;
                        }
                    }
                }
            }
            for b in &mut self.eq_bands[ch] {
                y = b.process(y);
            }
            y = y.clamp(-1.0, 1.0);
        }
        y
    }
}

impl<S: Source<Item = f32>> Iterator for EnhanceSource<S> {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if let Some(r) = self.pending_r.take() {
            return Some(r);
        }
        let pair = self.next_pair()?;
        if self.channels == 2 && self.ch_idx == 0 && self.mono.load(Ordering::Acquire) {
            let l = self.process_sample(pair, 0);
            let Some(right) = self.next_pair() else { return Some(l) };
            let r = self.process_sample(right, 1);
            let m = 0.5 * (l + r);
            self.pending_r = Some(m);
            return Some(m);
        }
        let ch = self.ch_idx;
        self.ch_idx = (self.ch_idx + 1) % self.channels;
        Some(self.process_sample(pair, ch))
    }
}

impl<S: Source<Item = f32>> Source for EnhanceSource<S> {
    fn current_frame_len(&self) -> Option<usize> { None }
    fn channels(&self) -> u16 { self.inner.channels() }
    fn sample_rate(&self) -> u32 { self.inner.sample_rate() }
    fn total_duration(&self) -> Option<Duration> { self.inner.total_duration() }
    fn try_seek(&mut self, pos: Duration) -> Result<(), rodio::source::SeekError> {
        self.inner.try_seek(pos)?;
        self.denoiser.reset();
        for voice in &mut self.voice_finish {
            voice.reset();
        }
        for bands in &mut self.eq_bands {
            for b in bands {
                b.reset();
            }
        }
        self.pending_r = None;
        self.ch_idx = 0;
        self.next_dry.clear();
        self.ready_dry.clear();
        self.input_ended = false;
        self.read_pos = 0;
        Ok(())
    }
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

    pub fn play_url(&mut self, url: String) {
        self.play_url_at(url, 0.0);
    }

    pub fn play_url_at(&mut self, url: String, start_secs: f32) {
        self.stop();
        let Some(handle) = self.handle.clone() else { return; };
        self.current_url = Some(url.clone());
        let gen = self.play_gen.fetch_add(1, Ordering::SeqCst) + 1;
        let play_gen = self.play_gen.clone();
        let sink_arc = self.sink.clone();
        let active_stream = self.active_stream.clone();
        let enhance = self.enhance.clone();
        let mono = self.mono.clone();
        let eq_enabled = self.eq_enabled.clone();
        let eq_gains = self.eq_gains.clone();
        let eq_dirty = self.eq_dirty.clone();
        let loading = self.loading.clone();
        let is_cached = self.is_cached.clone();
        let total_ms = self.total_ms.clone();
        let file_total_bytes = self.file_total_bytes.clone();
        let audio_start_byte = self.audio_start_byte.clone();
        let stream_start_byte = self.stream_start_byte.clone();
        let pos_offset_ms = self.pos_offset_ms.clone();
        total_ms.store(0, Ordering::SeqCst);
        file_total_bytes.store(0, Ordering::SeqCst);
        audio_start_byte.store(0, Ordering::SeqCst);
        stream_start_byte.store(0, Ordering::SeqCst);
        pos_offset_ms.store(0, Ordering::SeqCst);
        self.desired_paused.store(false, Ordering::SeqCst);
        let vol = if self.muted { 0.0 } else { self.volume };
        let spd = self.speed;
        loading.store(true, Ordering::SeqCst);
        self.started_at = Some(Instant::now());
        self.paused_elapsed = Duration::from_secs_f32(start_secs.max(0.0));

        std::thread::spawn(move || {
            let cache_path = audio_cache_path(&url);
            // 1) Fast path: already cached offline on disk
            if let Ok(buf) = std::fs::read(&cache_path) {
                if !buf.is_empty() {
                    if play_gen.load(Ordering::SeqCst) != gen {
                        return;
                    }
                    is_cached.store(true, Ordering::SeqCst);
                    file_total_bytes.store(buf.len() as u64, Ordering::SeqCst);
                    audio_start_byte.store(id3v2_size(&buf) as u64, Ordering::SeqCst);
                    let estimated = mp3_duration(&buf, Some(buf.len() as u64));
                    if let Ok(dec) = Decoder::new(Cursor::new(buf)) {
                        let dur = dec.total_duration().or(estimated);
                        total_ms.store(dur.map(|d| d.as_millis() as u64).unwrap_or(0), Ordering::SeqCst);
                        if let Ok(s) = Sink::try_new(&handle) {
                            s.set_volume(vol);
                            s.set_speed(spd);
                            let src = EnhanceSource::new(
                                dec.convert_samples::<f32>(),
                                enhance,
                                mono,
                                eq_enabled,
                                eq_gains,
                                eq_dirty,
                            );
                            s.append(src);
                            if start_secs > 0.0 {
                                let _ = s.try_seek(Duration::from_secs_f32(start_secs));
                            }
                            if play_gen.load(Ordering::SeqCst) == gen {
                                if let Ok(mut guard) = sink_arc.lock() {
                                    *guard = Some(Arc::new(s));
                                }
                            } else {
                                s.stop();
                            }
                        }
                    }
                    if play_gen.load(Ordering::SeqCst) == gen {
                        loading.store(false, Ordering::SeqCst);
                    }
                    return;
                }
            }

            // 2) Streaming path: start playback after buffering ~64 KB while downloading in background
            let agent = ureq::AgentBuilder::new()
                .timeout_connect(Duration::from_secs(10))
                .timeout_read(Duration::from_secs(20))
                .build();
            let resp = match agent.get(&url).set("User-Agent", "AD-Quran/2.0").call() {
                Ok(r) => r,
                Err(_) => {
                    if play_gen.load(Ordering::SeqCst) == gen {
                        loading.store(false, Ordering::SeqCst);
                    }
                    return;
                }
            };
            if play_gen.load(Ordering::SeqCst) != gen {
                return;
            }
            let content_len = resp
                .header("Content-Length")
                .and_then(|s| s.parse::<u64>().ok())
                .filter(|&n| n > 0);
            if let Some(n) = content_len {
                file_total_bytes.store(n, Ordering::SeqCst);
            }
            let shared = StreamShared::new(content_len);
            if let Ok(mut g) = active_stream.lock() {
                if let Some(old) = g.replace(shared.clone()) {
                    old.cancel();
                }
            }

            // Background chunk reader
            let dl_shared = shared.clone();
            let dl_gen = play_gen.clone();
            let dl_total_ms = total_ms.clone();
            let dl_file_bytes = file_total_bytes.clone();
            let mut reader = resp.into_reader();
            std::thread::spawn(move || {
                let mut chunk = [0u8; 16 * 1024];
                loop {
                    if dl_gen.load(Ordering::SeqCst) != gen {
                        dl_shared.cancel();
                        return;
                    }
                    match reader.read(&mut chunk) {
                        Ok(0) => break,
                        Ok(n) => {
                            if let Ok(mut st) = dl_shared.state.lock() {
                                if st.cancelled {
                                    return;
                                }
                                st.data.extend_from_slice(&chunk[..n]);
                                dl_shared.cvar.notify_all();
                            }
                        }
                        Err(_) => break,
                    }
                }
                if let Ok(mut st) = dl_shared.state.lock() {
                    if st.total_len.is_none() {
                        st.total_len = Some(st.data.len() as u64);
                        dl_file_bytes.store(st.data.len() as u64, Ordering::SeqCst);
                    }
                    if dl_gen.load(Ordering::SeqCst) == gen && dl_total_ms.load(Ordering::Relaxed) == 0 {
                        if let Some(d) = mp3_duration(&st.data, st.total_len) {
                            dl_total_ms.store(d.as_millis() as u64, Ordering::SeqCst);
                        }
                    }
                    st.finished = true;
                    dl_shared.cvar.notify_all();
                }
            });

            // Wait only for initial prebuffer (~64 KB) before starting playback!
            let Some((head, total_len)) = shared.wait_prebuffer(PREBUFFER_BYTES) else {
                if play_gen.load(Ordering::SeqCst) == gen {
                    loading.store(false, Ordering::SeqCst);
                }
                return;
            };
            if play_gen.load(Ordering::SeqCst) != gen {
                shared.cancel();
                return;
            }

            audio_start_byte.store(id3v2_size(&head) as u64, Ordering::SeqCst);
            let estimated = mp3_duration(&head, total_len);
            if let Some(d) = estimated {
                total_ms.store(d.as_millis() as u64, Ordering::SeqCst);
            }

            let stream_reader = StreamReader::new(shared.clone());
            if let Ok(dec) = Decoder::new(stream_reader) {
                if let Some(d) = dec.total_duration().or(estimated) {
                    total_ms.store(d.as_millis() as u64, Ordering::SeqCst);
                }
                if let Ok(s) = Sink::try_new(&handle) {
                    s.set_volume(vol);
                    s.set_speed(spd);
                    let src = EnhanceSource::new(
                        dec.convert_samples::<f32>(),
                        enhance,
                        mono,
                        eq_enabled,
                        eq_gains,
                        eq_dirty,
                    );
                    s.append(src);
                    if start_secs > 0.0 {
                        let _ = s.try_seek(Duration::from_secs_f32(start_secs));
                    }
                    if play_gen.load(Ordering::SeqCst) == gen {
                        if let Ok(mut guard) = sink_arc.lock() {
                            *guard = Some(Arc::new(s));
                        }
                    } else {
                        s.stop();
                        shared.cancel();
                    }
                }
            }
            if play_gen.load(Ordering::SeqCst) == gen {
                loading.store(false, Ordering::SeqCst);
            }
        });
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

    /// Jump to an exact timestamp in seconds without ever blocking the UI thread.
    /// Uses fast in-memory async `try_seek` when buffered/cached, or HTTP Range jump
    /// when seeking to an unbuffered part of a large streaming track.
    pub fn seek_secs(&mut self, secs: f32) {
        let total_s = self.total_ms.load(Ordering::Relaxed) as f32 / 1000.0;
        let clamped = if total_s > 0.0 { secs.clamp(0.0, (total_s - 0.5).max(0.0)) } else { secs.max(0.0) };
        let target_ms = (clamped * 1000.0) as u64;
        let target = Duration::from_secs_f32(clamped);

        self.seek_target_ms.store(target_ms, Ordering::SeqCst);
        self.seeking.store(true, Ordering::SeqCst);
        self.paused_elapsed = target;

        let sgen = self.seek_gen.fetch_add(1, Ordering::SeqCst) + 1;
        let file_bytes = self.file_total_bytes.load(Ordering::Relaxed);
        let audio_start = self.audio_start_byte.load(Ordering::Relaxed);
        let stream_start = self.stream_start_byte.load(Ordering::Relaxed);
        let cached = self.is_cached.load(Ordering::Relaxed);

        let est_byte = if total_s > 0.0 && file_bytes > audio_start {
            let frac = (clamped as f64 / total_s as f64).clamp(0.0, 0.998);
            audio_start + ((file_bytes - audio_start) as f64 * frac) as u64
        } else {
            0
        };

        // Check if target is already available in memory (cached on disk or buffered in RAM from byte 0)
        let buffered_in_ram = if cached {
            true
        } else if stream_start == 0 {
            self.active_stream.lock().ok().and_then(|g| {
                g.as_ref().map(|shared| {
                    shared.state.lock().ok().map(|st| {
                        st.finished || (est_byte > 0 && est_byte + 256 * 1024 <= st.data.len() as u64)
                    }).unwrap_or(false)
                })
            }).unwrap_or(false)
        } else {
            false
        };

        // Fast path: in-memory async seek on a background thread (never blocks UI!)
        if buffered_in_ram || self.current_url.is_none() || file_bytes == 0 || total_s <= 0.0 {
            let sink_opt = self.sink.lock().ok().and_then(|g| g.as_ref().cloned());
            let Some(sink) = sink_opt else {
                self.seeking.store(false, Ordering::SeqCst);
                return;
            };
            let pgen = self.play_gen.load(Ordering::SeqCst);
            let play_gen = self.play_gen.clone();
            let seek_gen = self.seek_gen.clone();
            let seeking = self.seeking.clone();
            std::thread::spawn(move || {
                if seek_gen.load(Ordering::SeqCst) != sgen || play_gen.load(Ordering::SeqCst) != pgen {
                    return;
                }
                let _ = sink.try_seek(target);
                if seek_gen.load(Ordering::SeqCst) == sgen && play_gen.load(Ordering::SeqCst) == pgen {
                    seeking.store(false, Ordering::SeqCst);
                }
            });
            return;
        }

        // Fast HTTP Range seek for unbuffered regions of long streaming MP3s
        let Some(url) = self.current_url.clone() else {
            self.seeking.store(false, Ordering::SeqCst);
            return;
        };
        let Some(handle) = self.handle.clone() else {
            self.seeking.store(false, Ordering::SeqCst);
            return;
        };

        let gen = self.play_gen.fetch_add(1, Ordering::SeqCst) + 1;
        // Cancel previous stream & stop previous sink immediately (non-blocking)
        if let Ok(mut g) = self.active_stream.lock() {
            if let Some(old) = g.take() {
                old.cancel();
            }
        }
        if let Ok(mut g) = self.sink.lock() {
            if let Some(old) = g.take() {
                old.stop();
            }
        }

        let use_range = est_byte > audio_start + 64 * 1024;
        let req_start_byte = if use_range { est_byte } else { 0 };
        self.stream_start_byte.store(req_start_byte, Ordering::SeqCst);
        self.pos_offset_ms.store(if use_range { target_ms } else { 0 }, Ordering::SeqCst);

        let play_gen = self.play_gen.clone();
        let sink_arc = self.sink.clone();
        let active_stream = self.active_stream.clone();
        let enhance = self.enhance.clone();
        let mono = self.mono.clone();
        let eq_enabled = self.eq_enabled.clone();
        let eq_gains = self.eq_gains.clone();
        let eq_dirty = self.eq_dirty.clone();
        let seeking = self.seeking.clone();
        let desired_paused = self.desired_paused.clone();
        let stream_start_byte = self.stream_start_byte.clone();
        let pos_offset_ms = self.pos_offset_ms.clone();
        let vol = if self.muted { 0.0 } else { self.volume };
        let spd = self.speed;

        std::thread::spawn(move || {
            let agent = ureq::AgentBuilder::new()
                .timeout_connect(Duration::from_secs(10))
                .timeout_read(Duration::from_secs(20))
                .build();
            let mut req = agent.get(&url).set("User-Agent", "AD-Quran/2.0");
            if use_range {
                req = req.set("Range", &format!("bytes={}-", req_start_byte));
            }
            let resp = match req.call() {
                Ok(r) => r,
                Err(_) => {
                    if play_gen.load(Ordering::SeqCst) == gen {
                        seeking.store(false, Ordering::SeqCst);
                    }
                    return;
                }
            };
            if play_gen.load(Ordering::SeqCst) != gen {
                return;
            }

            let is_partial = use_range && resp.status() == 206;
            if !is_partial {
                stream_start_byte.store(0, Ordering::SeqCst);
                pos_offset_ms.store(0, Ordering::SeqCst);
            }
            let content_len = resp
                .header("Content-Length")
                .and_then(|s| s.parse::<u64>().ok())
                .filter(|&n| n > 0);
            let shared = StreamShared::new(content_len);
            if let Ok(mut g) = active_stream.lock() {
                if let Some(old) = g.replace(shared.clone()) {
                    old.cancel();
                }
            }

            // Background chunk reader for the new stream
            let dl_shared = shared.clone();
            let dl_gen = play_gen.clone();
            let mut reader = resp.into_reader();
            std::thread::spawn(move || {
                let mut chunk = [0u8; 16 * 1024];
                loop {
                    if dl_gen.load(Ordering::SeqCst) != gen {
                        dl_shared.cancel();
                        return;
                    }
                    match reader.read(&mut chunk) {
                        Ok(0) => break,
                        Ok(n) => {
                            if let Ok(mut st) = dl_shared.state.lock() {
                                if st.cancelled {
                                    return;
                                }
                                st.data.extend_from_slice(&chunk[..n]);
                                dl_shared.cvar.notify_all();
                            }
                        }
                        Err(_) => break,
                    }
                }
                if let Ok(mut st) = dl_shared.state.lock() {
                    if st.total_len.is_none() {
                        st.total_len = Some(st.data.len() as u64);
                    }
                    st.finished = true;
                    dl_shared.cvar.notify_all();
                }
            });

            let Some((head, _)) = shared.wait_prebuffer(PREBUFFER_BYTES) else {
                if play_gen.load(Ordering::SeqCst) == gen {
                    seeking.store(false, Ordering::SeqCst);
                }
                return;
            };
            if play_gen.load(Ordering::SeqCst) != gen {
                shared.cancel();
                return;
            }

            let sync_off = if is_partial { find_mp3_sync(&head).unwrap_or(0) } else { 0 };
            let stream_reader = StreamReader::new_at(shared.clone(), sync_off);
            if let Ok(dec) = Decoder::new(stream_reader) {
                if let Ok(s) = Sink::try_new(&handle) {
                    s.set_volume(vol);
                    s.set_speed(spd);
                    if desired_paused.load(Ordering::Acquire) {
                        s.pause();
                    }
                    let src = EnhanceSource::new(
                        dec.convert_samples::<f32>(),
                        enhance,
                        mono,
                        eq_enabled,
                        eq_gains,
                        eq_dirty,
                    );
                    s.append(src);
                    if !is_partial && clamped > 1.0 {
                        let _ = s.try_seek(target);
                    }
                    if play_gen.load(Ordering::SeqCst) == gen {
                        if let Ok(mut guard) = sink_arc.lock() {
                            *guard = Some(Arc::new(s));
                        }
                    } else {
                        s.stop();
                        shared.cancel();
                    }
                }
            }
            if play_gen.load(Ordering::SeqCst) == gen {
                seeking.store(false, Ordering::SeqCst);
            }
        });
    }

    /// Jump to a position (0.0..=1.0).
    pub fn seek_frac(&mut self, frac: f32) {
        let total = self.total_ms.load(Ordering::Relaxed) as f32 / 1000.0;
        if total <= 0.0 { return; }
        self.seek_secs(total * frac.clamp(0.0, 1.0));
    }
}

/// Byte length of an ID3v2 header at the start of an MP3 buffer (0 if none).
fn id3v2_size(d: &[u8]) -> usize {
    if d.len() > 10 && &d[0..3] == b"ID3" {
        10 + (((d[6] & 0x7f) as usize) << 21
            | ((d[7] & 0x7f) as usize) << 14
            | ((d[8] & 0x7f) as usize) << 7
            | (d[9] & 0x7f) as usize)
    } else {
        0
    }
}

/// Parse an MPEG Layer III frame header and return `(ver, sr_idx, frame_len_bytes)`.
fn parse_mp3_frame_header(h: &[u8]) -> Option<(u8, usize, usize)> {
    if h.len() < 4 || h[0] != 0xFF || (h[1] & 0xE0) != 0xE0 {
        return None;
    }
    let ver = (h[1] >> 3) & 3;
    let layer = (h[1] >> 1) & 3;
    let br_idx = (h[2] >> 4) as usize;
    let sr_idx = ((h[2] >> 2) & 3) as usize;
    let padding = ((h[2] >> 1) & 1) as usize;
    if ver == 1 || layer != 1 || br_idx == 0 || br_idx == 15 || sr_idx == 3 {
        return None;
    }
    const BR1: [u32; 15] = [0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320];
    const BR2: [u32; 15] = [0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160];
    const SR1: [u32; 3] = [44100, 48000, 32000];
    let mpeg1 = ver == 3;
    let kbps = if mpeg1 { BR1[br_idx] } else { BR2[br_idx] };
    let sr = SR1[sr_idx] / if ver == 3 { 1 } else if ver == 2 { 2 } else { 4 };
    let coef = if mpeg1 { 144 } else { 72 };
    let frame_len = (coef * kbps * 1000 / sr) as usize + padding;
    if frame_len < 24 {
        return None;
    }
    Some((ver, sr_idx, frame_len))
}

/// Find the byte offset of the first verified MPEG Layer III frame sync (confirmed by a second consecutive frame).
fn find_mp3_sync(d: &[u8]) -> Option<usize> {
    let limit = d.len().saturating_sub(4).min(32 * 1024);
    for i in 0..limit {
        if let Some((ver, sr_idx, flen)) = parse_mp3_frame_header(&d[i..i + 4]) {
            let next = i + flen;
            if next + 4 <= d.len() {
                if let Some((v2, sr2, _)) = parse_mp3_frame_header(&d[next..next + 4]) {
                    if v2 == ver && sr2 == sr_idx {
                        return Some(i);
                    }
                }
            }
        }
    }
    // Fallback: single valid frame header if buffer is very short
    for i in 0..limit {
        if parse_mp3_frame_header(&d[i..i + 4]).is_some() {
            return Some(i);
        }
    }
    None
}

/// Cheap MP3 length estimate (VBR via Xing/Info frame count, or CBR from first frame + total_len).
fn mp3_duration(d: &[u8], total_len: Option<u64>) -> Option<Duration> {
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
                let file_len = total_len? as f64;
                let bytes = (file_len - i as f64).max(0.0);
                return Some(Duration::from_secs_f64(bytes * 8.0 / (kbps as f64 * 1000.0)));
            }
        }
        i += 1;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use rodio::buffer::SamplesBuffer;

    fn enhance_samples(samples: &[f32], channels: u16, rate: u32, enabled: bool) -> EnhanceSource<SamplesBuffer<f32>> {
        EnhanceSource::new(
            SamplesBuffer::new(channels, rate, samples.to_vec()),
            Arc::new(AtomicBool::new(enabled)),
            Arc::new(AtomicBool::new(false)),
            Arc::new(AtomicBool::new(false)),
            Arc::new(Mutex::new([0.0; 6])),
            Arc::new(AtomicBool::new(false)),
        )
    }

    #[test]
    fn enhancer_preserves_bypass_and_drains_buffer_after_seek() {
        let samples: Vec<_> = (0..8126).map(|i| (0.17 * i as f32).sin() * 0.13).collect();
        let rate = 16_000;
        let mut dry = enhance_samples(&samples, 2, rate, false);
        assert!(dry.by_ref().eq(samples.iter().copied()));

        let mut wet = enhance_samples(&samples, 2, rate, true);
        assert_eq!(wet.by_ref().take(83).count(), 83);
        wet.try_seek(Duration::from_millis(90)).unwrap();
        let offset = 90 * rate as usize * 2 / 1000;
        let expected = enhance_samples(&samples[offset..], 2, rate, true);
        assert!(wet.eq(expected));
    }

    #[test]
    fn enhancer_suppresses_stable_noise_and_keeps_sustained_voice_detail() {
        const RATE: u32 = 16_000;
        let mut seed = 1u32;
        let tone = |i: usize, hz: f32| (std::f32::consts::TAU * hz * i as f32 / RATE as f32).sin();
        let samples: Vec<_> = (0..RATE as usize * 7)
            .map(|i| {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let noise = 0.043 * (seed as f32 / u32::MAX as f32 * 2.0 - 1.0)
                    + 0.036 * tone(i, 50.0);
                if i < RATE as usize * 2 {
                    noise
                } else {
                    noise + 0.23 * tone(i, 210.0) + 0.065 * tone(i, 2100.0)
                }
            })
            .collect();
        let enhanced: Vec<_> = enhance_samples(&samples, 1, RATE, true).collect();
        assert_eq!(enhanced.len(), samples.len());
        assert!(enhanced.iter().all(|x| x.abs() <= 0.97));

        let noise = RATE as usize..RATE as usize * 2 - RATE as usize / 10;
        let power = |chunk: &[f32]| chunk.iter().map(|x| x * x).sum::<f32>();
        let noise_ratio = power(&enhanced[noise.clone()]) / power(&samples[noise]);
        assert!(noise_ratio < 0.45, "noise power ratio {noise_ratio:.3}");

        let voice = RATE as usize * 5..RATE as usize * 6;
        let amplitude = |chunk: &[f32], hz| {
            let projection = |phase_offset| {
                chunk.iter().enumerate().map(|(i, sample)| sample * tone(i + phase_offset, hz)).sum::<f32>()
            };
            let in_phase = projection(0);
            let quadrature = projection((RATE as f32 / (4.0 * hz)).round() as usize);
            in_phase.hypot(quadrature) * 2.0 / chunk.len() as f32
        };
        assert!(amplitude(&enhanced[voice.clone()], 210.0) > 0.16);
        assert!(amplitude(&enhanced[voice], 2100.0) > 0.06);
    }

    #[test]
    fn stream_reader_starts_without_waiting_for_eof() {
        let shared = StreamShared::new(Some(10 * 1024 * 1024));
        {
            let mut st = shared.state.lock().unwrap();
            st.data.extend_from_slice(&[0xAB; 1024]);
        }
        let mut r = StreamReader::new(shared.clone());
        let mut buf = [0u8; 512];
        let n = r.read(&mut buf).unwrap();
        assert_eq!(n, 512);
        assert_eq!(r.seek(SeekFrom::End(0)).unwrap(), 10 * 1024 * 1024);
        shared.cancel();
    }

    #[test]
    fn mp3_duration_handles_large_id3v2_tag() {
        // Build a fake 100 KB ID3v2 header followed by a valid MPEG1 Layer3 128kbps 44.1kHz frame header
        let tag_size: usize = 100_000;
        let mut data = vec![0u8; 10 + tag_size + 512];
        data[0..3].copy_from_slice(b"ID3");
        data[3] = 3; // ID3v2.3
        data[6] = ((tag_size >> 21) & 0x7f) as u8;
        data[7] = ((tag_size >> 14) & 0x7f) as u8;
        data[8] = ((tag_size >> 7) & 0x7f) as u8;
        data[9] = (tag_size & 0x7f) as u8;
        // MPEG1 (ver=3), Layer3 (layer=1), 128kbps (br_idx=9), 44100Hz (sr_idx=0)
        let f = 10 + tag_size;
        data[f] = 0xFF;
        data[f + 1] = 0xFB;
        data[f + 2] = 0x90;
        data[f + 3] = 0x00;

        let shared = StreamShared::new(Some(1_600_000 + (10 + tag_size) as u64));
        {
            let mut st = shared.state.lock().unwrap();
            st.data.extend_from_slice(&data);
            st.finished = true;
        }
        let (head, total) = shared.wait_prebuffer(PREBUFFER_BYTES).unwrap();
        let dur = mp3_duration(&head, total).expect("should detect duration past 100KB ID3v2");
        assert!((dur.as_secs() as i64 - 100).abs() <= 1, "expected ~100s, got {:?}", dur);
    }

    #[test]
    fn find_mp3_sync_aligns_past_partial_frame_and_virtual_reader_seeks() {
        // MPEG1 Layer3 128kbps 44100Hz padding=0 -> frame_len = 144 * 128000 / 44100 = 417 bytes
        let mut buf = vec![0x33u8; 77]; // leading partial frame garbage
        let frame_start = buf.len();
        for _ in 0..3 {
            let mut frame = vec![0x00u8; 417];
            frame[0] = 0xFF;
            frame[1] = 0xFB;
            frame[2] = 0x90;
            frame[3] = 0x00;
            buf.extend_from_slice(&frame);
        }
        assert_eq!(find_mp3_sync(&buf), Some(frame_start));

        let shared = StreamShared::new(Some(buf.len() as u64));
        {
            let mut st = shared.state.lock().unwrap();
            st.data.extend_from_slice(&buf);
            st.finished = true;
        }
        let mut r = StreamReader::new_at(shared, frame_start);
        let mut hdr = [0u8; 4];
        r.read_exact(&mut hdr).unwrap();
        assert_eq!(hdr, [0xFF, 0xFB, 0x90, 0x00]);
        assert_eq!(r.seek(SeekFrom::Start(0)).unwrap(), 0);
        assert_eq!(r.seek(SeekFrom::End(0)).unwrap(), (417 * 3) as u64);
    }
}
