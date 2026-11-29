use crate::app::*;

impl AdQuranApp {
    pub(in crate::app) fn top_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("topbar")
            .exact_height(58.0)
            .show_separator_line(false)
            .frame(egui::Frame::none().fill(BG).inner_margin(Margin::symmetric(26.0, 0.0)))
            .show(ctx, |ui| {
                let row = ui.max_rect();
                let cy = row.center().y;
                let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                let drag_resp = ui.interact(row, ui.id().with("tb_drag"), Sense::click_and_drag());
                if drag_resp.double_clicked() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
                } else if drag_resp.drag_started_by(egui::PointerButton::Primary) {
                    ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                }

                self.top_window_controls(ui, pos2(row.left(), cy), maximized);
                let emblem_r = Rect::from_center_size(pos2(row.right() - 18.0, cy), Vec2::splat(36.0));
                if let Some(tex) = &self.logo_tex {
                    egui::Image::new((tex.id(), tex.size_vec2()))
                        .fit_to_exact_size(emblem_r.size())
                        .rounding(Rounding::same(10.0))
                        .paint_at(ui, emblem_r);
                }
                let brand = txt(ui.painter(), pos2(emblem_r.left() - 9.0, cy), Align2::RIGHT_CENTER,
                    "القرآن", 19.0, TEXT, 100.0);
                let menu_center = pos2(brand.left() - 29.0, cy);
                let sections = self.header_sections();
                let widths = sections.each_ref().map(|(label, _, _)| {
                    ui.painter().layout_no_wrap(a(label), FontId::proportional(15.0), TEXT).size().x + 20.0
                });
                let nav_gap = 4.0;
                let nav_width = widths.iter().sum::<f32>() + nav_gap * (sections.len() - 1) as f32;
                let nav_right = menu_center.x - 29.0;
                let search_start = row.left() + 118.0;
                let compact = nav_right - nav_width - 14.0 < search_start + 172.0;
                let search_end = if compact { nav_right } else { nav_right - nav_width - 14.0 };
                let search_width = (search_end - search_start).clamp(0.0, 420.0);
                if search_width >= 64.0 {
                    let half = search_width * 0.5;
                    let left = (row.center().x - half).min(search_end - search_width).max(search_start);
                    let cx = left + half;
                    self.top_search(ui, Rect::from_center_size(pos2(cx, cy), vec2(search_width, 38.0)));
                }
                if !compact {
                    let mut right = nav_right;
                    for ((label, view, active), width) in sections.into_iter().zip(widths) {
                        let rect = Rect::from_min_size(pos2(right - width, cy - 16.0), vec2(width, 32.0));
                        if nav_item(ui, rect, label, active).clicked() {
                            self.navigate(view);
                        }
                        right = rect.left() - nav_gap;
                    }
                }
                self.top_app_menu(ui, menu_center, compact);
            });
    }

    pub(in crate::app) fn top_app_menu(&mut self, ui: &egui::Ui, center: Pos2, compact: bool) {
        let popup_id = ui.id().with("app_menu");
        let updates = self.updater.status();
        let has_update = matches!(&updates, updater::UpdateStatus::Available(_));
        let tooltip = if has_update {
            "قائمة البرنامج · يوجد تحديث جديد!"
        } else {
            "قائمة البرنامج"
        };
        let rect = Rect::from_center_size(center, Vec2::splat(34.0));
        let trigger = click(ui, rect, "app_menu_trigger").on_hover_text(a(tooltip));
        if trigger.clicked() {
            ui.memory_mut(|m| m.toggle_popup(popup_id));
        }
        let open = ui.memory(|m| m.is_popup_open(popup_id));
        trigger.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, open, tooltip));
        let hover = hov(ui, &trigger).max(if trigger.has_focus() || open { 1.0 } else { 0.0 });
        let p = ui.painter();
        let fill = if open { Color32::from_rgb(55, 30, 39) } else { CARD_HI };
        p.rect_filled(rect, 11.0, fill.gamma_multiply(hover));
        for offset in [-5.0, 0.0, 5.0] {
            p.circle_filled(center + vec2(offset, 0.0), 1.45, mix(MUTED, TEXT, hover));
        }
        if has_update {
            // Soft breathing notification lamp on the corner of the menu button
            let pulse = ((ui.input(|i| i.time) * 2.8).sin() as f32 * 0.5 + 0.5).clamp(0.0, 1.0);
            let lamp = center + vec2(11.0, -10.0);
            p.circle_filled(lamp, 6.2 + 2.4 * pulse, GOLD_HI.gamma_multiply(0.14 + 0.22 * pulse));
            p.circle_filled(lamp, 4.5, BG);
            p.circle_filled(lamp, 3.2, Color32::from_rgb(255, 76, 86));
            p.circle_filled(lamp + vec2(-0.8, -0.8), 1.0, Color32::from_white_alpha(190));
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(80));
        }
        if !open {
            return;
        }

        let anchor = rect.right_bottom() + vec2(0.0, 12.0);
        let max_height = (ui.ctx().screen_rect().bottom() - anchor.y - 26.0).max(80.0);
        let popup = egui::Area::new(popup_id)
            .kind(egui::UiKind::Popup)
            .order(egui::Order::Foreground)
            .pivot(Align2::RIGHT_TOP)
            .fixed_pos(anchor)
            .default_width(264.0)
            .show(ui.ctx(), |ui| {
                egui::Frame::none()
                    .fill(Color32::from_rgb(27, 23, 27))
                    .stroke(Stroke::new(1.0_f32, Color32::from_white_alpha(16)))
                    .rounding(Rounding::same(14.0))
                    .inner_margin(Margin::same(8.0))
                    .shadow(Shadow { offset: vec2(0.0, 10.0), blur: 28.0, spread: 0.0,
                        color: Color32::from_black_alpha(130) })
                    .show(ui, |ui| {
                        egui::ScrollArea::vertical().max_height(max_height).auto_shrink([true, true])
                            .show(ui, |ui| self.app_menu_content(ui, compact, updates)).inner
                    }).inner
            });

        if let Some(view) = popup.inner {
            self.navigate(view);
            ui.memory_mut(|m| m.close_popup());
        } else if ui.input(|i| i.key_pressed(egui::Key::Escape))
            || (trigger.clicked_elsewhere() && popup.response.clicked_elsewhere())
        {
            ui.memory_mut(|m| m.close_popup());
        }
    }
}

