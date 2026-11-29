use super::*;

impl AdQuranApp {
    pub(in crate::app) fn sync_discord(&self) {
        if !self.settings.discord_rpc || (!self.audio.has_sink() && !self.audio.is_loading()) {
            self.discord.clear();
            return;
        }
        let resolve_rpc_img = |src: &str, fallback: &str| -> String {
            if let Some(key) = src.strip_prefix("builtin:") {
                format!("https://raw.githubusercontent.com/AboElsid/AD-Quran/main/src/ui/portraits/{}.jpg", key)
            } else if !src.is_empty() {
                src.to_string()
            } else {
                fallback.to_string()
            }
        };
        match &self.track {
            Some(Track::Surah { rec_idx, num }) => {
                let rec = &RECITERS[*rec_idx];
                let img = resolve_rpc_img(rec.image, surah_cover(*num));
                self.discord.update(format!("سورة {}", SURAHS[*num - 1]), rec.name.to_string(), img);
            }
            Some(Track::PodcastEp { pod_idx, title, .. }) => {
                let p = &PODCASTS[*pod_idx];
                let img = resolve_rpc_img(p.cover, surah_cover(1));
                self.discord.update(title.clone(), format!("{} · {}", p.speaker, p.title), img);
            }
            None => self.discord.clear(),
        }
    }

    pub(in crate::app) fn track_progress_key(&self) -> Option<String> {
        self.track.as_ref().map(Track::progress_key)
    }

    pub(in crate::app) fn save_current_progress(&mut self, force: bool) {
        if !force && self.last_prog_save.elapsed() < std::time::Duration::from_secs(3) {
            return;
        }
        let Some(key) = self.track_progress_key() else { return };
        if self.audio.is_loading() || !self.audio.has_sink() {
            return;
        }
        self.last_prog_save = std::time::Instant::now();
        let elapsed = if self.audio.is_finished() { 0.0 } else { self.audio.elapsed_f32() };
        self.store_progress(key, elapsed);
        let duration = self.audio.total_secs();
        if let Some(last) = &mut self.settings.last_playback {
            if duration > 0 && last.duration_secs != duration {
                last.duration_secs = duration;
                save_settings(&self.settings);
            }
        }
    }

    pub(in crate::app) fn store_progress(&mut self, key: String, elapsed: f32) {
        let changed = if elapsed.is_finite() && elapsed > 0.0 {
            self.progress.insert(key, elapsed) != Some(elapsed)
        } else {
            self.progress.remove(&key).is_some()
        };
        if changed {
            save_progress(&self.progress);
        }
    }

    pub(in crate::app) fn start_track(&mut self, track: Track) {
        self.resume_after_adhan = false;
        self.save_current_progress(true);
        let url = track.url();
        if let Track::Surah { rec_idx, num } = &track {
            self.active_rec = *rec_idx;
            self.settings.last_rec_idx = *rec_idx;
            self.settings.last_surah = *num;
        }
        let saved = track.saved();
        if self.settings.last_playback.as_ref().is_none_or(|last| last.track != saved) {
            self.settings.last_playback = Some(LastPlayback { track: saved, duration_secs: 0 });
        }
        let resume = track.resume_at(&self.progress);
        self.track = Some(track);
        self.scrub = None;
        self.last_active_ayah = 0;
        self.audio.play_url_at(url, resume);
        save_settings(&self.settings);
        self.sync_discord();
    }

    pub(in crate::app) fn toggle_playback(&mut self) {
        self.resume_after_adhan = false;
        if self.audio.is_loading() {
            return;
        }
        if let Some(track) = self.track.clone() {
            if !self.audio.has_sink() || self.audio.is_finished() {
                self.start_track(track);
            } else {
                self.audio.toggle_pause();
                self.save_current_progress(true);
            }
        } else {
            self.play_surah(self.active_rec, self.settings.last_surah.clamp(1, SURAHS.len()));
        }
    }

    pub(in crate::app) fn playback_position(&self) -> (f32, u64) {
        let elapsed = if self.audio.has_sink() {
            self.audio.elapsed_f32()
        } else {
            self.track.as_ref().map_or(0.0, |track| track.resume_at(&self.progress))
        };
        let duration = self.audio.total_secs();
        let duration = if duration > 0 || self.track.is_none() { duration } else {
            self.settings.last_playback.as_ref().map_or(0, |last| last.duration_secs)
        };
        (elapsed, duration)
    }

