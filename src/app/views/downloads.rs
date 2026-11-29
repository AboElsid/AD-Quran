use crate::app::*;
use audio::DownloadStatus;
use std::collections::HashSet;

const DOWNLOADS_MAX_WIDTH: f32 = 880.0;
const DOWNLOAD_BORDER: Color32 = Color32::from_rgb(49, 45, 51);
const DOWNLOAD_ACCENT: Color32 = Color32::from_rgb(255, 167, 178);

impl AdQuranApp {
    pub(in crate::app) fn has_manual_download(&self, url: &str) -> bool {
        self.settings
            .downloads
            .iter()
            .filter_map(Track::from_saved)
            .any(|track| track.url() == url)
    }

    pub(in crate::app) fn download_track(&mut self, track: Track) {
        let url = track.url();
        if !self.has_manual_download(&url) {
            self.settings.downloads.insert(0, track.saved());
            save_settings(&self.settings);
        }
        self.downloads.start(url);
    }

    pub(in crate::app) fn ui_downloads(&mut self, ui: &mut egui::Ui) {
        let manual = self.settings.downloads.iter().filter_map(Track::from_saved);
        let surahs = self.liked.iter().filter_map(|item| {
            Track::from_saved(&SavedTrack::Surah {
                rec_id: item.rec_id,
                num: item.num,
            })
        });
        let episodes = self.liked_eps.iter().filter_map(|item| {
            Track::from_saved(&SavedTrack::Podcast {
                pod_id: item.pod_id.clone(),
                ep_idx: 0,
                title: item.ep_name.clone(),
                url: item.url.clone(),
            })
        });
        let mut seen = HashSet::new();
        let items: Vec<_> = manual
            .chain(surahs)
            .chain(episodes)
            .map(|track| (track.url(), track))
            .filter(|(url, _)| seen.insert(url.clone()))
            .map(|(url, track)| {
                let status = self.downloads.status(&url);
                (url, track, status)
            })
            .collect();

        let ready = items
            .iter()
            .filter(|(_, _, status)| *status == DownloadStatus::Ready)
            .count();
        downloads_column(ui, |ui, width| {
            ui.add_space(24.0);
            downloads_header(ui, width, ready);
            ui.add_space(18.0);
            if items.is_empty() {
                downloads_empty(ui, width);
            }
            for (url, track, status) in items {
                let (title, subtitle) = match &track {
                    Track::Surah { rec_idx, num } => (
                        format!("سورة {}", SURAHS[*num - 1]),
                        RECITERS[*rec_idx].name,
                    ),
                    Track::PodcastEp { pod_idx, title, .. } => {
                        (title.clone(), PODCASTS[*pod_idx].title)
                    }
                };
                let can_remove =
                    status != DownloadStatus::Missing || self.has_manual_download(&url);
                let (activate, remove) = ui
                    .push_id(&url, |ui| {
                        download_row(
                            ui,
                            width,
                            &title,
                            subtitle,
                            status,
                            can_remove,
                            |ui, rect| match &track {
                                Track::Surah { num, .. } => {
                                    self.cover_art(ui, rect, *num, 11.0, None)
                                }
                                Track::PodcastEp { pod_idx, .. } => {
                                    self.image_box(
                                        ui,
                                        rect,
                                        PODCASTS[*pod_idx].cover,
                                        11.0,
                                        subtitle,
                                    );
                                }
                            },
                        )
                    })
                    .inner;
                if activate {
                    if status == DownloadStatus::Ready {
                        self.start_track(track);
                    } else {
                        self.download_track(track);
                    }
                }
                if remove {
                    self.downloads.remove(&url);
                    self.settings.downloads.retain(|saved| {
                        Track::from_saved(saved).is_some_and(|track| track.url() != url)
                    });
                    save_settings(&self.settings);
                }
                ui.add_space(8.0);
            }
        });
    }
}

