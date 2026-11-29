use super::*;

impl AdQuranApp {
    /// Image (cover-cropped, fades in when loaded) with a calm placeholder.
    pub(in crate::app) fn image_box(&mut self, ui: &egui::Ui, rect: Rect, url: &str, r: f32, letter: &str) {
        let ctx = ui.ctx().clone();
        let p = ui.painter().clone();
        p.rect_filled(rect, Rounding::same(r), mix(WINE, CARD_HI, 0.4));
        let tex = self.images.get(&ctx, url).map(|t| (t.id(), t.size_vec2()));
        let t = if url.is_empty() {
            0.0
        } else if url.starts_with("builtin:") && tex.is_some() {
            1.0
        } else {
            ctx.animate_bool_with_time(Id::new(("imgfade", url)), tex.is_some(), 0.45)
        };
        if let Some((tid, size)) = tex {
            let ta = rect.width() / rect.height();
            let ia = size.x / size.y;
            let uv = if ia > ta {
                let u = (1.0 - ta / ia) / 2.0;
                Rect::from_min_max(pos2(u, 0.0), pos2(1.0 - u, 1.0))
            } else {
                let h_frac = ia / ta;
                let v_top = (1.0 - h_frac) * 0.14;
                Rect::from_min_max(pos2(0.0, v_top), pos2(1.0, v_top + h_frac))
            };
            egui::Image::new((tid, size))
                .uv(uv)
                .rounding(Rounding::same(r))
                .tint(Color32::from_white_alpha((t * 255.0) as u8))
                .paint_at(ui, rect);
        }
        if t < 1.0 {
            let first: String = letter.chars().next().map(|c| c.to_string()).unwrap_or_default();
            txt(&p, rect.center(), Align2::CENTER_CENTER, &first, (rect.width() * 0.4).max(12.0), GOLD.gamma_multiply(1.0 - t), 1e6);
        }
    }

