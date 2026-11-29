use std::io::Cursor;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

const ADHAN_AUDIO_URL: &str = "https://cdn.aladhan.com/audio/adhans/a1.mp3";

#[derive(Default)]
pub(super) struct AdhanAudio {
    playing: Arc<AtomicBool>,
    stop_requested: Arc<AtomicBool>,
}

impl AdhanAudio {
    pub(super) fn is_playing(&self) -> bool {
        self.playing.load(Ordering::Relaxed)
    }

    pub(super) fn stop(&self) {
        self.stop_requested.store(true, Ordering::SeqCst);
    }

    pub(super) fn play(&self) {
        if self.playing.swap(true, Ordering::SeqCst) {
            return;
        }
        self.stop_requested.store(false, Ordering::SeqCst);
        let playing = self.playing.clone();
        let stop_flag = self.stop_requested.clone();
        std::thread::spawn(move || {
            let path = crate::audio::audio_cache_path(ADHAN_AUDIO_URL);
            let bytes = if let Ok(b) = std::fs::read(&path) {
                if !b.is_empty() {
                    Some(b)
                } else {
                    None
                }
            } else {
                None
            }
            .or_else(|| {
                let agent = ureq::AgentBuilder::new()
                    .timeout_connect(Duration::from_secs(8))
                    .timeout_read(Duration::from_secs(15))
                    .build();
                let resp = agent
                    .get(ADHAN_AUDIO_URL)
                    .set("User-Agent", "AD-Quran/2.5")
                    .call()
                    .ok()?;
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
