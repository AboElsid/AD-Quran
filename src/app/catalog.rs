use super::*;

impl AdQuranApp {
    pub(in crate::app) fn ensure_ayahs_loaded(&self, ctx: &egui::Context, num: usize) {
        let need_ayahs = !self.ayah_cache.lock().map(|m| m.contains_key(&num)).unwrap_or(false)
            && !self.ayah_loading.lock().map(|m| *m.get(&num).unwrap_or(&false)).unwrap_or(false);
        if need_ayahs {
            if let Ok(mut l) = self.ayah_loading.lock() {
                l.insert(num, true);
            }
            let cache = self.ayah_cache.clone();
            let loading = self.ayah_loading.clone();
            let ctx_c = ctx.clone();
            std::thread::spawn(move || {
                let items = fetch_surah_ayahs(num);
                if let Ok(mut m) = cache.lock() {
                    m.insert(num, items);
                }
                if let Ok(mut l) = loading.lock() {
                    l.insert(num, false);
                }
                ctx_c.request_repaint();
            });
        }
    }

    pub(in crate::app) fn ensure_surah_lyrics_loaded(&self, ctx: &egui::Context, rec_id: u32, num: usize) {
        self.ensure_ayahs_loaded(ctx, num);
        let tkey = (rec_id, num);
        let need_timing = !self.timing_cache.lock().map(|m| m.contains_key(&tkey)).unwrap_or(false)
            && !self.timing_loading.lock().map(|m| *m.get(&tkey).unwrap_or(&false)).unwrap_or(false);
        if need_timing {
            if let Ok(mut l) = self.timing_loading.lock() {
                l.insert(tkey, true);
            }
            let cache = self.timing_cache.clone();
            let loading = self.timing_loading.clone();
            let ctx_c = ctx.clone();
            std::thread::spawn(move || {
                let items = fetch_ayat_timing(rec_id, num);
                if let Ok(mut m) = cache.lock() {
                    m.insert(tkey, items);
                }
                if let Ok(mut l) = loading.lock() {
                    l.insert(tkey, false);
                }
                ctx_c.request_repaint();
            });
        }
    }

    pub(in crate::app) fn ensure_podcast_loaded(&self, ctx: &egui::Context, pod_idx: usize) {
        let id = PODCASTS[pod_idx].id.to_string();
        if self.pod_eps.lock().map(|m| m.contains_key(&id)).unwrap_or(false) {
            return;
        }
        if self.pod_loading.lock().map(|m| *m.get(&id).unwrap_or(&false)).unwrap_or(false) {
            return;
        }
        if let Ok(mut l) = self.pod_loading.lock() {
            l.insert(id.clone(), true);
        }
        let eps_arc = self.pod_eps.clone();
        let load_arc = self.pod_loading.clone();
        let ctx_c = ctx.clone();
        std::thread::spawn(move || {
            let eps = fetch_podcast_episodes(&id);
            if let Ok(mut m) = eps_arc.lock() {
                m.insert(id.clone(), eps);
            }
            if let Ok(mut l) = load_arc.lock() {
                l.insert(id, false);
            }
            ctx_c.request_repaint();
        });
    }

    pub(in crate::app) fn is_liked(&self, rec_id: u32, num: usize) -> bool {
        self.liked.iter().any(|x| x.rec_id == rec_id && x.num == num)
    }

    pub(in crate::app) fn toggle_like(&mut self, rec_idx: usize, num: usize) {
        let rec = &RECITERS[rec_idx];
        let url = rec.surah_url(num);
        if let Some(pos) = self.liked.iter().position(|x| x.rec_id == rec.id && x.num == num) {
            self.liked.remove(pos);
            if !self.has_manual_download(&url) {
                self.downloads.remove(&url);
            }
        } else {
            self.liked.insert(0, LikedItem { rec_id: rec.id, rec_name: rec.name.to_string(), server: rec.server.to_string(), num });
            self.downloads.start(url);
        }
        save_liked(&self.liked);
    }

    pub(in crate::app) fn is_liked_ep(&self, url: &str) -> bool {
        self.liked_eps.iter().any(|x| x.url == url)
    }

    pub(in crate::app) fn toggle_like_ep(&mut self, pod_idx: usize, ep_name: String, url: String) {
        if let Some(pos) = self.liked_eps.iter().position(|x| x.url == url) {
            self.liked_eps.remove(pos);
            if !self.has_manual_download(&url) {
                self.downloads.remove(&url);
            }
        } else {
            let pd = &PODCASTS[pod_idx];
            self.liked_eps.insert(
                0,
                LikedEpisode {
                    pod_id: pd.id.to_string(),
                    pod_title: pd.title.to_string(),
                    speaker: pd.speaker.to_string(),
                    cover: pd.cover.to_string(),
                    ep_name,
                    url: url.clone(),
                },
            );
            self.downloads.start(url);
        }
        save_liked_episodes(&self.liked_eps);
    }
}
