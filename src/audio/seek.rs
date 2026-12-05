use super::*;

impl AudioEngine {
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
    #[allow(dead_code)]
    pub fn seek_frac(&mut self, frac: f32) {
        let total = self.total_ms.load(Ordering::Relaxed) as f32 / 1000.0;
        if total <= 0.0 { return; }
        self.seek_secs(total * frac.clamp(0.0, 1.0));
    }
}