    pub(in crate::app) fn cover_art(&mut self, ui: &egui::Ui, rect: Rect, num: usize, r: f32, tint: Option<Color32>) {
        let title = SURAHS[num - 1];
        let ctx = ui.ctx().clone();
        let painter = ui.painter().clone();
        painter.rect_filled(rect, Rounding::same(r), mix(WINE, CARD_HI, 0.4));

        // Deterministic per-surah crop & zoom so the single Haram cover feels unique on every card.
        // Note: egui::Image::uv requires u0 < u1 and v0 < v1 (no inverted UVs).
        const VARIATIONS: [(f32, f32, f32); 8] = [
            (1.06, 0.00, 0.00),
            (1.32, -0.11, -0.04),
            (1.26, 0.10, 0.04),
            (1.36, -0.08, 0.07),
            (1.20, 0.11, -0.05),
            (1.30, 0.02, 0.08),
            (1.24, -0.10, 0.03),
            (1.16, 0.07, -0.02),
        ];
        let (zoom, pan_x, pan_y) = VARIATIONS[num % VARIATIONS.len()];

        if let Some((tid, size)) = self.images.get(&ctx, data::SURAH_COVER).map(|t| (t.id(), t.size_vec2())) {
            let ta = rect.width() / rect.height();
            let ia = size.x / size.y;
            let (mut u0, mut u1, mut v0, mut v1) = if ia > ta {
                let u = (1.0 - ta / ia) / 2.0;
                (u, 1.0 - u, 0.0, 1.0)
            } else {
                let h_frac = ia / ta;
                let v_top = (1.0 - h_frac) * 0.14;
                (0.0, 1.0, v_top, v_top + h_frac)
            };
            let uw = (u1 - u0) / zoom;
            let vh = (v1 - v0) / zoom;
            let uc = ((u0 + u1) * 0.5 + pan_x).clamp(uw * 0.5, 1.0 - uw * 0.5);
            let vc = ((v0 + v1) * 0.5 + pan_y).clamp(vh * 0.5, 1.0 - vh * 0.5);
            u0 = uc - uw * 0.5;
            u1 = uc + uw * 0.5;
            v0 = vc - vh * 0.5;
            v1 = vc + vh * 0.5;
            let uv = Rect::from_min_max(pos2(u0, v0), pos2(u1, v1));
            let img_tint = tint
                .map(|c| mix(Color32::WHITE, c, 0.24))
                .unwrap_or(Color32::WHITE);
            egui::Image::new((tid, size))
                .uv(uv)
                .rounding(Rounding::same(r))
                .tint(img_tint)
                .paint_at(ui, rect);
        }

        if let Some(tint) = tint {
            let mirror_grad = num % 2 == 1;
            rounded_grad(&painter, rect, r, |point| {
                let fy = ((point.y - rect.top()) / rect.height()).clamp(0.0, 1.0);
                let fx = ((point.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
                let diag = if mirror_grad { (1.0 - fy) * 0.7 + fx * 0.3 } else { (1.0 - fy) * 0.7 + (1.0 - fx) * 0.3 };
                tint.gamma_multiply(0.08 + diag * 0.30)
            });
        }
        let width = rect.width();
        let center_x = rect.center().x;
        let title_color = Color32::from_rgb(250, 244, 234);
        let mut title_font = FontId::proportional((width * 0.15).clamp(14.0, 38.0));
        let shaped_title = a(title);
        let title_width = painter.layout_no_wrap(shaped_title.clone(), title_font.clone(), title_color).size().x;
        title_font.size *= (width * 0.86 / title_width).min(1.0);

        if width >= 72.0 {
            txt(
                &painter,
                pos2(center_x, rect.top() + rect.height() * 0.14),
                Align2::CENTER_CENTER,
                &format!("سورة {num}"),
                (width * 0.08).clamp(9.0, 16.0),
                Color32::from_rgb(220, 204, 181),
                width * 0.86,
            );
            painter.text(
                pos2(center_x, rect.top() + rect.height() * 0.28),
                Align2::CENTER_CENTER,
                shaped_title,
                title_font,
                title_color,
            );
        }
    }

    /// A hero banner (home / reciter / podcast / liked). Returns the index of the clicked action.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::app) fn banner(&mut self, ui: &mut egui::Ui, h: f32, art: Art, kicker: &str, title: &str, sub: &str, actions: &[(&str, bool, bool)]) -> Option<usize> {
        let w = ui.available_width();
        let (rect, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
        let p = ui.painter().clone();
        let r = 24.0;
        if matches!(self.view, View::Reciter(_)) {
            rounded_grad(&p, rect, r, |point| {
                let t = ((point.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
                mix(CARD, Color32::from_rgb(43, 36, 39), 0.8 * t)
            });
        } else {
            p.rect_filled(rect, Rounding::same(r), CARD);
        }
        p.rect_stroke(rect, Rounding::same(r), Stroke::new(1.0_f32, Color32::from_white_alpha(18)));

        // Cinematic Ayah quote card on the left side of Surah Al-Kahf hero
        if matches!(art, Art::Surah(18, _)) && rect.width() > 940.0 {
            let qrect = Rect::from_min_size(pos2(rect.left() + 28.0, rect.center().y - 46.0), vec2(320.0, 92.0));
            p.rect_filled(qrect, 14.0, Color32::from_rgba_unmultiplied(0, 0, 0, 95));
            p.rect_stroke(qrect, 14.0, Stroke::new(1.0_f32, Color32::from_white_alpha(18)));
            p.rect_filled(Rect::from_min_size(pos2(qrect.right() - 4.0, qrect.top() + 18.0), vec2(3.0, qrect.height() - 36.0)), 2.0, GOLD);
            txt(&p, pos2(qrect.right() - 18.0, qrect.center().y - 14.0), Align2::RIGHT_CENTER, "إِنَّهُمْ فِتْيَةٌ آمَنُوا بِرَبِّهِمْ وَزِدْنَاهُمْ هُدًى", 14.5, TEXT, 285.0);
            txt(&p, pos2(qrect.right() - 18.0, qrect.center().y + 18.0), Align2::RIGHT_CENTER, "سورة الكهف · مكية · 110 آيات", 12.0, GOLD_HI, 285.0);
        }

        // art
        let sz = h - 56.0;
        let art_rect = Rect::from_min_size(pos2(rect.right() - 28.0 - sz, rect.top() + 28.0), Vec2::splat(sz));
        let circle = matches!(art, Art::Photo(_, _, true));
        let ar_r = if circle { sz / 2.0 } else { 16.0 };
        p.add(Shadow { offset: vec2(0.0, 14.0), blur: 34.0, spread: 0.0, color: Color32::from_black_alpha(150) }.as_shape(art_rect, Rounding::same(ar_r)));
        match art {
            Art::Surah(n, _) => self.cover_art(ui, art_rect, n, ar_r, None),
            Art::Photo(url, letter, _) => self.image_box(ui, art_rect, url, ar_r, letter),
            Art::Heart => {
                rounded_grad(&p, art_rect, ar_r, |q| mix(ROSE, WINE, ((q.y - art_rect.top()) / art_rect.height()).clamp(0.0, 1.0)));
                ic_heart(&p, art_rect.center(), sz * 0.42, Color32::WHITE, true);
            }
        }

        // text block
        let xr = art_rect.left() - 32.0;
        let max_w = (xr - rect.left() - 28.0).max(120.0);
        let block_h = 20.0 + 52.0 + if sub.is_empty() { 0.0 } else { 28.0 } + if actions.is_empty() { 0.0 } else { 70.0 };
        let mut y = rect.center().y - block_h / 2.0;
        let kicker_rect = txt(&p, pos2(xr, y + 10.0), Align2::RIGHT_CENTER, kicker, 13.5, GOLD, max_w);
        y += 20.0;
        let tsize = if matches!(self.view, View::Reciter(_)) && max_w >= 420.0 {
            42.0
        } else if title.chars().count() > 24 { 26.0 } else { 36.0 };
        let title_rect = txt(&p, pos2(xr, y + 26.0), Align2::RIGHT_CENTER, title, tsize, TEXT, max_w);
        y += 52.0;
        if !sub.is_empty() {
            txt(&p, pos2(xr, y + 14.0), Align2::RIGHT_CENTER, sub, 14.0, MUTED, max_w);
            y += 28.0;
        }
        let mut clicked = None;
        if !actions.is_empty() {
            let cy = y + 22.0 + 22.0;
            let mut right = xr;
            for (i, (label, filled, play)) in actions.iter().enumerate() {
                let (resp, left) = pill_abs(ui, right, cy, label, *filled, *play);
                if resp.clicked() {
                    clicked = Some(i);
                }
                right = left - 12.0;
            }
        }
        if let Art::Surah(num, rec_idx) = art {
            let cover = click(ui, art_rect, "hero_recitation_cover")
                .on_hover_text(a("فتح سور المصحف"));
            let open = text_link(ui, title_rect, "hero_recitation_title", "فتح سور المصحف");
            if cover.clicked() || open {
                self.open_reciter(rec_idx, Some(num));
            }
            if text_link(ui, kicker_rect, "hero_reciter_name", "فتح صفحة القارئ") {
                self.open_reciter(rec_idx, None);
            }
        }
        clicked
    }

    pub(in crate::app) fn section(&mut self, ui: &mut egui::Ui, title: &str, more: Option<View>) {
        ui.add_space(28.0);
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::hover());
        let p = ui.painter().clone();
        txt(&p, rect.right_center(), Align2::RIGHT_CENTER, title, 22.0, TEXT, rect.width() * 0.7);
        if let Some(v) = more {
            let r = Rect::from_min_size(rect.left_top(), vec2(100.0, rect.height()));
            let resp = click(ui, r, ("more", title));
            let t = hov(ui, &resp);
            txt(&p, r.left_center(), Align2::LEFT_CENTER, "عرض الكل", 13.5, mix(MUTED, GOLD, t), 100.0);
            if resp.clicked() {
                self.view = v;
            }
        }
        ui.add_space(12.0);
    }

    pub(in crate::app) fn media_card(&mut self, ui: &mut egui::Ui, rect: Rect, key: (&str, usize), art: CardArt, title: &str, sub: &str, sub_col: Color32) -> Option<CardAction> {
        let resp = click(ui, rect, key);
        let t = ui.ctx().animate_bool_with_time(resp.id.with("hov"), resp.contains_pointer() || resp.has_focus(), 0.14);
        let p = ui.painter().clone();
        let vis = rect.translate(vec2(0.0, -4.0 * t));
        if t > 0.01 {
            p.add(Shadow { offset: vec2(0.0, 12.0), blur: 26.0, spread: 0.0, color: Color32::from_black_alpha((130.0 * t) as u8) }.as_shape(vis, Rounding::same(18.0)));
        }
        p.rect_filled(vis, 18.0, mix(CARD, CARD_HI, t));
        let side = vis.width() - 24.0;
        let art_rect = Rect::from_min_size(vis.min + vec2(12.0, 12.0), Vec2::splat(side));
        let centered = matches!(art, CardArt::Circle(_, _));
        let is_surah = matches!(art, CardArt::Surah(_, _));
        match art {
            CardArt::Surah(n, tint) => self.cover_art(ui, art_rect, n, 13.0, Some(tint)),
            CardArt::Photo(url, letter) => self.image_box(ui, art_rect, url, 13.0, letter),
            CardArt::Circle(url, letter) => {
                self.image_box(ui, art_rect, url, side / 2.0, letter);
                p.circle_stroke(art_rect.center(), side / 2.0 + 3.0, Stroke::new(2.0_f32, GOLD.gamma_multiply(t)));
            }
        }
        let mut play = false;
        if !centered {
            let c = pos2(art_rect.left() + 12.0 + 21.0, art_rect.bottom() - 12.0 - 21.0 + (1.0 - t) * 10.0);
            let mut play_opacity = t;
            if is_surah {
                let play_rect = Rect::from_center_size(c, Vec2::splat(42.0));
                let control = click(ui, play_rect, (key, "play")).on_hover_text(a("تشغيل السورة"));
                control.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "تشغيل السورة"));
                play = control.clicked();
                if control.has_focus() {
                    play_opacity = 1.0;
                }
            }
            p.add(Shadow { offset: vec2(0.0, 4.0), blur: 12.0, spread: 0.0, color: Color32::from_black_alpha((110.0 * play_opacity) as u8) }.as_shape(Rect::from_center_size(c, Vec2::splat(42.0)), Rounding::same(21.0)));
            p.circle_filled(c, 21.0, GOLD.gamma_multiply(play_opacity));
            ic_play(&p, c, 17.0, INK.gamma_multiply(play_opacity));
        }
        let (x, al) = if centered { (vis.center().x, Align2::CENTER_CENTER) } else { (vis.right() - 14.0, Align2::RIGHT_CENTER) };
        let tw = vis.width() - 28.0;
        txt(&p, pos2(x, art_rect.bottom() + 22.0), al, title, 15.0, TEXT, tw);
        let sub_rect = txt(&p, pos2(x, art_rect.bottom() + 43.0), al, sub, 12.5, sub_col, tw);
        if is_surah && text_link(ui, sub_rect, (key, "reciter"), "فتح صفحة القارئ") {
            Some(CardAction::Reciter)
        } else if play {
            Some(CardAction::Play)
        } else if resp.clicked() {
            Some(CardAction::Open)
        } else {
            None
        }
    }

    /// Track row for lists. Returns (row_clicked, heart_clicked).
    #[allow(clippy::too_many_arguments)]
    pub(in crate::app) fn list_row(&mut self, ui: &mut egui::Ui, key: (&str, usize), num: Option<usize>, title: &str, sub: &str, playing: bool, heart: Option<bool>, download: Option<Track>) -> (bool, bool) {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 62.0), Sense::hover());
        let row = click(ui, rect, key);
        let t = hov(ui, &row);
        let cy = rect.center().y;
        let mut heart_clicked = false;
        let hrect = Rect::from_center_size(pos2(rect.left() + 36.0, cy), Vec2::splat(42.0));
        let hr = if heart.is_some() { Some(click(ui, hrect, (key.0, key.1 + 100_000))) } else { None };
        let download_center = pos2(rect.left() + if heart.is_some() { 81.0 } else { 36.0 }, cy);
        let download_button = download.as_ref().map(|_| {
            let rect = Rect::from_center_size(download_center, Vec2::splat(42.0));
            click(ui, rect, (key, "download"))
                .on_hover_text(a("تنزيل للاستماع بدون إنترنت"))
        });
        if ui.is_rect_visible(rect) {
            let p = ui.painter().clone();
            let bg = if playing { GOLD.gamma_multiply(0.10) } else { Color32::from_white_alpha((12.0 * t) as u8) };
            p.rect_filled(rect, 14.0, bg);
            let nx = rect.right() - 36.0;
            if playing {
                ic_eq(&p, pos2(nx, cy - 4.0), ui.input(|i| i.time), GOLD);
            } else if let Some(n) = num {
                txt(&p, pos2(nx, cy), Align2::CENTER_CENTER, &n.to_string(), 15.0, MUTED.gamma_multiply(1.0 - t), 40.0);
                ic_play(&p, pos2(nx, cy), 14.0, TEXT.gamma_multiply(t));
            }
            let tx = rect.right() - 72.0;
            let tc = if playing { GOLD } else { TEXT };
            let maxw = rect.width() - if download.is_some() && heart.is_some() { 183.0 } else { 160.0 };
            if sub.is_empty() {
                txt(&p, pos2(tx, cy), Align2::RIGHT_CENTER, title, 16.5, tc, maxw);
            } else {
                txt(&p, pos2(tx, cy - 10.0), Align2::RIGHT_CENTER, title, 16.5, tc, maxw);
                txt(&p, pos2(tx, cy + 12.0), Align2::RIGHT_CENTER, sub, 12.5, MUTED, maxw);
            }
            if let (Some(liked), Some(hr)) = (heart, hr.as_ref()) {
                let th = hov(ui, hr);
                let s = 19.0 * (1.0 + 0.15 * th);
                if liked {
                    ic_heart(&p, hrect.center(), s, ROSE, true);
                } else {
                    ic_heart(&p, hrect.center(), s, MUTED.gamma_multiply(0.45 + 0.55 * t.max(th)), false);
                }
            }
            if let Some(button) = &download_button {
                ic_download(&p, download_center, if button.hovered() { TEXT } else { MUTED });
            }
        }
        if let Some(hr) = hr {
            heart_clicked = hr.clicked();
        }
        let download_clicked = download_button.is_some_and(|button| button.clicked());
        if download_clicked {
            if let Some(track) = download {
                self.download_track(track);
                self.view = View::Downloads;
            }
        }
        (row.clicked() && !heart_clicked && !download_clicked, heart_clicked)
    }

    /// Small info/next card used in the Now-Playing panel.
    pub(in crate::app) fn info_card(&self, ui: &mut egui::Ui, key: &str, label: &str, value: &str, play: bool) -> egui::Response {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 72.0), Sense::hover());
        let resp = if play { click(ui, rect, key) } else { ui.interact(rect, ui.id().with(key), Sense::hover()) };
        let t = if play { hov(ui, &resp) } else { 0.0 };
        let p = ui.painter().clone();
        p.rect_filled(rect, 16.0, mix(CARD, CARD_HI, t));
        txt(&p, pos2(rect.right() - 18.0, rect.center().y - 12.0), Align2::RIGHT_CENTER, label, 12.5, GOLD, rect.width() - 90.0);
        txt(&p, pos2(rect.right() - 18.0, rect.center().y + 12.0), Align2::RIGHT_CENTER, value, 15.5, TEXT, rect.width() - 90.0);
        if play {
            let c = pos2(rect.left() + 34.0, rect.center().y);
            p.circle_filled(c, 18.0, mix(Color32::from_white_alpha(20), GOLD, t));
            ic_play(&p, c, 14.0, mix(TEXT, INK, t));
        }
        resp
    }
}
