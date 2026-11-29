use super::*;

const PRAYER_EDGE_SPACE: f32 = 14.0;
const PRAYER_VERSE: &str = "إِنَّ الصَّلَاةَ كَانَتْ عَلَى الْمُؤْمِنِينَ كِتَابًا مَّوْقُوتًا";

fn center_prayer_content(
    ui: &mut egui::Ui,
    viewport_height: f32,
    min_top_space: f32,
    contents: impl FnOnce(&mut egui::Ui),
) -> Rect {
    let height_id = ui.id().with("prayer_content_height");
    let measured = ui.data(|data| data.get_temp::<f32>(height_id));
    let top_space = |height: f32| ((viewport_height - height) * 0.5).max(min_top_space);
    let top = measured.map_or(min_top_space, top_space);

    ui.add_space(top);
    let bounds = ui.scope(contents).response.rect;
    ui.add_space(PRAYER_EDGE_SPACE);

    let height = bounds.height();
    if measured.is_none_or(|previous| (previous - height).abs() > 0.5) {
        ui.data_mut(|data| data.insert_temp(height_id, height));
        if (top_space(height) - top).abs() > 0.5 {
            ui.ctx()
                .request_discard("Center prayer times after measuring the content");
        }
    }
    bounds
}

fn paint_prayer_verse(ui: &egui::Ui, band: Rect, texture: egui::TextureId, size: Vec2, uv: Rect) {
    let center = pos2(
        band.center().x,
        band.bottom() - band.height().min(size.y.max(220.0)) * 0.5,
    );
    let image = Rect::from_center_size(center, size * (band.width() / size.x).min(1.0));
    ui.painter()
        .with_clip_rect(band)
        .image(texture, image, uv, Color32::from_rgb(101, 89, 93));
}

pub(super) fn rtl_row<R>(
    ui: &mut egui::Ui,
    contents: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::InnerResponse<R> {
    // Give each horizontal row its own height before centering its children.
    let size = vec2(ui.available_width(), ui.spacing().interact_size.y);
    ui.allocate_ui_with_layout(
        size,
        Layout::right_to_left(Align::Center).with_main_wrap(true),
        contents,
    )
}

fn plain_action(title: &str, accent: bool) -> egui::Button<'static> {
    let color = if accent { GOLD_HI } else { MUTED };
    egui::Button::new(egui::RichText::new(a(title)).size(13.0).color(color))
        .frame(false)
        .min_size(vec2(0.0, 30.0))
}

fn location_header(
    ui: &mut egui::Ui,
    place: &str,
    method: &str,
    locating: bool,
    expanded: bool,
) -> egui::InnerResponse<(bool, bool)> {
    rtl_row(ui, |ui| {
        ui.label(egui::RichText::new(a(place)).size(18.0).color(TEXT));
        ui.label(egui::RichText::new(a(method)).size(12.0).color(MUTED));
        let location_button = if locating {
            "جارٍ تحديد موقعك…"
        } else if place == "موقعي الحالي" {
            "تحديث الموقع"
        } else {
            "استخدم موقعي الحالي"
        };
        let locate = ui
            .add_enabled(!locating, plain_action(location_button, false))
            .on_hover_text(a(
                "بإذن ويندوز، تُرسل إحداثيات موقعك التقريبي إلى خدمة المواقيت عند التحديث.",
            ))
            .clicked();
        let action = if expanded {
            "إخفاء الضبط"
        } else {
            "تغيير الموقع والحساب"
        };
        let toggle = ui.add(plain_action(action, true)).clicked();
        (locate, toggle)
    })
}

fn prayer_switch(ui: &mut egui::Ui, title: &str, value: &mut bool) -> bool {
    let text = ui
        .painter()
        .layout_no_wrap(a(title), FontId::proportional(14.0), TEXT);
    let (rect, response) = ui.allocate_exact_size(vec2(text.size().x + 46.0, 32.0), Sense::click());
    let response = response.on_hover_cursor(CursorIcon::PointingHand);
    if response.clicked() {
        *value = !*value;
    }
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::WidgetType::Checkbox, ui.is_enabled(), *value, title)
    });
    let t = ui.ctx().animate_bool(response.id, *value);
    let track = Rect::from_center_size(pos2(rect.left() + 18.0, rect.center().y), vec2(36.0, 20.0));
    let painter = ui.painter();
    painter.rect_filled(track, 10.0, mix(Color32::from_rgb(67, 67, 75), GOLD, t));
    painter.circle_filled(
        pos2(track.left() + 10.0 + t * 16.0, track.center().y),
        7.0,
        TEXT,
    );
    painter.galley(
        pos2(track.right() + 10.0, rect.center().y - text.size().y / 2.0),
        text,
        TEXT,
    );
    response.clicked()
}