fn downloads_column(ui: &mut egui::Ui, contents: impl FnOnce(&mut egui::Ui, f32)) {
    let available = ui.available_rect_before_wrap();
    let width = available.width().min(DOWNLOADS_MAX_WIDTH);
    let column = available.shrink2(vec2((available.width() - width) * 0.5, 0.0));
    ui.allocate_new_ui(
        egui::UiBuilder::new()
            .max_rect(column)
            .layout(Layout::top_down(Align::Min)),
        |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            contents(ui, width);
        },
    );
}

fn downloads_header(ui: &mut egui::Ui, width: f32, ready: usize) {
    let (rect, _) = ui.allocate_exact_size(vec2(width, 112.0), Sense::hover());
    let p = ui.painter();
    rounded_grad(p, rect, 20.0, |point| {
        let t = (point.x - rect.left()) / width.max(1.0);
        mix(
            Color32::from_rgb(25, 23, 29),
            Color32::from_rgb(53, 29, 39),
            t,
        )
    });
    p.rect_stroke(
        rect,
        20.0,
        Stroke::new(1.0_f32, Color32::from_rgb(74, 48, 58)),
    );

    let mark = Rect::from_center_size(rect.right_center() - vec2(55.0, 0.0), Vec2::splat(60.0));
    p.rect_filled(mark, 16.0, Color32::from_rgb(88, 38, 51));
    let icon = mark.center();
    let stroke = Stroke::new(2.2_f32, DOWNLOAD_ACCENT);
    p.line_segment([icon - vec2(0.0, 13.0), icon + vec2(0.0, 5.0)], stroke);
    p.add(Shape::line(
        vec![
            icon + vec2(-6.0, -1.0),
            icon + vec2(0.0, 5.0),
            icon + vec2(6.0, -1.0),
        ],
        stroke,
    ));
    p.add(Shape::line(
        vec![
            icon + vec2(-12.0, 5.0),
            icon + vec2(-12.0, 12.0),
            icon + vec2(12.0, 12.0),
            icon + vec2(12.0, 5.0),
        ],
        stroke,
    ));

    let text_x = mark.left() - 17.0;
    let metric_x = rect.left() + 82.0;
    let max_width = (text_x - metric_x - 69.0).max(0.0);
    let y = rect.center().y;
    txt(
        p,
        pos2(text_x, y - 13.0),
        Align2::RIGHT_CENTER,
        "التنزيلات",
        35.0,
        TEXT,
        max_width,
    );
    txt(
        p,
        pos2(text_x, y + 22.0),
        Align2::RIGHT_CENTER,
        "السور والحلقات للاستماع بدون إنترنت",
        14.0,
        MUTED,
        max_width,
    );
    let divider = metric_x + 60.0;
    p.line_segment(
        [pos2(divider, y - 25.0), pos2(divider, y + 25.0)],
        Stroke::new(1.0_f32, DOWNLOAD_BORDER),
    );
    txt(
        p,
        pos2(metric_x, y - 10.0),
        Align2::CENTER_CENTER,
        &mushaf::to_arabic_digits(ready),
        30.0,
        TEXT,
        112.0,
    );
    txt(
        p,
        pos2(metric_x, y + 20.0),
        Align2::CENTER_CENTER,
        "ملفات جاهزة بدون إنترنت",
        12.5,
        MUTED,
        126.0,
    );
}

fn downloads_empty(ui: &mut egui::Ui, width: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(width, 130.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, 16.0, CARD);
    p.rect_stroke(rect, 16.0, Stroke::new(1.0_f32, DOWNLOAD_BORDER));
    txt(
        p,
        rect.center() - vec2(0.0, 13.0),
        Align2::CENTER_CENTER,
        "لا توجد تنزيلات",
        19.0,
        TEXT,
        width - 40.0,
    );
    txt(
        p,
        rect.center() + vec2(0.0, 16.0),
        Align2::CENTER_CENTER,
        "استخدم زر التنزيل بجوار أي سورة أو حلقة لإضافتها هنا.",
        14.0,
        MUTED,
        width - 40.0,
    );
}

