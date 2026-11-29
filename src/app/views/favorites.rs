use crate::app::*;

impl AdQuranApp {
    pub(in crate::app) fn ui_liked(&mut self, ui: &mut egui::Ui) {
        let count = match (self.liked.len(), self.liked_eps.len()) {
            (0, 0) => "لا توجد عناصر محفوظة".to_string(),
            (s, 0) => ar_count(s, "سورة واحدة", "سورتان", "سور", "سورة"),
            (0, e) => ar_count(e, "حلقة واحدة", "حلقتان", "حلقات", "حلقة"),
            (s, e) => format!(
                "{} · {}",
                ar_count(s, "سورة واحدة", "سورتان", "سور", "سورة"),
                ar_count(e, "حلقة واحدة", "حلقتان", "حلقات", "حلقة"),
            ),
        };
        let first_surah = self.liked.first().map(|x| (RECITERS.iter().position(|r| r.id == x.rec_id).unwrap_or(0), x.num));
        let first_ep = self.liked_eps.first().cloned();
        let has_any = first_surah.is_some() || first_ep.is_some();

        // Spotify-style lush gradient header
        let w = ui.available_width();
        let header_h = 224.0;
        let (hrect, _) = ui.allocate_exact_size(vec2(w, header_h), Sense::hover());
        let hp = ui.painter().clone();
        rounded_grad(&hp, hrect, 18.0, |q| {
            let fy = ((q.y - hrect.top()) / hrect.height()).clamp(0.0, 1.0);
            mix(Color32::from_rgb(108, 22, 46), Color32::from_rgb(34, 14, 22), fy)
        });
        let art_sz = 164.0;
        let art_rect = Rect::from_min_size(
            pos2(hrect.right() - art_sz - 28.0, hrect.center().y - art_sz * 0.5),
            Vec2::splat(art_sz),
        );
        hp.rect_filled(art_rect.translate(vec2(0.0, 8.0)), 14.0, Color32::from_black_alpha(90));
        rounded_grad(&hp, art_rect, 14.0, |q| {
            let fx = ((q.x - art_rect.left()) / art_rect.width()).clamp(0.0, 1.0);
            let fy = ((q.y - art_rect.top()) / art_rect.height()).clamp(0.0, 1.0);
            mix(GOLD_HI, Color32::from_rgb(66, 12, 30), (fx * 0.35 + fy * 0.65).clamp(0.0, 1.0))
        });
        ic_heart(&hp, art_rect.center(), 64.0, Color32::WHITE, true);

        let tx = art_rect.left() - 26.0;
        let max_tw = (tx - hrect.left() - 24.0).max(120.0);
        txt(&hp, pos2(tx, art_rect.top() + 26.0), Align2::RIGHT_CENTER, "قائمة تشغيل · مكتبتك الخاصة", 13.5, Color32::from_white_alpha(210), max_tw);
        txt(&hp, pos2(tx, art_rect.center().y - 4.0), Align2::RIGHT_CENTER, "المفضلة", 46.0, TEXT, max_tw);
        txt(&hp, pos2(tx, art_rect.bottom() - 22.0), Align2::RIGHT_CENTER, &format!("AD Quran · {count}"), 14.5, Color32::from_white_alpha(215), max_tw);

        // Action bar (Play + Shuffle, Spotify style)
        if has_any {
            ui.add_space(14.0);
            let (arow, _) = ui.allocate_exact_size(vec2(w, 56.0), Sense::hover());
            let play_c = pos2(arow.right() - 30.0, arow.center().y);
            let play_r = Rect::from_center_size(play_c, Vec2::splat(52.0));
            let play_resp = click(ui, play_r, "liked_play_all").on_hover_text(a("تشغيل الكل"));
            let pt = hov(ui, &play_resp);
            ui.painter().circle_filled(play_c, 26.0 + 1.5 * pt, mix(GOLD, GOLD_HI, pt));
            ic_play(ui.painter(), play_c + vec2(1.5, 0.0), 20.0, Color32::WHITE);
            if play_resp.clicked() {
                if let Some((ri, n)) = first_surah {
                    self.play_surah(ri, n);
                } else if let Some(ep) = first_ep.clone() {
                    self.play_liked_episode(&ep);
                }
            }

            // Shuffle / random liked item button
            let shuf_c = pos2(play_c.x - 62.0, arow.center().y);
            let shuf_r = Rect::from_center_size(shuf_c, Vec2::splat(40.0));
            let shuf_resp = click(ui, shuf_r, "liked_shuffle").on_hover_text(a("تشغيل عشوائي من المفضلة"));
            let st = hov(ui, &shuf_resp);
            ui.painter().circle_filled(shuf_c, 20.0, CARD_HI.gamma_multiply(st));
            let sc = mix(MUTED, TEXT, st);
            let stroke = Stroke::new(1.7_f32, sc);
            ui.painter().add(Shape::line(vec![shuf_c + vec2(-8.0, -5.0), shuf_c + vec2(-2.0, -5.0), shuf_c + vec2(3.0, 5.0), shuf_c + vec2(8.0, 5.0)], stroke));
            ui.painter().add(Shape::line(vec![shuf_c + vec2(-8.0, 5.0), shuf_c + vec2(-2.0, 5.0), shuf_c + vec2(3.0, -5.0), shuf_c + vec2(8.0, -5.0)], stroke));
            if shuf_resp.clicked() {
                let total = self.liked.len() + self.liked_eps.len();
                if total > 0 {
                    let pick = (ui.input(|i| (i.time * 1000.0) as usize)) % total;
                    if pick < self.liked.len() {
                        let item = &self.liked[pick];
                        let ri = RECITERS.iter().position(|r| r.id == item.rec_id).unwrap_or(0);
                        let num = item.num;
                        self.play_surah(ri, num);
                    } else if let Some(ep) = self.liked_eps.get(pick - self.liked.len()).cloned() {
                        self.play_liked_episode(&ep);
                    }
                }
            }
        }

        ui.add_space(12.0);
        if self.liked.is_empty() && self.liked_eps.is_empty() {
            let (rect, _) = ui.allocate_exact_size(vec2(w, 120.0), Sense::hover());
            let p = ui.painter().clone();
            ic_heart(&p, pos2(rect.center().x, rect.center().y - 22.0), 30.0, MUTED.gamma_multiply(0.5), false);
            txt(&p, pos2(rect.center().x, rect.center().y + 20.0), Align2::CENTER_CENTER, "لم تضف أي سورة أو حلقة بعد — اضغط على القلب بجانب أي سورة أو حلقة بودكاست", 14.5, MUTED, rect.width());
            return;
        }

        // Spotify-style table header
        let (th, _) = ui.allocate_exact_size(vec2(w, 30.0), Sense::hover());
        let tp = ui.painter();
        txt(tp, pos2(th.right() - 24.0, th.center().y), Align2::CENTER_CENTER, "#", 13.0, MUTED, 30.0);
        txt(tp, pos2(th.right() - 62.0, th.center().y), Align2::RIGHT_CENTER, "العنوان", 13.0, MUTED, 200.0);
        if w > 640.0 {
            txt(tp, pos2(th.center().x + 40.0, th.center().y), Align2::RIGHT_CENTER, "القارئ / المصدر", 13.0, MUTED, 220.0);
        }
        tp.line_segment([pos2(th.left() + 8.0, th.bottom()), pos2(th.right() - 8.0, th.bottom())], Stroke::new(1.0_f32, Color32::from_white_alpha(18)));
        ui.add_space(6.0);

        let tints = [
            Color32::from_rgb(47, 73, 127),
            Color32::from_rgb(42, 104, 75),
            Color32::from_rgb(118, 54, 76),
            Color32::from_rgb(132, 102, 57),
            Color32::from_rgb(87, 66, 125),
            Color32::from_rgb(131, 76, 56),
            Color32::from_rgb(42, 99, 113),
            Color32::from_rgb(100, 107, 67),
        ];

        let mut row_num = 1usize;
        if !self.liked.is_empty() {
            let snapshot = self.liked.clone();
            for (i, item) in snapshot.iter().enumerate() {
                let rec_idx = RECITERS.iter().position(|r| r.id == item.rec_id).unwrap_or(0);
                let playing = self.is_playing_surah(rec_idx, item.num);
                let (rect, _) = ui.allocate_exact_size(vec2(w, 58.0), Sense::hover());
                let resp = click(ui, rect, ("lk_row", i));
                let t = hov(ui, &resp);
                let bg = if playing { GOLD.gamma_multiply(0.11) } else { Color32::from_white_alpha((13.0 * t) as u8) };
                ui.painter().rect_filled(rect, 10.0, bg);

                let num_c = pos2(rect.right() - 24.0, rect.center().y);
                if playing || t > 0.35 {
                    ic_play(ui.painter(), num_c, 13.0, if playing { GOLD_HI } else { TEXT });
                } else {
                    txt(ui.painter(), num_c, Align2::CENTER_CENTER, &row_num.to_string(), 14.0, MUTED, 28.0);
                }

                let thumb = Rect::from_center_size(pos2(rect.right() - 72.0, rect.center().y), Vec2::splat(40.0));
                self.cover_art(ui, thumb, item.num, 7.0, Some(tints[item.num % tints.len()]));

                let tx = thumb.left() - 14.0;
                let title_col = if playing { GOLD_HI } else { TEXT };
                let title_w = if w > 640.0 { (tx - (rect.center().x + 56.0)).max(120.0) } else { (tx - rect.left() - 60.0).max(120.0) };
                txt(ui.painter(), pos2(tx, rect.center().y - 9.0), Align2::RIGHT_CENTER, &format!("سورة {}", SURAHS[item.num - 1]), 15.0, title_col, title_w);
                txt(ui.painter(), pos2(tx, rect.center().y + 11.0), Align2::RIGHT_CENTER, &item.rec_name, 12.5, MUTED, title_w);
                if w > 640.0 {
                    txt(ui.painter(), pos2(rect.center().x + 40.0, rect.center().y), Align2::RIGHT_CENTER, "تلاوة قرآنية", 13.0, MUTED, 200.0);
                }

                let hc = pos2(rect.left() + 26.0, rect.center().y);
                let hresp = click(ui, Rect::from_center_size(hc, Vec2::splat(32.0)), ("lk_heart", i));
                ic_heart(ui.painter(), hc, 17.0, GOLD_HI, true);
                if hresp.clicked() {
                    self.toggle_like(rec_idx, item.num);
                } else if resp.clicked() {
                    self.play_surah(rec_idx, item.num);
                }
                row_num += 1;
            }
        }
        if !self.liked_eps.is_empty() {
            if !self.liked.is_empty() {
                ui.add_space(10.0);
                self.section(ui, "حلقات البودكاست المفضلة", None);
            }
            let ep_snap = self.liked_eps.clone();
            for (i, item) in ep_snap.iter().enumerate() {
                let playing = self.is_playing_ep_url(&item.url);
                let pod_idx = PODCASTS.iter().position(|p| p.id == item.pod_id).unwrap_or(0);
                let cover = PODCASTS.get(pod_idx).map(|p| p.cover).unwrap_or("");
                let (rect, _) = ui.allocate_exact_size(vec2(w, 58.0), Sense::hover());
                let resp = click(ui, rect, ("lkep_row", i));
                let t = hov(ui, &resp);
                let bg = if playing { GOLD.gamma_multiply(0.11) } else { Color32::from_white_alpha((13.0 * t) as u8) };
                ui.painter().rect_filled(rect, 10.0, bg);

                let num_c = pos2(rect.right() - 24.0, rect.center().y);
                if playing || t > 0.35 {
                    ic_play(ui.painter(), num_c, 13.0, if playing { GOLD_HI } else { TEXT });
                } else {
                    txt(ui.painter(), num_c, Align2::CENTER_CENTER, &row_num.to_string(), 14.0, MUTED, 28.0);
                }

                let thumb = Rect::from_center_size(pos2(rect.right() - 72.0, rect.center().y), Vec2::splat(40.0));
                self.image_box(ui, thumb, cover, 7.0, &item.pod_title);

                let tx = thumb.left() - 14.0;
                let title_col = if playing { GOLD_HI } else { TEXT };
                let title_w = if w > 640.0 { (tx - (rect.center().x + 56.0)).max(120.0) } else { (tx - rect.left() - 60.0).max(120.0) };
                txt(ui.painter(), pos2(tx, rect.center().y - 9.0), Align2::RIGHT_CENTER, &item.ep_name, 15.0, title_col, title_w);
                txt(ui.painter(), pos2(tx, rect.center().y + 11.0), Align2::RIGHT_CENTER, &item.speaker, 12.5, MUTED, title_w);
                if w > 640.0 {
                    txt(ui.painter(), pos2(rect.center().x + 40.0, rect.center().y), Align2::RIGHT_CENTER, &item.pod_title, 13.0, MUTED, 200.0);
                }

                let hc = pos2(rect.left() + 26.0, rect.center().y);
                let hresp = click(ui, Rect::from_center_size(hc, Vec2::splat(32.0)), ("lkep_heart", i));
                ic_heart(ui.painter(), hc, 17.0, GOLD_HI, true);
                if hresp.clicked() {
                    self.toggle_like_ep(pod_idx, item.ep_name.clone(), item.url.clone());
                } else if resp.clicked() {
                    self.play_liked_episode(item);
                }
                row_num += 1;
            }
        }
    }
}
