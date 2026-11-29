use crate::app::*;

impl AdQuranApp {
    pub(in crate::app) fn now_panel(&mut self, ctx: &egui::Context) {
        let Some(track) = self.track.clone() else { return };
        if !self.now_panel_visible(ctx) {
            return;
        }
        egui::SidePanel::left("now_panel")
            .exact_width(330.0)
            .show_separator_line(false)
            .frame(egui::Frame::none().fill(BG).inner_margin(Margin::symmetric(22.0, 10.0)))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let w = ui.available_width();
                        let (hr, _) = ui.allocate_exact_size(vec2(w, 30.0), Sense::hover());
                        txt(&ui.painter().clone(), hr.right_center(), Align2::RIGHT_CENTER, "يُشغَّل الآن", 14.0, MUTED, w);
                        let hide = txt(ui.painter(), hr.left_center(), Align2::LEFT_CENTER, "إخفاء", 13.0, MUTED, w);
                        if text_link(ui, hide, "now_hide", "إخفاء لوحة التشغيل") {
                            self.now_panel_override = Some(false);
                            ctx.request_repaint();
                            return;
                        }
                        ui.add_space(8.0);
                        let (art_rect, _) = ui.allocate_exact_size(Vec2::splat(w), Sense::hover());
                        ui.painter().add(Shadow { offset: vec2(0.0, 16.0), blur: 36.0, spread: 0.0, color: Color32::from_black_alpha(160) }.as_shape(art_rect, Rounding::same(22.0)));
                        match &track {
                            Track::Surah { num, .. } => self.cover_art(ui, art_rect, *num, 22.0, None),
                            Track::PodcastEp { pod_idx, .. } => self.image_box(ui, art_rect, PODCASTS[*pod_idx].cover, 22.0, PODCASTS[*pod_idx].title),
                        }
                        ui.add_space(18.0);
                        let (title, sub) = match &track {
                            Track::Surah { rec_idx, num } => (format!("سورة {}", SURAHS[*num - 1]), RECITERS[*rec_idx].name.to_string()),
                            Track::PodcastEp { pod_idx, title, .. } => (title.clone(), PODCASTS[*pod_idx].speaker.to_string()),
                        };
                        let (r1, _) = ui.allocate_exact_size(vec2(w, 34.0), Sense::hover());
                        let title_rect = txt(ui.painter(), r1.right_center(), Align2::RIGHT_CENTER, &title, 24.0, TEXT, w);
                        let (r2, _) = ui.allocate_exact_size(vec2(w, 24.0), Sense::hover());
                        let name_rect = txt(ui.painter(), r2.right_center(), Align2::RIGHT_CENTER, &sub, 14.0, MUTED, w);
                        ui.add_space(14.0);

                        match track {
                            Track::Surah { rec_idx, num } => {
                                let cover = click(ui, art_rect, "now_recitation_cover")
                                    .on_hover_text(a("فتح سور المصحف"));
                                let open = text_link(ui, title_rect, "now_recitation_title", "فتح سور المصحف");
                                if cover.clicked() || open {
                                    self.open_reciter(rec_idx, Some(num));
                                    ctx.request_repaint();
                                    return;
                                }
                                if text_link(ui, name_rect, "now_reciter_name", "فتح صفحة القارئ") {
                                    self.open_reciter(rec_idx, None);
                                    ctx.request_repaint();
                                    return;
                                }
                                // Modern Live Mini Synced Ayahs Card
                                self.mini_lyrics_card(ui, ctx, rec_idx, num, w);
                                ui.add_space(12.0);
                                self.info_card(ui, "np_info", "بيانات التلاوة", RECITERS[rec_idx].riwayah, false);
                                ui.add_space(10.0);
                                let next = (num % 114) + 1;
                                if self.info_card(ui, "np_next", "التالي في القائمة", &format!("سورة {}", SURAHS[next - 1]), true).clicked() {
                                    self.play_surah(rec_idx, next);
                                }
                            }
                            Track::PodcastEp { pod_idx, ep_idx, url, .. } => {
                                self.info_card(ui, "np_info", "السلسلة", PODCASTS[pod_idx].title, false);
                                ui.add_space(10.0);
                                let next = self.podcast_episode_position(pod_idx, ep_idx, &url)
                                    .map(|(index, count)| (index + 1) % count);
                                let next_ep_title = next.and_then(|next| self
                                    .pod_eps
                                    .lock()
                                    .ok()
                                    .and_then(|m| m.get(PODCASTS[pod_idx].id)?.get(next).map(|ep| ep.name.clone())))
                                    .unwrap_or_else(|| "تشغيل الحلقة التالية".to_string());
                                if self.info_card(ui, "np_next", "الحلقة التالية", &next_ep_title, true).clicked() {
                                    self.play_next();
                                }
                            }
                        }
                        ui.add_space(12.0);
                    });
            });
    }

    pub(in crate::app) fn now_panel_visible(&self, ctx: &egui::Context) -> bool {
        self.track.is_some()
            && self.view != View::Lyrics
            && ctx.screen_rect().width() >= 1100.0
            && self.now_panel_override.unwrap_or_else(|| {
                self.settings.show_now_panel && (self.audio.has_sink() || self.audio.is_loading())
            })
    }

    /// Compact Modern live synced Ayahs card inside the Now-Playing sidebar.
    pub(in crate::app) fn mini_lyrics_card(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, rec_idx: usize, num: usize, w: f32) {
        let rec = &RECITERS[rec_idx];
        self.ensure_surah_lyrics_loaded(ctx, rec.id, num);
        let ayahs = self.ayah_cache.lock().ok().and_then(|m| m.get(&num).cloned());
        let timings = self.timing_cache.lock().ok().and_then(|m| m.get(&(rec.id, num)).cloned());

        let card_h = 264.0;
        let (rect, _) = ui.allocate_exact_size(vec2(w, card_h), Sense::hover());
        let p = ui.painter().clone();
        rounded_grad(&p, rect, 18.0, |q| {
            let t = ((q.y - rect.top()) / rect.height()).clamp(0.0, 1.0);
            mix(Color32::from_rgb(66, 30, 44), Color32::from_rgb(38, 18, 28), t)
        });
        p.rect_stroke(rect, 18.0, Stroke::new(1.0_f32, Color32::from_white_alpha(20)));

        // Header: "الآيات" + expand pill
        txt(&p, pos2(rect.right() - 16.0, rect.top() + 22.0), Align2::RIGHT_CENTER, "الآيات", 13.5, Color32::from_white_alpha(220), 120.0);
        let exp_r = Rect::from_min_size(pos2(rect.left() + 12.0, rect.top() + 10.0), vec2(74.0, 26.0));
        let exp_resp = click(ui, exp_r, "mini_lyr_exp");
        let et = hov(ui, &exp_resp);
        p.rect_filled(exp_r, 13.0, Color32::from_white_alpha((220.0 + 35.0 * et) as u8));
        txt(&p, exp_r.center(), Align2::CENTER_CENTER, "توسيع", 12.0, Color32::from_rgb(18, 14, 18), 70.0);
        if exp_resp.clicked() {
            self.view = View::Lyrics;
        }

        let Some(list) = ayahs.filter(|v| !v.is_empty()) else {
            txt(&p, rect.center(), Align2::CENTER_CENTER, "جاري تحميل الآيات...", 13.0, Color32::from_white_alpha(160), w - 32.0);
            return;
        };

        let elapsed_ms = (self.audio.elapsed_f32() * 1000.0) as u64;
        let active_idx = timings
            .as_ref()
            .and_then(|ts| {
                ts.iter()
                    .find(|t| elapsed_ms >= t.start_ms && elapsed_ms < t.end_ms)
                    .or_else(|| ts.iter().rev().find(|t| elapsed_ms >= t.start_ms))
                    .map(|t| t.ayah.saturating_sub(1))
            })
            .unwrap_or(0)
            .min(list.len().saturating_sub(1));

        let start = active_idx.saturating_sub(1);
        let end = (start + 3).min(list.len());
        let text_w = w - 28.0;
        let mut y = rect.top() + 44.0;
        let bottom_limit = rect.bottom() - 10.0;

        for idx in start..end {
            if y + 26.0 > bottom_limit {
                break;
            }
            let item = &list[idx];
            let is_active = idx == active_idx;
            let is_past = idx < active_idx;
            let mkey = format!("mini_{}_{}", num, item.number);
            if let Some((tid, msz)) = self.mushaf.render_block(ctx, &mkey, &item.text, 16.0, text_w, false) {
                let avail_h = (bottom_limit - y).max(0.0);
                let draw_h = msz.y.min(avail_h);
                if draw_h < 18.0 {
                    break;
                }
                let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, (draw_h / msz.y).clamp(0.0, 1.0)));
                let row_r = Rect::from_min_size(pos2(rect.right() - 14.0 - msz.x, y), vec2(msz.x, draw_h));
                let rresp = click(ui, row_r, ("m_ayah", num, item.number));
                let rt = hov(ui, &rresp);

                let base_col = if is_active {
                    Color32::WHITE
                } else if is_past {
                    Color32::from_rgba_unmultiplied(255, 255, 255, 130)
                } else {
                    Color32::from_rgba_unmultiplied(245, 215, 224, 110)
                };
                let col = mix(base_col, Color32::WHITE, rt * 0.7);
                egui::Image::new((tid, msz)).uv(uv).tint(col).paint_at(ui, row_r);

                if rresp.clicked() {
                    if let Some(ts) = timings.as_ref() {
                        if let Some(tm) = ts.iter().find(|x| x.ayah == item.number) {
                            self.audio.seek_secs(tm.start_ms as f32 / 1000.0);
                            self.last_active_ayah = item.number;
                        }
                    }
                }
                y += draw_h + 6.0;
            }
        }
    }
}