fn download_row(
    ui: &mut egui::Ui,
    width: f32,
    title: &str,
    subtitle: &str,
    status: DownloadStatus,
    can_remove: bool,
    paint_cover: impl FnOnce(&egui::Ui, Rect),
) -> (bool, bool) {
    let (label, color, primary) = match status {
        DownloadStatus::Missing => ("غير منزّل", MUTED, Some(DownloadButton::Download)),
        DownloadStatus::Downloading => ("جارٍ التنزيل", Color32::from_rgb(159, 192, 255), None),
        DownloadStatus::Ready => (
            "جاهز بدون إنترنت",
            Color32::from_rgb(144, 220, 181),
            Some(DownloadButton::Play),
        ),
        DownloadStatus::Failed => (
            "تعذّر التنزيل",
            Color32::from_rgb(252, 187, 139),
            Some(DownloadButton::Retry),
        ),
    };
    let compact = width < 580.0;
    let (rect, _) = ui.allocate_exact_size(
        vec2(width, if compact { 94.0 } else { 82.0 }),
        Sense::hover(),
    );
    if !ui.is_rect_visible(rect) {
        return (false, false);
    }
    let p = ui.painter();
    p.rect_filled(rect, 16.0, CARD);
    p.rect_stroke(rect, 16.0, Stroke::new(1.0_f32, DOWNLOAD_BORDER));

    let y = rect.center().y;
    let artwork = Rect::from_center_size(rect.right_center() - vec2(46.0, 0.0), Vec2::splat(54.0));
    paint_cover(ui, artwork);

    let remove_rect =
        Rect::from_center_size(rect.left_center() + vec2(38.0, 0.0), Vec2::splat(39.0));
    let primary_rect =
        Rect::from_min_size(pos2(remove_rect.right() + 8.0, y - 19.5), vec2(116.0, 39.0));
    let text_x = artwork.left() - 14.0;
    let state_x = if compact {
        text_x
    } else {
        primary_rect.right() + 149.0
    };
    let text_left = if compact {
        primary_rect.right()
    } else {
        state_x
    } + 18.0;
    let text_width = (text_x - text_left).max(0.0);
    let title_y = y - if compact { 24.0 } else { 11.0 };
    txt(
        p,
        pos2(text_x, title_y),
        Align2::RIGHT_CENTER,
        title,
        18.0,
        TEXT,
        text_width,
    );
    txt(
        p,
        pos2(text_x, title_y + 23.0),
        Align2::RIGHT_CENTER,
        subtitle,
        13.5,
        MUTED,
        text_width,
    );
    download_status(
        p,
        pos2(state_x, y + if compact { 24.0 } else { 0.0 }),
        label,
        color,
    );

    let activate = primary.is_some_and(|button| download_button(ui, primary_rect, button));
    let secondary = if status == DownloadStatus::Downloading {
        DownloadButton::Cancel
    } else {
        DownloadButton::Remove
    };
    let remove = can_remove && download_button(ui, remove_rect, secondary);
    (activate, remove)
}

fn download_status(p: &Painter, right: Pos2, label: &str, color: Color32) {
    let galley = p.layout_no_wrap(a(label), FontId::proportional(12.5), color);
    let rect = Align2::RIGHT_CENTER.anchor_size(right, vec2(galley.size().x + 32.0, 24.0));
    p.rect_filled(rect, 10.0, mix(CARD, color, 0.11));
    p.circle_filled(right - vec2(11.0, 0.0), 3.0, color);
    let text_pos = pos2(rect.left() + 9.0, right.y - galley.size().y * 0.5);
    p.galley(text_pos, galley, color);
}

enum DownloadButton {
    Play,
    Download,
    Retry,
    Remove,
    Cancel,
}