fn next_prayer(ui: &mut egui::Ui, status: &prayer::PrayerStatus) -> Rect {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(width, 91.0), Sense::hover());
    let painter = ui.painter();
    let label = if status.is_tomorrow {
        "الصلاة القادمة غدًا"
    } else {
        "الصلاة القادمة"
    };
    let column_width = (width * 0.46).min(180.0);
    let offset = (width * 0.24).min(96.0);
    let right = rect.center().x + offset;
    let left = rect.center().x - offset;
    txt(
        painter,
        pos2(right, rect.top() + 11.0),
        Align2::CENTER_CENTER,
        label,
        13.0,
        MUTED,
        column_width,
    );
    txt(
        painter,
        pos2(right, rect.top() + 40.0),
        Align2::CENTER_CENTER,
        &status.next_name_ar,
        29.0,
        TEXT,
        column_width,
    );
    txt(
        painter,
        pos2(right, rect.top() + 66.0),
        Align2::CENTER_CENTER,
        &status.next_time_ar,
        15.0,
        MUTED,
        column_width,
    );

    txt(
        painter,
        pos2(left, rect.top() + 11.0),
        Align2::CENTER_CENTER,
        "الوقت المتبقي",
        13.0,
        MUTED,
        column_width,
    );
    let countdown_size = (column_width / 5.1).clamp(17.0, 36.0);
    painter.text(
        pos2(left, rect.top() + 45.0),
        Align2::CENTER_CENTER,
        status.countdown_hms(),
        FontId::monospace(countdown_size),
        GOLD_HI,
    );
    let track = Rect::from_min_max(
        pos2(rect.left(), rect.bottom() - 4.0),
        pos2(rect.right(), rect.bottom() - 1.0),
    );
    painter.rect_filled(track, 2.0, Color32::from_white_alpha(28));
    if status.progress > 0.0 {
        let progress = track.right() - track.width() * status.progress;
        let elapsed = Rect::from_min_max(pos2(progress, track.top()), track.right_bottom());
        painter.rect_filled(elapsed, 2.0, GOLD);
    }
    rect
}

fn prayer_timetable(ui: &mut egui::Ui, snapshot: &prayer::PrayerSnapshot) {
    rtl_row(ui, |ui| {
        ui.label(
            egui::RichText::new(a("مواقيت اليوم"))
                .size(15.0)
                .color(TEXT),
        );
        if !snapshot.day.hijri_ar.is_empty() {
            ui.label(
                egui::RichText::new(a(&snapshot.day.hijri_ar))
                    .size(12.0)
                    .color(MUTED),
            );
        }
    });

    let width = ui.available_width();
    let columns = if width >= 570.0 {
        6
    } else if width >= 288.0 {
        3
    } else {
        2
    };
    let column_width = width / columns as f32;
    let line = Stroke::new(1.0_f32, Color32::from_white_alpha(24));
    for (row_index, entries) in snapshot.day.entries.chunks(columns).enumerate() {
        let (row, _) = ui.allocate_exact_size(vec2(width, 58.0), Sense::hover());
        let painter = ui.painter();
        painter.hline(row.x_range(), row.bottom(), line);
        for (column, entry) in entries.iter().enumerate() {
            let x = row.right() - column as f32 * column_width;
            let center = x - column_width / 2.0;
            if column > 0 {
                painter.vline(x, (row.top() + 8.0)..=(row.bottom() - 11.0), line);
            }
            let next = snapshot.status.as_ref().is_some_and(|status| {
                !status.is_tomorrow && status.next_idx == row_index * columns + column
            });
            let passed = entry.timestamp <= snapshot.timestamp;
            let name_color = if next { GOLD_HI } else { MUTED };
            txt(
                painter,
                pos2(center, row.top() + 14.0),
                Align2::CENTER_CENTER,
                &entry.name_ar,
                13.0,
                name_color,
                column_width - 10.0,
            );
            txt(
                painter,
                pos2(center, row.top() + 38.0),
                Align2::CENTER_CENTER,
                &entry.time_12h_ar(),
                19.0,
                if passed { MUTED } else { TEXT },
                column_width - 10.0,
            );
            if next {
                painter.hline(
                    (center - 20.0)..=(center + 20.0),
                    row.bottom(),
                    Stroke::new(2.0_f32, GOLD),
                );
            }
        }
    }
}

