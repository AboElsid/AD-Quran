use super::denoise;
use rodio::Source;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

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
pub(super) struct EnhanceSource<S: Source<Item = f32>> {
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
    pub(super) fn new(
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
