use crate::app::*;

impl AdQuranApp {
    pub(in crate::app) fn ui_home(&mut self, ui: &mut egui::Ui) {
        prayer_view::rtl_row(ui, |ui| self.home_prayer_summary(ui));
        ui.add_space(16.0);
        self.home_khatma_strip(ui);
        ui.add_space(12.0);
        if self.azkar.home_shortcuts(ui) {
            self.navigate(View::Azkar);
        }
        ui.add_space(16.0);

        // Hero
        let rec0 = &RECITERS[0];
        let kicker = format!("تلاوة مختارة · {}", rec0.name);
        if let Some(i) = self.banner(ui, 244.0, Art::Surah(18, 0), &kicker, "سورة الكهف", "تلاوة خاشعة هادئة", &[("تشغيل", true, true), ("صفحة القارئ", false, false)]) {
            if i == 0 {
                self.play_surah(0, 18);
            } else {
                self.open_reciter(0, None);
            }
        }

        // Quick access
        ui.add_space(18.0);
        let rects = grid_rects(ui, 8, 230.0, 12.0, 4, |_| 66.0);
        for (i, rect) in rects.iter().enumerate() {
            let resp = click(ui, *rect, ("qt", i));
            let t = hov(ui, &resp);
            let p = ui.painter().clone();
            p.rect_filled(*rect, 16.0, mix(CARD, CARD_HI, t));
            let art = Rect::from_min_size(pos2(rect.right() - rect.height() + 7.0, rect.top() + 7.0), Vec2::splat(rect.height() - 14.0));
            let title;
            if i == 0 {
                rounded_grad(&p, art, 11.0, |q| mix(ROSE, WINE, ((q.y - art.top()) / art.height()).clamp(0.0, 1.0)));
                ic_heart(&p, art.center(), 22.0, Color32::WHITE, true);
                title = "السور المفضلة";
            } else {
                let r = &RECITERS[i - 1];
                self.image_box(ui, art, r.image, 11.0, r.name);
                title = r.name;
            }
            txt(&p, pos2(art.left() - 14.0, rect.center().y), Align2::RIGHT_CENTER, title, 15.0, TEXT, rect.width() - 130.0);
            let c = pos2(rect.left() + 30.0, rect.center().y);
            p.circle_filled(c, 17.0, GOLD.gamma_multiply(t));
            ic_play(&p, c, 14.0, INK.gamma_multiply(t));
            if resp.clicked() {
                if i == 0 {
                    self.view = View::Liked;
                } else {
                    self.open_reciter(i - 1, None);
                }
            }
        }

        // Picks
        self.section(ui, "مختارات لك", None);
        let picks = [
            (2, 0, Color32::from_rgb(47, 73, 127)),
            (36, 1, Color32::from_rgb(42, 104, 75)),
            (67, 2, Color32::from_rgb(118, 54, 76)),
            (55, 3, Color32::from_rgb(132, 102, 57)),
            (19, 4, Color32::from_rgb(87, 66, 125)),
            (56, 5, Color32::from_rgb(131, 76, 56)),
            (18, 0, Color32::from_rgb(42, 99, 113)),
            (1, 2, Color32::from_rgb(100, 107, 67)),
        ];
        let n = cols_for(ui.available_width(), 172.0, 16.0, 8).min(picks.len());
        let rects = grid_rects(ui, n, 172.0, 16.0, 8, |cw| cw + 56.0);
        for (i, rect) in rects.iter().enumerate() {
            let (s_num, r_idx, tint) = picks[i];
            match self.media_card(ui, *rect, ("pick", i), CardArt::Surah(s_num, tint), &format!("سورة {}", SURAHS[s_num - 1]), RECITERS[r_idx].name, MUTED) {
                Some(CardAction::Open) => self.open_reciter(r_idx, Some(s_num)),
                Some(CardAction::Play) => self.play_surah(r_idx, s_num),
                Some(CardAction::Reciter) => self.open_reciter(r_idx, None),
                None => {}
            }
        }

        // Reciters
        self.section(ui, "أشهر القراء", Some(View::Reciters));
        let n = cols_for(ui.available_width(), 172.0, 16.0, 8).min(RECITERS.len());
        let rects = grid_rects(ui, n, 172.0, 16.0, 8, |cw| cw + 56.0);
        for (i, rect) in rects.iter().enumerate() {
            let r = &RECITERS[i];
            if self.media_card(ui, *rect, ("rc", i), CardArt::Circle(r.image, r.name), r.name, "قارئ", MUTED).is_some() {
                self.open_reciter(i, None);
            }
        }

        // Podcasts
        self.section(ui, "بودكاست وقصص الصحابة والسيرة", Some(View::Podcasts));
        let n = cols_for(ui.available_width(), 172.0, 16.0, 8).min(PODCASTS.len());
        let rects = grid_rects(ui, n, 172.0, 16.0, 8, |cw| cw + 56.0);
        for (i, rect) in rects.iter().enumerate() {
            let pd = &PODCASTS[i];
            if self.media_card(ui, *rect, ("pd", i), CardArt::Photo(pd.cover, pd.title), pd.title, &ar_count(pd.count, "حلقة واحدة", "حلقتان", "حلقات", "حلقة"), GOLD).is_some() {
                self.view = View::Podcast(i);
            }
        }
    }