const HOME_PRAYER_INSET: f32 = 12.0;
const HOME_PRAYER_GAP: f32 = 14.0;
const HOME_PRAYER_MAX_WIDTH: f32 = 455.0;

fn home_prayer_size(
    available: f32,
    title_width: f32,
    location_width: f32,
    countdown_width: f32,
) -> (Vec2, bool) {
    let reserved = 2.0 * HOME_PRAYER_INSET + countdown_width + HOME_PRAYER_GAP;
    let width = (reserved + title_width.max(location_width))
        .min(HOME_PRAYER_MAX_WIDTH)
        .min(available);
    let stacked = width < reserved + title_width.min(190.0);
    (vec2(width, if stacked { 104.0 } else { 60.0 }), stacked)
}

fn home_prayer_layout(strip: Rect, countdown_width: f32, stacked: bool) -> (Rect, Rect) {
    let area = strip.shrink2(vec2(HOME_PRAYER_INSET, 0.0));
    let (countdown_x, countdown_y) = if stacked {
        (area.right() - countdown_width, strip.bottom() - 24.0)
    } else {
        (area.left(), strip.center().y)
    };
    let countdown = Rect::from_min_size(
        pos2(countdown_x, countdown_y - 22.0),
        vec2(countdown_width, 44.0),
    );
    let summary_left = if stacked {
        area.left()
    } else {
        countdown.right() + HOME_PRAYER_GAP
    };
    let summary = Rect::from_min_max(
        pos2(summary_left, strip.top()),
        pos2(area.right(), strip.top() + 56.0),
    );
    (summary, countdown)
}

