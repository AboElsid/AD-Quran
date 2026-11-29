use super::*;

impl AdQuranApp {
    pub(in crate::app) fn poll_prayer_location(&mut self) {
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

    pub(in crate::app) fn prayer_location_label(&self) -> &str {
        if self.settings.prayer_coordinates.is_some() {
            "موقعي الحالي"
        } else {
            &self.settings.prayer_city_ar
        }
    }

    pub(super) fn prayer_location(&mut self, ui: &mut egui::Ui) {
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
}