    pub(in crate::app) fn seek_playback(&mut self, elapsed: f32) {
        if self.audio.has_sink() {
            self.audio.seek_secs(elapsed);
        } else if !self.audio.is_loading() {
            if let Some(key) = self.track_progress_key() {
                self.store_progress(key, elapsed);
            }
        }
    }

    pub(in crate::app) fn play_surah(&mut self, rec_idx: usize, num: usize) {
        self.start_track(Track::Surah { rec_idx, num });
    }

    pub(in crate::app) fn play_episode(&mut self, pod_idx: usize, ep_idx: usize) {
        let id = PODCASTS[pod_idx].id;
        let ep_opt = self.pod_eps.lock().ok().and_then(|m| m.get(id).and_then(|v| v.get(ep_idx).cloned()));
        if let Some(ep) = ep_opt {
            self.start_track(self.podcast_track(pod_idx, ep_idx, &ep));
        }
    }

    pub(in crate::app) fn podcast_track(&self, pod_idx: usize, ep_idx: usize, episode: &Episode) -> Track {
        Track::PodcastEp { pod_idx, ep_idx, title: episode.name.clone(), url: episode.url.clone() }
    }

    pub(in crate::app) fn play_liked_episode(&mut self, item: &LikedEpisode) {
        let pod_idx = PODCASTS.iter().position(|p| p.id == item.pod_id).unwrap_or(0);
        let ep_idx = self
            .pod_eps
            .lock()
            .ok()
            .and_then(|m| m.get(PODCASTS[pod_idx].id).and_then(|v| v.iter().position(|e| e.url == item.url)))
            .unwrap_or(0);
        self.start_track(Track::PodcastEp {
            pod_idx,
            ep_idx,
            title: item.ep_name.clone(),
            url: item.url.clone(),
        });
    }
}

impl AdQuranApp {
    pub(in crate::app) fn play_next(&mut self) {
        let Some(t) = self.track.clone() else { return };
        match t {
            Track::Surah { rec_idx, num } => self.play_surah(rec_idx, (num % 114) + 1),
            Track::PodcastEp { pod_idx, ep_idx, url, .. } => {
                if let Some((index, count)) = self.podcast_episode_position(pod_idx, ep_idx, &url) {
                    self.play_episode(pod_idx, (index + 1) % count);
                }
            }
        }
    }

    pub(in crate::app) fn play_prev(&mut self) {
        let Some(t) = self.track.clone() else { return };
        match t {
            Track::Surah { rec_idx, num } => self.play_surah(rec_idx, if num > 1 { num - 1 } else { 114 }),
            Track::PodcastEp { pod_idx, ep_idx, url, .. } => {
                if let Some((index, count)) = self.podcast_episode_position(pod_idx, ep_idx, &url) {
                    self.play_episode(pod_idx, if index > 0 { index - 1 } else { count - 1 });
                }
            }
        }
    }

    pub(in crate::app) fn podcast_episode_position(&self, pod_idx: usize, saved_index: usize, url: &str) -> Option<(usize, usize)> {
        let feeds = self.pod_eps.lock().ok()?;
        let episodes = feeds.get(PODCASTS[pod_idx].id)?;
        let last_index = episodes.len().checked_sub(1)?;
        let index = episodes.iter().position(|episode| episode.url == url).unwrap_or(saved_index.min(last_index));
        Some((index, episodes.len()))
    }

    pub(in crate::app) fn is_playing_surah(&self, rec: usize, n: usize) -> bool {
        matches!(self.track, Some(Track::Surah { rec_idx, num }) if rec_idx == rec && num == n)
            && (self.audio.has_sink() || self.audio.is_loading())
    }

    pub(in crate::app) fn is_playing_ep(&self, pod: usize, ep: usize) -> bool {
        matches!(self.track, Some(Track::PodcastEp { pod_idx, ep_idx, .. }) if pod_idx == pod && ep_idx == ep)
            && (self.audio.has_sink() || self.audio.is_loading())
    }

    pub(in crate::app) fn is_playing_ep_url(&self, url: &str) -> bool {
        matches!(&self.track, Some(Track::PodcastEp { url: u, .. }) if u == url)
            && (self.audio.has_sink() || self.audio.is_loading())
    }
}
