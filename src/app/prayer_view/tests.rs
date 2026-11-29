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
                        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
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
                        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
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

#[test]
fn prayer_alert_choices_stay_next_to_the_notification_controls() {
    for width in [320.0, 800.0] {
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
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(width, 800.0));
        let input = egui::RawInput {
            screen_rect: Some(screen),
            ..Default::default()
        };
        let mut choice_bounds = Rect::NOTHING;
        let output = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let switches = rtl_row(ui, |ui| {
                            let mut enabled = true;
                            prayer_switch(ui, "إشعار الصلاة", &mut enabled);
                        })
                        .response
                        .rect;
                        let mut mask = prayer::ALL_PRAYER_ALERTS;
                        let row = prayer_alert_row(ui, &mut mask);
                        assert!(!row.inner);
                        assert_eq!(mask, prayer::ALL_PRAYER_ALERTS);
                        let choices = row.response.rect;
                        choice_bounds = choices;
                        assert!(choices.top() - switches.bottom() <= 8.0);
                        assert!(
                            choices.height() <= if width < 400.0 { 72.0 } else { 36.0 },
                            "{choices:?}"
                        );
                        assert!(screen.contains_rect(choices));
                    });
            });
        });
        let pills: Vec<_> = output
            .shapes
            .iter()
            .filter_map(|paint| match &paint.shape {
                Shape::Rect(shape)
                    if choice_bounds.contains_rect(shape.rect)
                        && (shape.rect.height() - 30.0).abs() <= 0.5
                        && shape.rect.width() >= 54.0 =>
                {
                    Some(shape)
                }
                _ => None,
            })
            .collect();
        assert_eq!(pills.len(), prayer::ALERT_PRAYERS.len());
        assert!(pills
            .iter()
            .all(|shape| shape.rounding == Rounding::same(15.0)));
    }
}
