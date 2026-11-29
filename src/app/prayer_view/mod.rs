mod location_panel;
mod widgets;
#[cfg(test)]
mod tests;

use super::*;
pub(super) use widgets::rtl_row;
use widgets::*;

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
                        let days = self.prayer.cached_days();
                        if days > 0 {
                            let message = format!("المواقيت المحفوظة للاستخدام بدون إنترنت · {}",
                                ar_count(days, "يوم واحد", "يومان", "أيام", "يومًا"));
                            rtl_row(ui, |ui| ui.label(egui::RichText::new(a(&message)).size(12.5).color(MUTED)));
                        }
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
                prayer_switch(ui, "إشعار الصلاة", &mut self.settings.prayer_adhan_alert);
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
        if prayer_alert_row(ui, &mut self.settings.prayer_alert_mask).inner {
            save_settings(&self.settings);
        }
    }
}
