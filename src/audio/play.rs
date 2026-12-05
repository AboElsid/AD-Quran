use super::*;

impl AudioEngine {
    #[allow(dead_code)]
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
}