    pub(in crate::app) fn ui_reciters(&mut self, ui: &mut egui::Ui) {
        self.title_row(ui, "القراء", &ar_count(RECITERS.len(), "قارئ واحد", "قارئان", "قراء", "قارئاً"));
        let rects = grid_rects(ui, RECITERS.len(), 172.0, 16.0, 8, |cw| cw + 56.0);
        for (i, rect) in rects.iter().enumerate() {
            let r = &RECITERS[i];
            if self.media_card(ui, *rect, ("rcs", i), CardArt::Circle(r.image, r.name), r.name, r.riwayah, MUTED).is_some() {
                self.open_reciter(i, None);
            }
        }
    }

    pub(in crate::app) fn title_row(&mut self, ui: &mut egui::Ui, title: &str, sub: &str) {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 56.0), Sense::hover());
        let p = ui.painter().clone();
        txt(&p, pos2(rect.right(), rect.center().y - 8.0), Align2::RIGHT_CENTER, title, 30.0, TEXT, rect.width());
        txt(&p, pos2(rect.right(), rect.center().y + 20.0), Align2::RIGHT_CENTER, sub, 13.5, MUTED, rect.width());
        ui.add_space(16.0);
    }

    pub(in crate::app) fn ui_reciter(&mut self, ui: &mut egui::Ui, idx: usize) {
        let r = &RECITERS[idx];
        let kicker = format!("{} · 114 سورة", r.riwayah);
        let img = if r.image.is_empty() { surah_cover(1) } else { r.image };
        if self.banner(ui, 232.0, Art::Photo(img, r.name, true), &kicker, r.name, "", &[("تشغيل من الفاتحة", true, true)]).is_some() {
            self.play_surah(idx, 1);
        }
        self.section(ui, "سور المصحف", None);
        for (i, name) in SURAHS.iter().enumerate() {
            let num = i + 1;
            let liked = self.is_liked(r.id, num);
            let playing = self.is_playing_surah(idx, num);
            let sub = if self.selected_reciter_surah == Some(num) && !playing { "السورة المختارة" } else { "" };
            let track = Track::Surah { rec_idx: idx, num };
            let (go, heart) = self.list_row(ui, ("sr", num), Some(num), &format!("سورة {}", name), sub, playing, Some(liked), Some(track));
            if go {
                self.play_surah(idx, num);
            }
            if heart {
                self.toggle_like(idx, num);
            }
        }
    }

    pub(in crate::app) fn ui_podcasts(&mut self, ui: &mut egui::Ui) {
        self.title_row(ui, "بودكاست وقصص", "دروس دينية وقصص الصحابة والسيرة النبوية");
        let rects = grid_rects(ui, PODCASTS.len(), 190.0, 16.0, 6, |cw| cw + 56.0);
        for (i, rect) in rects.iter().enumerate() {
            let pd = &PODCASTS[i];
            if self.media_card(ui, *rect, ("pds", i), CardArt::Photo(pd.cover, pd.title), pd.title, pd.speaker, MUTED).is_some() {
                self.view = View::Podcast(i);
            }
        }
    }

    pub(in crate::app) fn ui_podcast_detail(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, idx: usize) {
        self.ensure_podcast_loaded(ctx, idx);
        let pd = &PODCASTS[idx];
        let kicker = format!("سلسلة صوتية · {}", pd.speaker);
        let eps = self.pod_eps.lock().ok().and_then(|m| m.get(pd.id).cloned());
        let has = eps.as_ref().map(|l| !l.is_empty()).unwrap_or(false);
        let acts: &[(&str, bool, bool)] = if has { &[("تشغيل الحلقة الأولى", true, true)] } else { &[] };
        if self.banner(ui, 232.0, Art::Photo(pd.cover, pd.title, false), &kicker, pd.title, &ar_count(pd.count, "حلقة واحدة", "حلقتان", "حلقات", "حلقة"), acts).is_some() {
            self.play_episode(idx, 0);
        }
        ui.add_space(22.0);
        match eps {
            None => {
                let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 80.0), Sense::hover());
                txt(&ui.painter().clone(), rect.center(), Align2::CENTER_CENTER, "جاري تحميل الحلقات...", 15.0, MUTED, rect.width());
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(300));
            }
            Some(list) if list.is_empty() => {
                let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 80.0), Sense::hover());
                txt(&ui.painter().clone(), rect.center(), Align2::CENTER_CENTER, "تعذر تحميل الحلقات، تأكد من الإنترنت.", 15.0, MUTED, rect.width());
            }
            Some(list) => {
                for (i, ep) in list.iter().enumerate() {
                    let playing = self.is_playing_ep(idx, i) || self.is_playing_ep_url(&ep.url);
                    let liked = self.is_liked_ep(&ep.url);
                    let track = self.podcast_track(idx, i, ep);
                    let (go, heart) = self.list_row(ui, ("ep", i), Some(i + 1), &ep.name, "", playing, Some(liked), Some(track));
                    if go {
                        self.play_episode(idx, i);
                    }
                    if heart {
                        self.toggle_like_ep(idx, ep.name.clone(), ep.url.clone());
                    }
                }
            }
        }
    }
}
