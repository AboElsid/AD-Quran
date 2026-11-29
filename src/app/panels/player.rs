use crate::app::*;

impl AdQuranApp {
    pub(in crate::app) fn player_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("player")
            .exact_height(98.0)
            .frame(egui::Frame::none().fill(BG).inner_margin(Margin::symmetric(24.0, 0.0)))
            .show(ctx, |ui| {
                let rect = ui.max_rect();
                let p = ui.painter().clone();
                p.line_segment(
                    [pos2(rect.left() - 24.0, rect.top()), pos2(rect.right() + 24.0, rect.top())],
                    Stroke::new(1.0_f32, Color32::from_white_alpha(12)),
                );
                let cy = rect.center().y;

                enum PlayerLike {
                    Surah(usize, usize),
                    Podcast(usize, String, String),
                }
                let (title, sub, art_url, like_key) = match &self.track {
                    Some(Track::Surah { rec_idx, num }) => (
                        format!("سورة {}", SURAHS[*num - 1]),
                        RECITERS[*rec_idx].name.to_string(),
                        RECITERS[*rec_idx].image,
                        Some(PlayerLike::Surah(*rec_idx, *num)),
                    ),
                    Some(Track::PodcastEp { pod_idx, title, url, .. }) => (
                        title.clone(),
                        PODCASTS[*pod_idx].speaker.to_string(),
                        PODCASTS[*pod_idx].cover,
                        Some(PlayerLike::Podcast(*pod_idx, title.clone(), url.clone())),
                    ),
                    None => ("اختر سورة للاستماع".to_string(), "ابدأ بأي قارئ من القائمة".to_string(), RECITERS[0].image, None),
                };
                let art = Rect::from_center_size(pos2(rect.right() - 30.0, cy), Vec2::splat(62.0));
                self.image_box(ui, art, art_url, 14.0, &sub);
                let xr = art.left() - 16.0;
                let tr = txt(&p, pos2(xr, cy - 11.0), Align2::RIGHT_CENTER, &title, 15.5, TEXT, 200.0);
                let name_rect = txt(&p, pos2(xr, cy + 11.0), Align2::RIGHT_CENTER, &sub, 12.5, MUTED, 200.0);
                if let Some(PlayerLike::Surah(rec_idx, num)) = &like_key {
                    let avatar = click(ui, art, "player_reciter_photo").on_hover_text(a("فتح صفحة القارئ"));
                    let name = text_link(ui, name_rect, "player_reciter_name", "فتح صفحة القارئ");
                    if avatar.clicked() || name {
                        self.open_reciter(*rec_idx, None);
                    }
                    if text_link(ui, tr, "player_recitation_title", "فتح سور المصحف") {
                        self.open_reciter(*rec_idx, Some(*num));
                    }
                }
                if let Some(lk) = like_key {
                    let liked = match &lk {
                        PlayerLike::Surah(ri, n) => self.is_liked(RECITERS[*ri].id, *n),
                        PlayerLike::Podcast(_, _, u) => self.is_liked_ep(u),
                    };
                    let r = icon_btn(ui, pos2(tr.left() - 22.0, cy - 11.0), 34.0, "pl_heart", |p, c, t| {
                        if liked {
                            ic_heart(p, c, 18.0 * (1.0 + 0.12 * t), ROSE, true);
                        } else {
                            ic_heart(p, c, 18.0 * (1.0 + 0.12 * t), mix(MUTED, TEXT, t), false);
                        }
                    });
                    if r.clicked() {
                        match lk {
                            PlayerLike::Surah(ri, n) => self.toggle_like(ri, n),
                            PlayerLike::Podcast(pi, ep_name, u) => self.toggle_like_ep(pi, ep_name, u),
                        }
                    }
                }

                let cw = (rect.width() - 600.0).clamp(300.0, 560.0);
                let cx = rect.center().x;
                let cy1 = rect.top() + 33.0;
                let playing = self.track.is_some() && !self.audio.is_paused() && !self.audio.is_finished();
                let loading = self.audio.is_loading();

                let r = icon_btn(ui, pos2(cx - 112.0, cy1), 36.0, "pl_rep", |p, c, t| {
                    let col = if self.repeat { GOLD } else { mix(MUTED, TEXT, t) };
                    ic_repeat(p, c, 20.0, col);
                });
                if r.clicked() {
                    self.repeat = !self.repeat;
                }
                let r = icon_btn(ui, pos2(cx - 58.0, cy1), 38.0, "pl_prev", |p, c, t| ic_skip(p, c, 18.0, mix(Color32::from_rgb(200, 200, 205), Color32::WHITE, t), false));
                if r.clicked() {
                    self.play_prev();
                }

                // play button
                let prect = Rect::from_center_size(pos2(cx, cy1), Vec2::splat(46.0));
                let presp = click(ui, prect, "pl_play");
                let pt = hov(ui, &presp);
                p.add(Shadow { offset: vec2(0.0, 4.0), blur: 14.0, spread: 0.0, color: GOLD.gamma_multiply(0.25 * pt) }.as_shape(prect, Rounding::same(23.0)));
                p.circle_filled(pos2(cx, cy1), 23.0 * (1.0 + 0.05 * pt), mix(TEXT, GOLD_HI, pt));
                if loading {
                    let t0 = ui.input(|i| i.time) as f32 * 5.0;
                    let dark = Color32::from_rgb(16, 16, 18);
                    arc(&p, pos2(cx, cy1), 9.0, t0.to_degrees(), t0.to_degrees() + 250.0, Stroke::new(2.6_f32, dark));
                } else if playing {
                    ic_pause(&p, pos2(cx, cy1), 18.0, Color32::from_rgb(16, 16, 18));
                } else {
                    ic_play(&p, pos2(cx + 1.0, cy1), 18.0, Color32::from_rgb(16, 16, 18));
                }
                if presp.clicked() {
                    self.toggle_playback();
                }

                let r = icon_btn(ui, pos2(cx + 58.0, cy1), 38.0, "pl_next", |p, c, t| ic_skip(p, c, 18.0, mix(Color32::from_rgb(200, 200, 205), Color32::WHITE, t), true));
                if r.clicked() {
                    self.play_next();
                }
                let enh = self.settings.enhance;
                let r = icon_btn(ui, pos2(cx + 112.0, cy1), 36.0, "pl_enh", |p, c, t| {
                    ic_sparkle(p, c, 19.0, if enh { GOLD } else { mix(MUTED, TEXT, t) }, enh);
                });
                let r = r.on_hover_text(a(if enh { "تنقية الصوت: مفعّلة" } else { "تنقية الصوت: متوقفة" }));
                if r.clicked() {
                    self.set_audio_enhancement(!enh);
                }
                let lyrics_on = self.view == View::Lyrics;
                let r = icon_btn(ui, pos2(cx + 158.0, cy1), 36.0, "pl_lyrics", |p, c, t| {
                    ic_lyrics(p, c, 18.0, if lyrics_on { GOLD } else { mix(MUTED, TEXT, t) });
                });
                let r = r.on_hover_text(a("الآيات والتفسير المتزامن"));
                if r.clicked() {
                    if lyrics_on {
                        self.view = View::Home;
                    } else {
                        if !matches!(self.track, Some(Track::Surah { .. })) {
                            let s = self.settings.last_surah.clamp(1, 114);
                            self.play_surah(self.active_rec, s);
                        }
                        self.view = View::Lyrics;
                    }
                }

                // progress
                let cy2 = rect.bottom() - 24.0;
                let (el, total) = self.playback_position();
                let real = if total > 0 { (el / total as f32).clamp(0.0, 1.0) } else { 0.0 };
                let shown = self.scrub.unwrap_or(real);
                let shown_secs = if total > 0 { (shown * total as f32) as u64 } else { el as u64 };
                txt(&p, pos2(cx - cw / 2.0, cy2), Align2::LEFT_CENTER, &fmt_time(shown_secs), 12.0, MUTED, 50.0);
                txt(&p, pos2(cx + cw / 2.0, cy2), Align2::RIGHT_CENTER, &if total > 0 { fmt_time(total) } else { "--:--".into() }, 12.0, MUTED, 50.0);
                let brect = Rect::from_min_max(pos2(cx - cw / 2.0 + 50.0, cy2 - 9.0), pos2(cx + cw / 2.0 - 50.0, cy2 + 9.0));
                let out = bar(ui, brect, "prog", shown);
                if let Some(f) = out.live.filter(|_| total > 0) {
                    self.scrub = Some(f);
                }
                if out.released {
                    if let Some(f) = self.scrub.take() {
                        self.seek_playback((total as f32 * f).min((total as f32 - 0.5).max(0.0)));
                    }
                }

                let vol_w = 112.0;
                let vrect = Rect::from_min_size(pos2(rect.left() + 4.0, cy - 9.0), vec2(vol_w, 18.0));
                let vfrac = if self.audio.muted { 0.0 } else { self.audio.volume };
                let vout = bar(ui, vrect, "vol", vfrac);
                if let Some(f) = vout.live {
                    self.audio.muted = false;
                    self.audio.set_volume(f);
                }
                let (muted, vol) = (self.audio.muted, self.audio.volume);
                let r = icon_btn(ui, pos2(vrect.right() + 24.0, cy), 34.0, "pl_mute", |p, c, t| ic_volume(p, c, 20.0, mix(MUTED, TEXT, t), vol, muted));
                if r.clicked() {
                    self.audio.toggle_mute();
                }
                if self.track.is_some() && self.view != View::Lyrics && ctx.screen_rect().width() >= 1100.0 {
                    let shown = self.now_panel_visible(ctx);
                    let toggle = icon_btn(ui, pos2(vrect.right() + 64.0, cy), 34.0, "pl_now_panel", |p, c, t| {
                        let color = if shown { GOLD_HI } else { mix(MUTED, TEXT, t) };
                        let stroke = Stroke::new(1.5_f32, color);
                        p.rect_stroke(Rect::from_center_size(c, vec2(19.0, 15.0)), 3.0, stroke);
                        p.line_segment([c + vec2(-3.0, -7.0), c + vec2(-3.0, 7.0)], stroke);
                    }).on_hover_text(a(if shown { "إخفاء لوحة التشغيل" } else { "إظهار لوحة التشغيل" }));
                    if toggle.clicked() {
                        self.now_panel_override = Some(!shown);
                    }
                }
            });
    }
}
