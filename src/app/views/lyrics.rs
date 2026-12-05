use crate::app::*;

impl AdQuranApp {
    pub(in crate::app) fn ui_lyrics(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let Some(Track::Surah { rec_idx, num }) = self.track.clone() else {
            self.title_row(ui, "الآيات والتفسير المتزامن", "شغّل أي سورة لعرض الآيات والتفسير والترجمة متزامنة مع التلاوة");
            return;
        };
        let rec = &RECITERS[rec_idx];
        self.ensure_surah_lyrics_loaded(ctx, rec.id, num);

        let ayahs = self.ayah_cache.lock().ok().and_then(|m| m.get(&num).cloned());
        let timings = self.timing_cache.lock().ok().and_then(|m| m.get(&(rec.id, num)).cloned());
        let has_sync = timings.as_ref().map(|t| !t.is_empty()).unwrap_or(false);

        // Minimal Modern top bar inside the immersive canvas (dynamic spacing, zero overlap)
        let avail_w = ui.available_width();
        let (hdr, _) = ui.allocate_exact_size(vec2(avail_w, 54.0), Sense::hover());
        let hp = ui.painter().clone();
        let surah_lbl = format!("سورة {}  ·  {}", SURAHS[num - 1], rec.name);
        txt(&hp, pos2(hdr.right(), hdr.center().y), Align2::RIGHT_CENTER, &surah_lbl, 16.0, Color32::from_white_alpha(220), avail_w * 0.42);

        let pill_w = |lbl: &str| hp.layout_no_wrap(a(lbl), FontId::proportional(15.0), TEXT).size().x + 44.0;
        let mut lx = hdr.left();
        let bw = pill_w("إغلاق");
        let (back_r, _) = pill_abs(ui, lx + bw, hdr.center().y, "إغلاق", false, false);
        if back_r.clicked() {
            self.view = View::Home;
        }
        lx += bw + 14.0;

        for (lbl, mode) in [
            ("الكل", LyricsMode::Both),
            ("الترجمة", LyricsMode::English),
            ("التفسير الميسر", LyricsMode::Tafsir),
            ("الآيات فقط", LyricsMode::AyahOnly),
        ] {
            let mw = pill_w(lbl);
            let active = self.lyrics_mode == mode;
            let (mr, _) = pill_abs(ui, lx + mw, hdr.center().y, lbl, active, false);
            if mr.clicked() {
                self.lyrics_mode = mode;
            }
            lx += mw + 10.0;
        }

        ui.add_space(24.0);

        let Some(list) = ayahs else {
            let (rect, _) = ui.allocate_exact_size(vec2(avail_w, 160.0), Sense::hover());
            txt(&ui.painter().clone(), rect.center(), Align2::CENTER_CENTER, "جاري تحميل الآيات...", 20.0, Color32::from_white_alpha(180), avail_w);
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
            return;
        };
        if list.is_empty() {
            let (rect, _) = ui.allocate_exact_size(vec2(avail_w, 160.0), Sense::hover());
            txt(&ui.painter().clone(), rect.center(), Align2::CENTER_CENTER, "تعذر تحميل الآيات، تأكد من الاتصال بالإنترنت.", 18.0, Color32::from_white_alpha(180), avail_w);
            return;
        }

        let elapsed_ms = (self.audio.elapsed_f32() * 1000.0) as u64;
        let total_ms = self.audio.total_secs() * 1000;
        let active_ayah = if has_sync {
            timings
                .as_ref()
                .and_then(|ts| {
                    ts.iter()
                        .find(|t| elapsed_ms >= t.start_ms && elapsed_ms < t.end_ms)
                        .or_else(|| ts.iter().rev().find(|t| elapsed_ms >= t.start_ms))
                        .map(|t| t.ayah)
                })
                .unwrap_or(1)
        } else if total_ms > 0 {
            // Length-weighted proportional sync fallback for reciters without mp3quran timing
            let frac = (elapsed_ms as f64 / total_ms as f64).clamp(0.0, 0.9999);
            let total_chars: usize = list.iter().map(|a| a.text.chars().count().max(1)).sum();
            let target = (frac * total_chars as f64) as usize;
            let mut acc = 0usize;
            let mut found = list.last().map(|a| a.number).unwrap_or(1);
            for a in &list {
                acc += a.text.chars().count().max(1);
                if acc >= target {
                    found = a.number;
                    break;
                }
            }
            found
        } else {
            1
        };

        let scroll_now = active_ayah > 0 && active_ayah != self.last_active_ayah;
        if scroll_now {
            self.last_active_ayah = active_ayah;
        }

        // Focused centered reading column (borderless, pure typography fullscreen live view)
        let col_w = (avail_w - 60.0).clamp(360.0, 840.0);
        let col_pad = ((avail_w - col_w) * 0.5).max(0.0);
        let p_measure = ui.painter().clone();

        ui.add_space(24.0);

        // Standalone centered Basmalah header (HarfBuzz + Amiri Quran Uthmani)
        if num != 1 && num != 9 {
            let basmalah = "بِسْمِ ٱللَّهِ ٱلرَّحْمَٰنِ ٱلرَّحِيمِ";
            if let Some((tid, bsz)) = self.mushaf.render_block(ctx, "basmalah", basmalah, 30.0, col_w, true) {
                let (br, _) = ui.allocate_exact_size(vec2(avail_w, bsz.y), Sense::hover());
                let img_r = Rect::from_center_size(br.center(), bsz);
                egui::Image::new((tid, bsz))
                    .tint(Color32::from_rgba_unmultiplied(255, 224, 228, 235))
                    .paint_at(ui, img_r);
            }
            ui.add_space(14.0);
        } else {
            ui.add_space(16.0);
        }

        for item in &list {
            let is_active = active_ayah == item.number || (!has_sync && item.number == 1);
            let is_past = active_ayah > 0 && item.number < active_ayah;

            let ayah_size = self.settings.mushaf_size.clamp(24.0, 42.0);
            let mushaf_lines = mushaf::wrap_mushaf_lines(&item.text, ayah_size, col_w - 12.0);
            let ayah_h = ayah_size * 0.45 + mushaf_lines.len().max(1) as f32 * (ayah_size * 2.15) + ayah_size * 0.55;

            let show_tafsir = matches!(self.lyrics_mode, LyricsMode::Tafsir | LyricsMode::Both) && !item.tafsir.is_empty();
            let show_en = matches!(self.lyrics_mode, LyricsMode::English | LyricsMode::Both) && !item.en.is_empty();
            let tafsir_lines = if show_tafsir { wrap_lines(&p_measure, &item.tafsir, 15.5, col_w, true) } else { vec![] };
            let en_lines = if show_en { wrap_lines(&p_measure, &item.en, 14.5, col_w, false) } else { vec![] };

            let mut h = ayah_h + 4.0;
            if !tafsir_lines.is_empty() {
                h += 6.0 + tafsir_lines.len() as f32 * 25.0;
            }
            if !en_lines.is_empty() {
                h += 6.0 + en_lines.len() as f32 * 22.0;
            }

            let (full_row, _) = ui.allocate_exact_size(vec2(avail_w, h), Sense::hover());
            let col_rect = Rect::from_min_size(pos2(full_row.left() + col_pad, full_row.top()), vec2(col_w, h));
            let resp = click(ui, col_rect, ("ayah", num, item.number));
            let t = hov(ui, &resp);

            if scroll_now && is_active {
                ui.scroll_to_rect(col_rect, Some(Align::Center));
            }

            if ui.is_rect_visible(full_row) {
                // Smooth 280ms transition: 100% pure white for active Ayah, calm ~36–42% for surrounding Ayahs
                let act_t = ui.ctx().animate_bool_with_time(Id::new(("ayah_act", num, item.number)), is_active, 0.28);
                let dim_col = if is_past {
                    Color32::from_rgba_unmultiplied(245, 226, 232, 102) // ~40% opacity
                } else {
                    Color32::from_rgba_unmultiplied(238, 212, 222, 86)  // ~34% opacity
                };
                let base_col = mix(dim_col, Color32::WHITE, act_t);
                let acol = mix(base_col, Color32::WHITE, t * 0.85);
                let key = format!("a_{}_{}", num, item.number);
                if let Some((tid, msz)) = self.mushaf.render_block(ctx, &key, &item.text, ayah_size, col_w, false) {
                    let img_r = Rect::from_min_size(pos2(col_rect.right() - msz.x, col_rect.top()), msz);
                    egui::Image::new((tid, msz)).tint(acol).paint_at(ui, img_r);
                }

                let p = ui.painter().clone();
                let rx = col_rect.right();
                let mut y = col_rect.top() + ayah_h;

                if !tafsir_lines.is_empty() {
                    y += 6.0;
                    let tcol = if is_active {
                        Color32::from_rgba_unmultiplied(255, 232, 236, 205)
                    } else {
                        Color32::from_rgba_unmultiplied(235, 205, 214, 115)
                    };
                    for line in &tafsir_lines {
                        txt(&p, pos2(rx, y + 11.0), Align2::RIGHT_CENTER, line, 15.5, tcol, col_w + 12.0);
                        y += 25.0;
                    }
                }
                if !en_lines.is_empty() {
                    y += 6.0;
                    let ecol = if is_active {
                        Color32::from_rgba_unmultiplied(255, 196, 204, 215)
                    } else {
                        Color32::from_rgba_unmultiplied(220, 190, 200, 105)
                    };
                    for line in &en_lines {
                        let g = p.layout_no_wrap(line.clone(), FontId::proportional(14.5), ecol);
                        p.galley(pos2(col_rect.left(), y), g, ecol);
                        y += 22.0;
                    }
                }
            }

            if resp.clicked() {
                if let Some(ts) = timings.as_ref() {
                    if let Some(tm) = ts.iter().find(|x| x.ayah == item.number) {
                        self.audio.seek_secs(tm.start_ms as f32 / 1000.0);
                        self.last_active_ayah = item.number;
                    }
                }
            }
            ui.add_space(16.0);
        }

        if self.lyrics_mode != LyricsMode::AyahOnly {
            ui.add_space(12.0);
            let (ar, _) = ui.allocate_exact_size(vec2(avail_w, 28.0), Sense::hover());
            txt(
                &ui.painter().clone(),
                ar.center(),
                Align2::CENTER_CENTER,
                "مصدر التفسير والترجمة: موسوعة القرآن الكريم (QuranEnc.com · IslamHouse)",
                12.5,
                Color32::from_white_alpha(120),
                avail_w - 40.0,
            );
        }

        ui.add_space(120.0);
    }
}