impl AdQuranApp {
    pub(in crate::app) fn top_window_controls(&self, ui: &egui::Ui, left: Pos2, maximized: bool) {
        let p = ui.painter();
        let close_label = if cfg!(windows) && self.settings.close_to_tray {
            "إخفاء البرنامج بجوار ساعة ويندوز"
        } else {
            "إغلاق النافذة"
        };
        let maximize_label = if maximized { "استعادة حجم النافذة" } else { "تكبير النافذة" };
        for (index, (label, command)) in [
            (close_label, egui::ViewportCommand::Close),
            (maximize_label, egui::ViewportCommand::Maximized(!maximized)),
            ("تصغير النافذة", egui::ViewportCommand::Minimized(true)),
        ].into_iter().enumerate() {
            let c = left + vec2(19.0 + index as f32 * 34.0, 0.0);
            let rect = Rect::from_center_size(c, vec2(32.0, 28.0));
            let resp = click(ui, rect, ("wb", index)).on_hover_text(a(label));
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
            let hover = hov(ui, &resp).max(if resp.has_focus() { 1.0 } else { 0.0 });
            let highlight = if index == 0 { Color32::from_rgb(103, 28, 37) } else { CARD_HI };
            p.rect_filled(rect, 8.0, highlight.gamma_multiply(hover));
            let stroke = Stroke::new(1.4_f32, mix(MUTED, TEXT, hover));
            match index {
                0 => {
                    p.line_segment([c - vec2(4.0, 4.0), c + vec2(4.0, 4.0)], stroke);
                    p.line_segment([c + vec2(-4.0, 4.0), c + vec2(4.0, -4.0)], stroke);
                }
                1 if maximized => {
                    p.add(Shape::line(vec![c + vec2(-2.0, -4.5), c + vec2(4.5, -4.5), c + vec2(4.5, 2.0)], stroke));
                    p.rect_stroke(Rect::from_center_size(c + vec2(-1.5, 1.5), Vec2::splat(7.0)), 1.0, stroke);
                }
                1 => { p.rect_stroke(Rect::from_center_size(c, Vec2::splat(9.0)), 1.5, stroke); }
                _ => { p.line_segment([c - vec2(5.0, 0.0), c + vec2(5.0, 0.0)], stroke); }
            }
            if resp.clicked() {
                ui.ctx().send_viewport_cmd(command);
            }
        }
    }

