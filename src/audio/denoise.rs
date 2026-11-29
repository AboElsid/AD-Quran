use realfft::{num_complex::Complex32, ComplexToReal, RealFftPlanner, RealToComplex};
use std::sync::Arc;

const NOISE_WINDOWS: usize = 8;

struct NoiseBin {
    power: f32,
    minima: [f32; NOISE_WINDOWS],
    noise: f32,
    gain: f32,
}

impl Default for NoiseBin {
    fn default() -> Self {
        Self {
            power: 0.0,
            minima: [f32::INFINITY; NOISE_WINDOWS],
            noise: 0.0,
            gain: 1.0,
        }
    }
}

struct Channel {
    history: Vec<f32>,
    overlap: Vec<f32>,
    bins: Vec<NoiseBin>,
}

/// Streaming spectral noise reduction with 50% overlap and one hop of lookahead.
pub(super) struct Denoiser {
    forward: Arc<dyn RealToComplex<f32>>,
    inverse: Arc<dyn ComplexToReal<f32>>,
    window: Vec<f32>,
    time: Vec<f32>,
    spectrum: Vec<Complex32>,
    scratch: Vec<Complex32>,
    reference: Vec<f32>,
    target_gains: Vec<f32>,
    channels: Vec<Channel>,
    frames_per_window: usize,
    harmonic_start: usize,
    harmonic_end: usize,
    frame: usize,
}

impl Denoiser {
    pub(super) fn new(sample_rate: f32, channels: usize) -> Self {
        let size = match sample_rate {
            rate if rate <= 12_000.0 => 256,
            rate if rate <= 24_000.0 => 512,
            rate if rate <= 48_000.0 => 1024,
            _ => 2048,
        };
        let hop = size / 2;
        let mut planner = RealFftPlanner::<f32>::new();
        let forward = planner.plan_fft_forward(size);
        let inverse = planner.plan_fft_inverse(size);
        let scratch_len = forward.get_scratch_len().max(inverse.get_scratch_len());
        let bins = size / 2 + 1;
        let bin_hz = sample_rate / size as f32;
        Self {
            forward,
            inverse,
            // Squaring the sine window gives unity when two half frames overlap.
            window: (0..size)
                .map(|i| (std::f32::consts::PI * (i as f32 + 0.5) / size as f32).sin())
                .collect(),
            time: vec![0.0; size],
            spectrum: vec![Complex32::default(); bins],
            scratch: vec![Complex32::default(); scratch_len],
            reference: vec![0.0; bins],
            target_gains: vec![1.0; bins],
            channels: (0..channels)
                .map(|_| Channel {
                    history: vec![0.0; hop],
                    overlap: vec![0.0; hop],
                    bins: (0..bins).map(|_| NoiseBin::default()).collect(),
                })
                .collect(),
            frames_per_window: (0.24 * sample_rate / hop as f32).round().max(1.0) as usize,
            harmonic_start: (155.0 / bin_hz).ceil() as usize,
            harmonic_end: (4_500.0 / bin_hz) as usize,
            frame: 0,
        }
    }

    pub(super) fn block_samples(&self) -> usize {
        self.window.len() / 2 * self.channels.len()
    }

    pub(super) fn reset(&mut self) {
        self.frame = 0;
        for channel in &mut self.channels {
            channel.history.fill(0.0);
            channel.overlap.fill(0.0);
            channel.bins.fill_with(NoiseBin::default);
        }
    }

    /// Produce the previous input block. An empty input drains the final block.
    pub(super) fn render(&mut self, input: &[f32], output: &mut [f32]) {
        let channels = self.channels.len();
        let hop = self.window.len() / 2;
        let slot = self.frame / self.frames_per_window % NOISE_WINDOWS;
        let new_window = self.frame % self.frames_per_window == 0;
        // The first window is half silence and the power smoother starts at zero.
        // Let it settle before keeping minima, then ease into reduction.
        let warming_up = self.frame < 5;
        let confidence = (self.frame.saturating_sub(4) as f32 / 12.0).min(1.0);
        let normalization = 1.0 / self.window.len() as f32;
        let bin_count = self.spectrum.len();

        for (index, channel) in self.channels.iter_mut().enumerate() {
            for (i, previous) in channel.history.iter_mut().enumerate() {
                let next = input.get(i * channels + index).copied().unwrap_or(0.0);
                self.time[i] = *previous * self.window[i];
                self.time[i + hop] = next * self.window[i + hop];
                *previous = next;
            }
            self.forward
                .process_with_scratch(&mut self.time, &mut self.spectrum, &mut self.scratch)
                .expect("denoiser FFT buffers match their plan");

            for (k, bin) in channel.bins.iter_mut().enumerate() {
                let power = self.spectrum[k].norm_sqr();
                bin.power += (power - bin.power) * 0.16;
                if new_window || warming_up {
                    bin.minima[slot] = bin.power;
                }
                bin.minima[slot] = bin.minima[slot].min(bin.power);
                self.reference[k] = bin.minima.into_iter().fold(f32::INFINITY, f32::min);
            }

            for (k, bin) in channel.bins.iter_mut().enumerate() {
                let mut reference = self.reference[k];
                // A sustained vowel or Quran recitation can outlast the noise window.
                // Keep narrow voice harmonics above their surrounding background.
                if (self.harmonic_start.max(3)..=self.harmonic_end.min(bin_count - 4)).contains(&k)
                {
                    let surrounding = self.reference[k - 3].max(self.reference[k + 3]);
                    reference = reference.min(5.0 * surrounding);
                }
                let target_noise = 2.35 * reference * confidence;
                let noise_speed = if target_noise < bin.noise { 0.42 } else { 0.12 };
                bin.noise += (target_noise - bin.noise) * noise_speed;

                let power = self.spectrum[k].norm_sqr().max(0.85 * bin.power);
                let signal_fraction = (1.0 - 1.45 * bin.noise / power.max(1.0e-12)).max(0.0);
                // A residual floor and smoothing avoid isolated, whistling FFT bins.
                self.target_gains[k] = 0.16 + 0.84 * signal_fraction;
            }

            for (k, bin) in channel.bins.iter_mut().enumerate() {
                let target = 0.76 * self.target_gains[k]
                    + 0.12 * self.target_gains[k.saturating_sub(1)]
                    + 0.12 * self.target_gains[(k + 1).min(bin_count - 1)];
                let speed = if target > bin.gain { 0.78 } else { 0.35 };
                bin.gain += (target - bin.gain) * speed;
                self.spectrum[k] *= bin.gain;
            }

            self.inverse
                .process_with_scratch(&mut self.spectrum, &mut self.time, &mut self.scratch)
                .expect("denoiser inverse FFT buffers match their plan");
            for (i, tail) in channel.overlap.iter_mut().enumerate() {
                output[i * channels + index] =
                    *tail + self.time[i] * self.window[i] * normalization;
                *tail = self.time[i + hop] * self.window[i + hop] * normalization;
            }
        }
        self.frame += 1;
    }
}