fn download_button(ui: &egui::Ui, rect: Rect, button: DownloadButton) -> bool {
    let (label, primary) = match button {
        DownloadButton::Play => ("تشغيل", true),
        DownloadButton::Download => ("تنزيل", true),
        DownloadButton::Retry => ("إعادة المحاولة", true),
        DownloadButton::Remove => ("حذف التنزيل", false),
        DownloadButton::Cancel => ("إلغاء التنزيل", false),
    };
    let response = click(ui, rect, label);
    let response = if primary {
        response
    } else {
        response.on_hover_text(a(label))
    };
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
    let hover = hov(ui, &response);
    let (base, active, color) = if primary {
        (
            Color32::from_rgb(77, 33, 44),
            Color32::from_rgb(109, 46, 60),
            DOWNLOAD_ACCENT,
        )
    } else {
        (CARD, CARD_HI, mix(MUTED, TEXT, hover))
    };
    let p = ui.painter();
    p.rect_filled(rect, 11.0, mix(base, active, hover));
    let outline = if response.has_focus() {
        color
    } else {
        mix(DOWNLOAD_BORDER, color, hover * 0.28)
    };
    p.rect_stroke(rect, 11.0, Stroke::new(1.0_f32, outline));

    let c = if primary {
        rect.right_center() - vec2(15.0, 0.0)
    } else {
        rect.center()
    };
    let stroke = Stroke::new(1.5_f32, color);
    match button {
        DownloadButton::Play => ic_play(p, c, 11.0, color),
        DownloadButton::Download => ic_download(p, c, color),
        DownloadButton::Retry => {
            arc(p, c, 5.4, -89.0, 228.0, stroke);
            p.add(Shape::line(
                vec![
                    c + vec2(-5.2, -7.0),
                    c + vec2(-4.0, -4.0),
                    c + vec2(-1.0, -4.6),
                ],
                stroke,
            ));
        }
        DownloadButton::Remove => {
            p.line_segment([c + vec2(-7.0, -5.0), c + vec2(7.0, -5.0)], stroke);
            p.line_segment([c + vec2(-2.5, -8.0), c + vec2(2.5, -8.0)], stroke);
            p.add(Shape::line(
                vec![
                    c + vec2(-5.0, -3.0),
                    c + vec2(-4.0, 7.0),
                    c + vec2(4.0, 7.0),
                    c + vec2(5.0, -3.0),
                ],
                stroke,
            ));
        }
        DownloadButton::Cancel => {
            p.line_segment([c - vec2(5.0, 5.0), c + vec2(5.0, 5.0)], stroke);
            p.line_segment([c + vec2(-5.0, 5.0), c + vec2(5.0, -5.0)], stroke);
        }
    }
    if primary {
        txt(
            p,
            rect.center() - vec2(8.0, 0.0),
            Align2::CENTER_CENTER,
            label,
            14.0,
            color,
            rect.width() - 34.0,
        );
    }
    response.clicked()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn download_rows_fit_without_consuming_the_scroll_viewport() {
        for (width, height) in [(560.0, 620.0), (1780.0, 880.0)] {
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
            let screen = Rect::from_min_size(Pos2::ZERO, vec2(width, height));
            let input = egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let scroll = egui::ScrollArea::vertical()
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            downloads_column(ui, |ui, width| {
                                ui.add_space(24.0);
                                downloads_header(ui, width, 1);
                                ui.add_space(18.0);
                                for (index, (status, can_remove)) in [
                                    (DownloadStatus::Ready, true),
                                    (DownloadStatus::Missing, false),
                                    (DownloadStatus::Downloading, true),
                                    (DownloadStatus::Failed, true),
                                ]
                                .into_iter()
                                .enumerate()
                                {
                                    let mut artwork = Rect::NOTHING;
                                    let row = ui
                                        .push_id(index, |ui| {
                                            download_row(
                                                ui,
                                                width,
                                                "سورة الكهف",
                                                "ناصر القطامي",
                                                status,
                                                can_remove,
                                                |_, rect| artwork = rect,
                                            );
                                        })
                                        .response
                                        .rect;
                                    assert!((80.0..=96.0).contains(&row.height()), "{row:?}");
                                    assert!((row.width() - width).abs() <= 1.0, "{row:?}");
                                    assert!(
                                        (row.center().x - screen.center().x).abs() <= 1.0,
                                        "{row:?}"
                                    );
                                    assert!(artwork.is_positive() && row.contains_rect(artwork));
                                    ui.add_space(8.0);
                                }
                            });
                        });
                    assert!(scroll.content_size.y < scroll.inner_rect.height());
                });
            });
        }
    }
}
