use crate::app::*;

impl AdQuranApp {
    pub(in crate::app) fn app_menu_content(&mut self, ui: &mut egui::Ui, compact: bool, updates: updater::UpdateStatus) -> Option<View> {
        ui.spacing_mut().item_spacing.y = 2.0;
        let enhance = self.settings.enhance;
        if app_menu_row(ui, "تنقية الصوت", Some(enhance), |p, c, col| {
            ic_sparkle(p, c, 17.0, if enhance { GOLD_HI } else { col }, enhance);
        }) {
            self.set_audio_enhancement(!enhance);
        }
        ui.add_space(4.0);

        let mut destination = None;
        if app_menu_row(ui, "المفضلة", None, |p, c, col| ic_heart(p, c, 16.0, col, false)) {
            destination = Some(View::Liked);
        }
        if app_menu_row(ui, "التنزيلات", None, ic_download) {
            destination = Some(View::Downloads);
        }
        if app_menu_row(ui, "الإعدادات", None, |p, c, col| {
            for (y, x) in [(-4.0, -2.0), (0.0, 3.0), (4.0, -1.0)] {
                p.line_segment([c + vec2(-6.0, y), c + vec2(6.0, y)], Stroke::new(1.25_f32, col));
                p.circle_filled(c + vec2(x, y), 1.7, col);
            }
        }) {
            destination = Some(View::Settings);
        }
        if app_menu_row(ui, "الخصوصية والأمان", None, |p, c, col| {
            let stroke = Stroke::new(1.25_f32, col);
            let body = Rect::from_center_size(c + vec2(0.0, 2.5), vec2(12.0, 8.0));
            p.rect_stroke(body, 2.0, stroke);
            arc(p, c - vec2(0.0, 1.5), 3.6, 180.0, 360.0, stroke);
        }) {
            destination = Some(View::Privacy);
        }

        ui.add_space(5.0);
        let (sep_exit, _) = ui.allocate_exact_size(vec2(248.0, 1.0), Sense::hover());
        ui.painter().rect_filled(sep_exit, 0.0, Color32::from_white_alpha(20));
        ui.add_space(5.0);

        if app_menu_row(ui, "خروج نهائي", None, |p, c, col| {
            let stroke = Stroke::new(1.3_f32, col);
            // Door frame (open on left for RTL exit arrow)
            p.add(Shape::line(
                vec![
                    c + vec2(-1.0, -6.0),
                    c + vec2(5.5, -6.0),
                    c + vec2(5.5, 6.0),
                    c + vec2(-1.0, 6.0),
                ],
                stroke,
            ));
            // Arrow pointing left (exit)
            p.line_segment([c + vec2(2.0, 0.0), c + vec2(-6.0, 0.0)], stroke);
            p.add(Shape::line(
                vec![c + vec2(-3.0, -3.0), c + vec2(-6.0, 0.0), c + vec2(-3.0, 3.0)],
                stroke,
            ));
        }) {
            self.force_exit = true;
            self.save_current_progress(true);
            ui.memory_mut(|m| m.close_popup());
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }

        ui.add_space(5.0);
        let (sep, _) = ui.allocate_exact_size(vec2(248.0, 1.0), Sense::hover());
        ui.painter().rect_filled(sep, 0.0, Color32::from_white_alpha(20));
        ui.add_space(6.0);
        self.app_menu_updates(ui, updates);
        if compact {
            ui.add_space(6.0);
            let (sep2, _) = ui.allocate_exact_size(vec2(248.0, 1.0), Sense::hover());
            ui.painter().rect_filled(sep2, 0.0, Color32::from_white_alpha(20));
            ui.add_space(6.0);
            let (title, _) = ui.allocate_exact_size(vec2(248.0, 24.0), Sense::hover());
            txt(ui.painter(), title.right_center() - vec2(13.0, 0.0), Align2::RIGHT_CENTER,
                "الأقسام", 14.0, MUTED, title.width() - 26.0);
            for (label, view, _) in self.header_sections() {
                if app_menu_row(ui, label, None, |p, c, col| {
                    p.add(Shape::line(vec![c + vec2(2.0, -4.0), c + vec2(-2.0, 0.0), c + vec2(2.0, 4.0)],
                        Stroke::new(1.4_f32, col)));
                }) {
                    destination = Some(view);
                }
            }
        }
        destination
    }

