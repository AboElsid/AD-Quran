use super::*;

pub(super) const PRAYER_EDGE_SPACE: f32 = 14.0;
pub(super) const PRAYER_VERSE: &str = "إِنَّ الصَّلَاةَ كَانَتْ عَلَى الْمُؤْمِنِينَ كِتَابًا مَّوْقُوتًا";

pub(super) fn center_prayer_content(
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

pub(super) fn paint_prayer_verse(ui: &egui::Ui, band: Rect, texture: egui::TextureId, size: Vec2, uv: Rect) {
    let center = pos2(
        band.center().x,
        band.bottom() - band.height().min(size.y.max(220.0)) * 0.5,
    );
    let image = Rect::from_center_size(center, size * (band.width() / size.x).min(1.0));
    ui.painter()
        .with_clip_rect(band)
        .image(texture, image, uv, Color32::from_rgb(101, 89, 93));
}

pub(in crate::app) fn rtl_row<R>(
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

pub(super) fn plain_action(title: &str, accent: bool) -> egui::Button<'static> {
    let color = if accent { GOLD_HI } else { MUTED };
    egui::Button::new(egui::RichText::new(a(title)).size(13.0).color(color))
        .frame(false)
        .min_size(vec2(0.0, 30.0))
}

pub(super) fn prayer_alert_row(ui: &mut egui::Ui, mask: &mut u8) -> egui::InnerResponse<bool> {
    rtl_row(ui, |ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.visuals_mut().selection.bg_fill = Color32::from_rgb(81, 31, 40);
        ui.visuals_mut().selection.stroke = Stroke::new(1.0_f32, Color32::from_rgb(128, 58, 70));
        ui.label(
            egui::RichText::new(a("تنبيهات الصلوات"))
                .size(13.0)
                .color(MUTED),
        );
        let before = *mask;
        for (index, (_, name)) in prayer::ALERT_PRAYERS.iter().enumerate() {
            let bit = 1 << index;
            let enabled = *mask & bit != 0;
            let color = if enabled {
                Color32::from_rgb(255, 212, 219)
            } else {
                MUTED
            };
            let button = egui::Button::new(egui::RichText::new(a(name)).size(13.5).color(color))
                .selected(enabled)
                .rounding(15.0)
                .min_size(vec2(54.0, 30.0));
            let response = ui.add(button).on_hover_cursor(CursorIcon::PointingHand);
            if response.clicked() {
                *mask ^= bit;
            }
            response.widget_info(|| {
                egui::WidgetInfo::selected(
                    egui::WidgetType::Checkbox,
                    ui.is_enabled(),
                    *mask & bit != 0,
                    name,
                )
            });
        }
        *mask != before
    })
}

pub(super) fn location_header(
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

pub(super) fn prayer_switch(ui: &mut egui::Ui, title: &str, value: &mut bool) -> bool {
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

pub(super) fn next_prayer(ui: &mut egui::Ui, status: &prayer::PrayerStatus) -> Rect {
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

pub(super) fn prayer_timetable(ui: &mut egui::Ui, snapshot: &prayer::PrayerSnapshot) {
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

pub(super) const HOME_PRAYER_INSET: f32 = 12.0;
pub(super) const HOME_PRAYER_GAP: f32 = 14.0;
pub(super) const HOME_PRAYER_MAX_WIDTH: f32 = 455.0;

pub(super) fn home_prayer_size(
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

pub(super) fn home_prayer_layout(strip: Rect, countdown_width: f32, stacked: bool) -> (Rect, Rect) {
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