    pub(in crate::app) fn top_search(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let focus_id = ui.id().with("search_box");
        let focused = ui.memory(|m| m.has_focus(focus_id));
        let focus = ui.ctx().animate_bool_with_time(focus_id.with("focus"), focused, 0.14);
        let hover = ui.ctx().animate_bool_with_time(
            focus_id.with("hover"), ui.rect_contains_pointer(rect), 0.14,
        );
        let surface = mix(Color32::from_rgb(25, 24, 28), CARD_HI, hover);
        let surface = mix(surface, Color32::from_rgb(38, 28, 33), focus);
        ui.painter().rect_filled(rect, 15.0, surface);
        let icon = pos2(rect.right() - 22.0, rect.center().y);
        ic_search(ui.painter(), icon, 18.0, mix(MUTED, GOLD_HI, focus));

        let icon_rect = Rect::from_center_size(icon, vec2(34.0, rect.height()));
        if click(ui, icon_rect, "focus_top_search").clicked() {
            ui.memory_mut(|m| m.request_focus(focus_id));
        }
        let inner = Rect::from_min_max(rect.min + vec2(15.0, 4.0), rect.max - vec2(42.0, 4.0));
        let resp = ui.put(inner, egui::TextEdit::singleline(&mut self.search)
            .id(focus_id)
            .frame(false)
            .font(FontId::proportional(15.0))
            .text_color(Color32::TRANSPARENT)
            .horizontal_align(Align::Max)
            .vertical_align(Align::Center)
            .hint_text(egui::RichText::new(a("ابحث عن قارئ أو سورة...")).color(MUTED))
            .desired_width(inner.width()));
        if !self.search.is_empty() {
            txt(ui.painter(), inner.right_center(), Align2::RIGHT_CENTER, &self.search, 15.0, TEXT, inner.width());
        }
        if resp.changed() {
            self.view = if self.search.trim().is_empty() { View::Home } else { View::Search };
        }
    }

    pub(in crate::app) fn header_sections(&self) -> [(&'static str, View, bool); 7] {
        [
            ("الرئيسية", View::Home, matches!(self.view, View::Home)),
            ("القراء", View::Reciters, matches!(self.view, View::Reciters | View::Reciter(_))),
            ("المصحف", View::Reading, self.view == View::Reading),
            ("ختمتي", View::Khatma, self.view == View::Khatma),
            ("مواقيت الصلاة", View::Prayer, matches!(self.view, View::Prayer)),
            ("بودكاست وقصص", View::Podcasts, matches!(self.view, View::Podcasts | View::Podcast(_))),
            ("أذكار", View::Azkar, matches!(self.view, View::Azkar)),
        ]
    }

    pub(in crate::app) fn rail(&mut self, ctx: &egui::Context) {
        egui::SidePanel::right("rail")
            .exact_width(86.0)
            .show_separator_line(false)
            .frame(egui::Frame::none().fill(BG).inner_margin(Margin::symmetric(15.0, 8.0)))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).auto_shrink([false, false]).show(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        // Home + Favorites tiles
                        for (label, view, active) in [
                            ("الرئيسية", View::Home, matches!(self.view, View::Home)),
                            ("المفضلة", View::Liked, matches!(self.view, View::Liked)),
                        ] {
                            let (rect, resp) = ui.allocate_exact_size(Vec2::splat(52.0), Sense::click());
                            let resp = resp.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(a(label));
                            resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, active, label));
                            let t = hov(ui, &resp);
                            let p = ui.painter();
                            let bg = if active { GOLD.gamma_multiply(0.18) } else { mix(CARD, CARD_HI, t) };
                            p.rect_filled(rect, 17.0, bg);
                            if active || resp.has_focus() {
                                p.rect_stroke(rect.shrink(0.5), 17.0, Stroke::new(1.0_f32, GOLD.gamma_multiply(0.45)));
                            }
                            let col = if active { GOLD_HI } else { mix(MUTED, TEXT, t) };
                            if matches!(view, View::Home) {
                                ic_home(p, rect.center(), 24.0, col);
                            } else {
                                ic_heart(p, rect.center(), 24.0, col, active);
                            }
                            if resp.clicked() {
                                self.search.clear();
                                self.view = view;
                            }
                            ui.add_space(6.0);
                        }
                        ui.add_space(6.0);
                        let (line, _) = ui.allocate_exact_size(vec2(30.0, 1.0), Sense::hover());
                        ui.painter().rect_filled(line, 0.0, Color32::from_white_alpha(20));
                        ui.add_space(12.0);

                        for idx in 0..RECITERS.len() {
                            let (name, img) = (RECITERS[idx].name, RECITERS[idx].image);
                            if img.is_empty() {
                                continue;
                            }
                            let (slot, resp) = ui.allocate_exact_size(Vec2::splat(54.0), Sense::click());
                            let resp = resp.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(a(name));
                            let t = hov(ui, &resp);
                            let active = self.view == View::Reciter(idx);
                            let rect = Rect::from_center_size(slot.center(), Vec2::splat(46.0 * (1.0 + 0.09 * t)));
                            self.image_box(ui, rect, img, rect.width() / 2.0, name);
                            if active {
                                ui.painter().circle_stroke(rect.center(), rect.width() / 2.0 + 3.0, Stroke::new(2.0_f32, GOLD));
                            }
                            if resp.clicked() {
                                self.open_reciter(idx, None);
                            }
                            ui.add_space(6.0);
                        }
                    });
                });
            });
    }
}