impl AdQuranApp {
    pub(super) fn home_prayer_summary(&mut self, ui: &mut egui::Ui) {
        let Some(snapshot) = self.prayer.snapshot() else {
            return;
        };
        let Some(status) = &snapshot.status else {
            return;
        };

        let painter = ui.painter().clone();
        let countdown =
            painter.layout_no_wrap(status.countdown_hms(), FontId::monospace(23.0), GOLD_HI);
        let countdown_width = countdown.size().x;
        let prefix = if status.is_tomorrow {
            "الصلاة القادمة غدًا"
        } else {
            "الصلاة القادمة"
        };
        let title = format!("{prefix} · {}", status.next_name_ar);
        let time =
            painter.layout_no_wrap(a(&status.next_time_ar), FontId::proportional(16.0), TEXT);
        let city_label = self.prayer_location_label();
        let date = &snapshot.day.hijri_ar;
        let measure = |text: &str, size| {
            painter
                .layout_no_wrap(a(text), FontId::proportional(size), TEXT)
                .size()
                .x
        };
        let title_width = measure(&title, 17.0) + time.size().x + 12.0;
        let city_width = measure(city_label, 13.0);
        let location_width = if date.is_empty() {
            city_width
        } else {
            city_width + 16.0 + measure(date, 13.0)
        };
        let available = ui.available_width();
        let (size, stacked) =
            home_prayer_size(available, title_width, location_width, countdown_width);
        let (strip, open) = ui.allocate_exact_size(size, Sense::click());
        let (area, timer) = home_prayer_layout(strip, countdown_width, stacked);

        let open = open
            .on_hover_cursor(CursorIcon::PointingHand)
            .on_hover_text(a("فتح مواقيت الصلاة"));
        open.widget_info(|| {
            egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), "مواقيت الصلاة")
        });
        let hover = hov(ui, &open);
        painter.rect_filled(strip, 10.0, mix(CARD, CARD_HI, hover * 0.55));
        txt(
            &painter,
            pos2(timer.center().x, timer.top() + 9.0),
            Align2::CENTER_CENTER,
            "المتبقي",
            12.0,
            MUTED,
            timer.width(),
        );
        painter.galley(pos2(timer.left(), timer.top() + 17.0), countdown, GOLD_HI);

        let title_bounds = txt(
            &painter,
            pos2(area.right(), area.top() + 18.0),
            Align2::RIGHT_CENTER,
            &title,
            17.0,
            TEXT,
            area.width() - time.size().x - 12.0,
        );
        painter.galley(
            pos2(
                title_bounds.left() - time.size().x - 12.0,
                title_bounds.center().y - time.size().y / 2.0,
            ),
            time,
            TEXT,
        );

        let y = area.top() + 42.0;
        let city_width = if date.is_empty() {
            area.width()
        } else {
            area.width() * 0.44
        };
        // Shape the city and date separately so the English name cannot reorder the Hijri digits.
        let city = txt(
            &painter,
            pos2(area.right(), y),
            Align2::RIGHT_CENTER,
            city_label,
            13.0,
            MUTED,
            city_width,
        );
        if !date.is_empty() {
            painter.circle_filled(pos2(city.left() - 8.0, y), 1.5, MUTED);
            let date_right = city.left() - 16.0;
            txt(
                &painter,
                pos2(date_right, y),
                Align2::RIGHT_CENTER,
                date,
                13.0,
                MUTED,
                date_right - area.left(),
            );
        }

        if open.clicked() {
            self.view = View::Prayer;
        }
    }

    pub(super) fn ui_prayer(&mut self, ui: &mut egui::Ui, viewport_height: f32) {
        let available = ui.available_width();
        let width = (available - 40.0).clamp(1.0, 800.0);
        let snapshot = self.prayer.snapshot();
        let verse_width = (available - 40.0).clamp(1.0, 1480.0);
        let max_verse_size = (viewport_height * 0.115).clamp(42.0, 72.0);
        let verse_size = (verse_width / 14.0).clamp(12.0, max_verse_size).floor();
        let verse = self
            .mushaf
            .render_block(
                ui.ctx(),
                "prayer_verse",
                PRAYER_VERSE,
                verse_size,
                verse_width,
                true,
            )
            .map(|(texture, size)| {
                // Trim the renderer's blank margins so the large verse leaves room for the timetable.
                let uv = Rect::from_min_max(
                    pos2(0.0, verse_size * 0.35 / size.y),
                    pos2(1.0, 1.0 - verse_size * 0.8 / size.y),
                );
                (texture, vec2(size.x, size.y * uv.height()), uv)
            });
        let top = ui.next_widget_position().y;
        let center_x = ui.max_rect().left() + available * 0.5;
        let verse_space = verse.map_or(PRAYER_EDGE_SPACE, |(_, size, _)| size.y + 16.0);
        let bounds = center_prayer_content(ui, viewport_height, verse_space, |ui| {
            ui.horizontal_top(|ui| {
                ui.add_space((available - width) / 2.0);
                ui.vertical(|ui| {
                    ui.set_width(width);
                    ui.spacing_mut().item_spacing.y = 8.0;
                    self.prayer_location(ui);
                    ui.add_space(10.0);
                    self.prayer_countdown(ui, snapshot.as_ref());
                    if let Some(snapshot) = &snapshot {
                        ui.add_space(12.0);
                        prayer_timetable(ui, snapshot);
                    }
                    ui.add_space(12.0);
                    #[cfg(windows)]
                    self.prayer_taskbar_controls(ui);
                    self.prayer_adhan_controls(ui);
                });
            });
        });
        if let Some((texture, size, uv)) = verse {
            let band = Rect::from_min_max(
                pos2(center_x - verse_width * 0.5, top),
                pos2(center_x + verse_width * 0.5, bounds.top() - 8.0),
            );
            paint_prayer_verse(ui, band, texture, size, uv);
        }
    }

    pub(super) fn poll_prayer_location(&mut self) {
        let result = self
            .prayer_location_request
            .as_mut()
            .and_then(location::LocationRequest::poll);
        if let Some(result) = result {
            self.prayer_location_request = None;
            match result {
                Ok(coordinates) => {
                    self.settings.prayer_coordinates = Some(coordinates);
                    self.commit_prayer_location();
                }
                Err(message) => self.prayer_location_error = Some(message),
            }
        }
    }

    fn commit_prayer_location(&mut self) {
        self.prayer_location_request = None;
        self.prayer_location_error = None;
        self.adhan_banner = None;
        save_settings(&self.settings);
        self.prayer.sync(&self.settings, false);
    }

    pub(super) fn prayer_location_label(&self) -> &str {
        if self.settings.prayer_coordinates.is_some() {
            "موقعي الحالي"
        } else {
            &self.settings.prayer_city_ar
        }
    }

    fn prayer_location(&mut self, ui: &mut egui::Ui) {
        let method = prayer::METHOD_PRESETS
            .iter()
            .find(|method| method.id == self.settings.prayer_method)
            .map_or("طريقة مخصصة", |method| method.name_ar);
        let (locate, toggle) = location_header(
            ui,
            self.prayer_location_label(),
            method,
            self.prayer_location_request.is_some(),
            self.prayer_location_expanded,
        )
        .inner;
        if locate {
            self.prayer_location_error = None;
            match location::LocationRequest::begin() {
                Ok(request) => self.prayer_location_request = Some(request),
                Err(error) => self.prayer_location_error = Some(error),
            }
        }
        if toggle {
            self.prayer_location_expanded = !self.prayer_location_expanded;
        }
        if let Some(error) = self.prayer_location_error {
            ui.with_layout(Layout::top_down(Align::RIGHT), |ui| {
                ui.label(egui::RichText::new(a(error)).size(13.0).color(GOLD_HI));
                #[cfg(windows)]
                if ui
                    .add(plain_action("إعدادات الموقع في ويندوز", false))
                    .clicked()
                {
                    ui.ctx()
                        .open_url(egui::OpenUrl::same_tab("ms-settings:privacy-location"));
                }
            });
        }
        if !self.prayer_location_expanded {
            return;
        }
        ui.separator();
        rtl_row(ui, |ui| {
            ui.label(a("المدينة"));
            let selected = egui::ComboBox::from_id_salt("prayer_city")
                .selected_text(a(self.prayer_location_label()))
                .width(150.0)
                .height(255.0)
                .show_ui(ui, |ui| {
                    for preset in prayer::CITY_PRESETS {
                        let current = self.settings.prayer_coordinates.is_none()
                            && self.settings.prayer_city.eq_ignore_ascii_case(preset.city)
                            && self
                                .settings
                                .prayer_country
                                .eq_ignore_ascii_case(preset.country);
                        if ui.selectable_label(current, a(preset.ar)).clicked() {
                            ui.close_menu();
                            return Some(preset);
                        }
                    }
                    None
                })
                .inner
                .flatten();
            if let Some(preset) = selected {
                self.settings.prayer_city = preset.city.into();
                self.settings.prayer_country = preset.country.into();
                self.settings.prayer_city_ar = preset.ar.into();
                self.settings.prayer_method = preset.method;
                self.settings.prayer_coordinates = None;
                self.prayer_city_buf = preset.city.into();
                self.prayer_country_buf = preset.country.into();
                self.commit_prayer_location();
            }

            ui.label(a("طريقة الحساب"));
            let previous = self.settings.prayer_method;
            let method = prayer::METHOD_PRESETS
                .iter()
                .find(|method| method.id == previous)
                .map_or("طريقة مخصصة", |method| method.name_ar);
            egui::ComboBox::from_id_salt("prayer_calculation")
                .selected_text(a(method))
                .width(190.0)
                .show_ui(ui, |ui| {
                    for method in prayer::METHOD_PRESETS {
                        if ui
                            .selectable_value(
                                &mut self.settings.prayer_method,
                                method.id,
                                a(method.name_ar),
                            )
                            .clicked()
                        {
                            ui.close_menu();
                        }
                    }
                });
            if previous != self.settings.prayer_method {
                save_settings(&self.settings);
                self.adhan_banner = None;
                self.prayer.sync(&self.settings, false);
            }
        });
        rtl_row(ui, |ui| {
            ui.label(
                egui::RichText::new(a("مدينة مخصصة بالإنجليزية"))
                    .size(12.0)
                    .color(MUTED),
            );
            let city = ui.add(
                egui::TextEdit::singleline(&mut self.prayer_city_buf)
                    .desired_width(102.0)
                    .hint_text("City"),
            );
            let country = ui.add(
                egui::TextEdit::singleline(&mut self.prayer_country_buf)
                    .desired_width(102.0)
                    .hint_text("Country"),
            );
            let enter = (city.lost_focus() || country.lost_focus())
                && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let city = self.prayer_city_buf.trim();
            let country = self.prayer_country_buf.trim();
            let valid = !city.is_empty() && !country.is_empty();
            let apply = ui.add_enabled(valid, plain_action("تطبيق", true)).clicked();
            if valid && (apply || enter) {
                self.settings.prayer_city = city.into();
                self.settings.prayer_country = country.into();
                self.settings.prayer_city_ar = format!("{city}، {country}");
                self.settings.prayer_coordinates = None;
                self.commit_prayer_location();
            }
        });
        ui.with_layout(Layout::top_down(Align::RIGHT), |ui| {
            ui.label(
                egui::RichText::new(a(
                    "بعد إذن ويندوز، يُحفظ الموقع التقريبي ويُرسل إلى خدمة المواقيت عند التحديث.",
                ))
                .size(12.0)
                .color(MUTED),
            );
        });
        ui.separator();
    }

    fn prayer_countdown(&mut self, ui: &mut egui::Ui, snapshot: Option<&prayer::PrayerSnapshot>) {
        if let Some(status) = snapshot.and_then(|snapshot| snapshot.status.as_ref()) {
            next_prayer(ui, status);
            return;
        }
        let loading = self.prayer.loading();
        let error = self.prayer.error_text();
        let message = if loading {
            "جارٍ تحديث مواقيت الصلاة…"
        } else if snapshot.is_some() {
            "جدول اليوم متاح. حدّث المواقيت لجلب فجر الغد."
        } else {
            error.as_deref().unwrap_or("اضغط تحديث لجلب مواقيت الصلاة.")
        };
        rtl_row(ui, |ui| {
            ui.label(egui::RichText::new(a(message)).size(14.0).color(TEXT));
            if !loading && ui.add(plain_action("تحديث", true)).clicked() {
                self.prayer.sync(&self.settings, true);
            }
        });
    }

    #[cfg(windows)]
    fn prayer_taskbar_controls(&mut self, ui: &mut egui::Ui) {
        rtl_row(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 16.0;
            let enabled_changed = prayer_switch(
                ui,
                "عرض المواقيت بجوار الساعة",
                &mut self.settings.prayer_taskbar,
            );
            let mut offset_changed = false;
            if self.settings.prayer_taskbar {
                ui.label(
                    egui::RichText::new(a("المسافة من الساعة"))
                        .size(12.0)
                        .color(MUTED),
                );
                offset_changed = ui
                    .add(egui::Slider::new(
                        &mut self.settings.prayer_taskbar_offset,
                        0..=260,
                    ))
                    .changed();
            }
            if enabled_changed || offset_changed {
                save_settings(&self.settings);
            }
        });
    }

    fn prayer_adhan_controls(&mut self, ui: &mut egui::Ui) {
        rtl_row(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 20.0;
            let alert_changed =
                prayer_switch(ui, "إشعار الأذان", &mut self.settings.prayer_adhan_alert);
            let audio_changed = prayer_switch(
                ui,
                "تشغيل الأذان تلقائيًا",
                &mut self.settings.prayer_adhan_audio,
            );
            if alert_changed || audio_changed {
                save_settings(&self.settings);
            }
            let playing = self.prayer.is_adhan_playing();
            let title = if playing {
                "إيقاف الأذان"
            } else {
                "تجربة الأذان"
            };
            if ui.add(plain_action(title, true)).clicked() {
                if playing {
                    self.prayer.stop_adhan();
                } else {
                    self.prayer.play_adhan();
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn home_prayer_summary_fits_with_the_shortcuts() {
        for (available, expected_stacked) in [(1780.0, false), (760.0, false), (300.0, true)] {
            let (size, stacked) = home_prayer_size(available, 225.0, 205.0, 96.0);
            assert_eq!(stacked, expected_stacked);
            assert!(size.x <= available);
            assert!(size.x <= HOME_PRAYER_MAX_WIDTH);
            let strip = Rect::from_min_size(Pos2::ZERO, size);
            let (summary, countdown) = home_prayer_layout(strip, 96.0, stacked);
            assert!(strip.contains_rect(summary));
            assert!(strip.contains_rect(countdown));
            assert!(!summary.intersects(countdown));
            if !stacked {
                assert_eq!(summary.left() - countdown.right(), HOME_PRAYER_GAP);
                assert_eq!(summary.width(), 225.0);
            }

            let ctx = egui::Context::default();
            let mut fonts = FontDefinitions::default();
            fonts
                .font_data
                .insert("arabic".into(), FontData::from_static(FONT_BYTES));
            fonts
                .families
                .entry(FontFamily::Proportional)
                .or_default()
                .insert(0, "arabic".into());
            ctx.set_fonts(fonts);
            let screen = Rect::from_min_size(Pos2::ZERO, vec2(available, 300.0));
            let input = egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default()
                    .frame(egui::Frame::none())
                    .show(ctx, |ui| {
                        rtl_row(ui, |ui| {
                            ui.spacing_mut().item_spacing.x = 16.0;
                            let (preview, _) = ui.allocate_exact_size(size, Sense::click());
                            let podcasts = chip(ui, "بودكاست وقصص", false).rect;
                            let azkar = chip(ui, "أذكار", false).rect;
                            assert_eq!(preview.right(), screen.right());
                            assert!(!preview.intersects(podcasts));
                            assert!(!preview.intersects(azkar));
                            if !stacked {
                                assert!(
                                    (preview.center().y - podcasts.center().y).abs() <= 1.0,
                                    "{available}: {preview:?}, {podcasts:?}"
                                );
                                assert!(
                                    (preview.center().y - azkar.center().y).abs() <= 1.0,
                                    "{available}: {preview:?}, {azkar:?}"
                                );
                            }
                        });
                    });
            });
        }
    }

    #[test]
    fn prayer_content_recenters_on_resize_and_scrolls_when_taller_than_the_viewport() {
        let ctx = egui::Context::default();
        for (viewport_height, content_height) in [(800.0, 340.0), (650.0, 440.0), (350.0, 440.0)] {
            let screen = Rect::from_min_size(Pos2::ZERO, vec2(820.0, viewport_height));
            let input = egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            };
            let mut bounds = Rect::NOTHING;
            let mut scroll_content_height = 0.0;
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default()
                    .frame(egui::Frame::none())
                    .show(ctx, |ui| {
                        let scroll = egui::ScrollArea::vertical()
                            .scroll_bar_visibility(
                                egui::scroll_area::ScrollBarVisibility::AlwaysHidden,
                            )
                            .auto_shrink([false, false])
                            .show_viewport(ui, |ui, viewport| {
                                bounds = center_prayer_content(
                                    ui,
                                    viewport.height(),
                                    PRAYER_EDGE_SPACE,
                                    |ui| {
                                        ui.allocate_exact_size(
                                            vec2(400.0, content_height),
                                            Sense::hover(),
                                        );
                                    },
                                );
                            });
                        scroll_content_height = scroll.content_size.y;
                    });
            });
            if content_height < viewport_height {
                assert!(
                    (bounds.center().y - screen.center().y).abs() <= 1.0,
                    "{bounds:?}"
                );
            } else {
                assert!(
                    (bounds.top() - PRAYER_EDGE_SPACE).abs() <= 1.0,
                    "{bounds:?}"
                );
                assert!(scroll_content_height > viewport_height);
            }
        }
    }

    #[test]
    fn compact_header_and_countdown_fit_without_scrolling() {
        let status = prayer::PrayerStatus {
            next_idx: 0,
            next_name_ar: "الفجر".into(),
            next_time_ar: "05:00 ص".into(),
            next_time_short: "5:00 ص".into(),
            remaining_secs: 3750,
            progress: 0.6,
            is_tomorrow: false,
        };
        for width in [320.0, 580.0, 800.0] {
            for locating in [false, true] {
                let ctx = egui::Context::default();
                let mut fonts = FontDefinitions::default();
                fonts
                    .font_data
                    .insert("arabic".into(), FontData::from_static(FONT_BYTES));
                fonts
                    .families
                    .entry(FontFamily::Proportional)
                    .or_default()
                    .insert(0, "arabic".into());
                ctx.set_fonts(fonts);
                let screen = Rect::from_min_size(Pos2::ZERO, vec2(width, 400.0));
                let input = egui::RawInput {
                    screen_rect: Some(screen),
                    ..Default::default()
                };
                let _ = ctx.run(input, |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        egui::ScrollArea::vertical()
                            .scroll_bar_visibility(
                                egui::scroll_area::ScrollBarVisibility::AlwaysHidden,
                            )
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                let header = location_header(
                                    ui,
                                    "Cairo, Egypt",
                                    "الهيئة المصرية العامة للمساحة",
                                    locating,
                                    false,
                                );
                                let countdown = next_prayer(ui, &status);
                                assert!(header.response.rect.height() <= 80.0);
                                assert!(screen.contains(countdown.right_bottom()));
                                assert!(countdown.bottom() <= 180.0);
                            });
                    });
                });
            }
        }
    }
}