    pub(in crate::app) fn app_menu_updates(&mut self, ui: &mut egui::Ui, updates: updater::UpdateStatus) {
        use updater::UpdateStatus;

        let downloading = self.updater.downloading.load(Ordering::Relaxed);
        let width = 248.0;

        // Section heading (Spotify "Your Updates" style, RTL)
        let (hdr, _) = ui.allocate_exact_size(vec2(width, 28.0), Sense::hover());
        txt(
            ui.painter(),
            pos2(hdr.right() - 12.0, hdr.center().y),
            Align2::RIGHT_CENTER,
            "تحديثات البرنامج",
            15.5,
            TEXT,
            width - 80.0,
        );
        if matches!(&updates, UpdateStatus::Available(_)) {
            let badge = Rect::from_center_size(pos2(hdr.left() + 30.0, hdr.center().y), vec2(40.0, 19.0));
            ui.painter().rect_filled(badge, 9.5, GOLD.gamma_multiply(0.24));
            ui.painter().rect_stroke(badge, 9.5, Stroke::new(1.0_f32, GOLD_HI.gamma_multiply(0.7)));
            txt(ui.painter(), badge.center(), Align2::CENTER_CENTER, "جديد", 11.5, GOLD_HI, 36.0);
        }

        let (headline, subtitle) = match &updates {
            UpdateStatus::Checking => (
                "جارٍ التحقق من التحديثات…".to_string(),
                format!("الإصدار الحالي {} — يتم الفحص الآن.", env!("CARGO_PKG_VERSION")),
            ),
            UpdateStatus::Current => (
                "أنت على آخر إصدار".to_string(),
                format!(
                    "الإصدار {} — ستظهر هنا إشعارات التحديثات الجديدة فور توفرها.",
                    env!("CARGO_PKG_VERSION")
                ),
            ),
            UpdateStatus::Available(info) if downloading => (
                format!("جارٍ تحميل الإصدار {}", info.version),
                "سيتم التثبيت تلقائياً فور اكتمال التحميل.".to_string(),
            ),
            UpdateStatus::Available(info) => (
                format!("الإصدار {} متاح الآن", info.version),
                info.notes
                    .first()
                    .cloned()
                    .unwrap_or_else(|| "يتوفر إصدار جديد من AD Quran جاهز للتثبيت.".to_string()),
            ),
            UpdateStatus::Unavailable => (
                "تعذّر التحقق من التحديثات".to_string(),
                "تحقق من اتصال الإنترنت ثم أعد المحاولة.".to_string(),
            ),
        };

        let sub_lines = wrap_lines(ui.painter(), &subtitle, 12.5, width - 36.0, true);
        let sub_count = sub_lines.len().min(3);
        let body_h = 68.0 + sub_count as f32 * 18.0 + 10.0;
        let (rect, _) = ui.allocate_exact_size(vec2(width, body_h), Sense::hover());
        let p = ui.painter();
        let cx = rect.center().x;

        // Centered status icon
        let icon_c = pos2(cx, rect.top() + 24.0);
        match &updates {
            UpdateStatus::Current => {
                p.add(Shape::line(
                    vec![
                        icon_c + vec2(-10.0, 0.5),
                        icon_c + vec2(-2.5, 8.0),
                        icon_c + vec2(11.0, -7.0),
                    ],
                    Stroke::new(2.2_f32, TEXT),
                ));
            }
            UpdateStatus::Available(_) if downloading => {
                let phase = (ui.input(|i| i.time) * 4.0) as f32;
                for (idx, dx) in [-10.0_f32, 0.0, 10.0].into_iter().enumerate() {
                    let pulse = 0.35 + 0.65 * ((phase - idx as f32 * 0.9).sin() * 0.5 + 0.5);
                    p.circle_filled(icon_c + vec2(dx, 0.0), 3.2, GOLD_HI.gamma_multiply(pulse));
                }
            }
            UpdateStatus::Available(_) => {
                p.circle_filled(icon_c, 16.0, GOLD.gamma_multiply(0.18));
                let stroke = Stroke::new(2.0_f32, GOLD_HI);
                p.line_segment([icon_c - vec2(0.0, 8.0), icon_c + vec2(0.0, 4.0)], stroke);
                p.add(Shape::line(
                    vec![
                        icon_c + vec2(-5.5, -1.0),
                        icon_c + vec2(0.0, 4.5),
                        icon_c + vec2(5.5, -1.0),
                    ],
                    stroke,
                ));
                p.line_segment([icon_c + vec2(-7.5, 8.5), icon_c + vec2(7.5, 8.5)], stroke);
            }
            UpdateStatus::Checking => {
                let phase = (ui.input(|i| i.time) * 3.5) as f32;
                for (idx, dx) in [-9.0_f32, 0.0, 9.0].into_iter().enumerate() {
                    let pulse = 0.45 + 0.55 * ((phase - idx as f32 * 0.9).sin() * 0.5 + 0.5);
                    p.circle_filled(icon_c + vec2(dx, 0.0), 2.8, MUTED.gamma_multiply(pulse));
                }
            }
            UpdateStatus::Unavailable => {
                p.circle_stroke(icon_c, 9.5, Stroke::new(1.7_f32, MUTED));
                p.line_segment([icon_c - vec2(0.0, 4.5), icon_c + vec2(0.0, 1.0)], Stroke::new(1.8_f32, MUTED));
                p.circle_filled(icon_c + vec2(0.0, 4.8), 1.3, MUTED);
            }
        }

        // Centered headline
        txt(p, pos2(cx, rect.top() + 52.0), Align2::CENTER_CENTER, &headline, 15.0, TEXT, width - 24.0);

        // Centered wrapped subtitle
        for (i, line) in sub_lines.iter().take(sub_count).enumerate() {
            let y = rect.top() + 74.0 + i as f32 * 18.0;
            txt(p, pos2(cx, y), Align2::CENTER_CENTER, line, 12.5, MUTED, width - 28.0);
        }

        match updates {
            UpdateStatus::Available(info) if !downloading => {
                // Primary full-width update CTA button
                let (btn_slot, _) = ui.allocate_exact_size(vec2(width, 38.0), Sense::hover());
                let btn_rect = btn_slot.shrink2(vec2(10.0, 2.0));
                let btn_resp = click(ui, btn_rect, "app_menu_update_now");
                let bt = hov(ui, &btn_resp);
                let bp = ui.painter();
                bp.rect_filled(btn_rect, 11.0, mix(GOLD, GOLD_HI, bt));
                txt(bp, btn_rect.center(), Align2::CENTER_CENTER, "تحديث الآن", 14.5, Color32::WHITE, btn_rect.width() - 16.0);
                if btn_resp.clicked() {
                    self.updater.start_silent_update(info.download_url);
                }

                // Expandable release notes inside the menu
                if !info.notes.is_empty() {
                    ui.add_space(4.0);
                    let toggle_lbl = if self.show_update_notes { "إخفاء ما الجديد" } else { "ما الجديد في هذا الإصدار؟" };
                    let (t_slot, _) = ui.allocate_exact_size(vec2(width, 28.0), Sense::hover());
                    let t_rect = t_slot.shrink2(vec2(10.0, 0.0));
                    let t_resp = click(ui, t_rect, "app_menu_update_notes");
                    let tt = hov(ui, &t_resp);
                    ui.painter().rect_filled(t_rect, 9.0, Color32::from_white_alpha((12.0 * tt) as u8));
                    txt(ui.painter(), t_rect.center(), Align2::CENTER_CENTER, toggle_lbl, 12.5, mix(MUTED, TEXT, tt), t_rect.width() - 12.0);
                    if t_resp.clicked() {
                        self.show_update_notes = !self.show_update_notes;
                    }

                    if self.show_update_notes {
                        ui.add_space(4.0);
                        let mut wrapped_items: Vec<Vec<String>> = Vec::new();
                        let mut total_lines = 0usize;
                        for note in info.notes.iter().take(5) {
                            let lines = wrap_lines(ui.painter(), note, 12.0, width - 48.0, true);
                            total_lines += lines.len().max(1);
                            wrapped_items.push(lines);
                        }
                        let card_h = 16.0 + total_lines as f32 * 17.5 + (wrapped_items.len().saturating_sub(1)) as f32 * 5.0;
                        let (n_slot, _) = ui.allocate_exact_size(vec2(width, card_h), Sense::hover());
                        let n_rect = n_slot.shrink2(vec2(10.0, 0.0));
                        let np = ui.painter();
                        np.rect_filled(n_rect, 10.0, Color32::from_rgb(20, 17, 21));
                        np.rect_stroke(n_rect, 10.0, Stroke::new(1.0_f32, Color32::from_white_alpha(12)));
                        let mut y = n_rect.top() + 14.0;
                        for lines in wrapped_items {
                            np.circle_filled(pos2(n_rect.right() - 12.0, y), 2.5, GOLD_HI);
                            for line in lines {
                                txt(np, pos2(n_rect.right() - 22.0, y), Align2::RIGHT_CENTER, &line, 12.0, TEXT, n_rect.width() - 32.0);
                                y += 17.5;
                            }
                            y += 5.0;
                        }
                    }
                }
                ui.add_space(4.0);
            }
            UpdateStatus::Unavailable => {
                if app_menu_row(ui, "إعادة التحقق", None, |p, c, col| ic_search(p, c, 15.0, col)) {
                    self.updater.check_for_updates();
                }
            }
            UpdateStatus::Checking | UpdateStatus::Available(_) => {
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(120));
            }
            UpdateStatus::Current => {}
        }
    }

    pub(in crate::app) fn set_audio_enhancement(&mut self, enabled: bool) {
        self.settings.enhance = enabled;
        self.audio.enhance.store(enabled, Ordering::SeqCst);
        save_settings(&self.settings);
    }
}
