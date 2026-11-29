use super::*;
use crate::data::{Zikr, AZKAR_EVENING, AZKAR_MORNING};

#[derive(Default)]
struct Session {
    selected: usize,
    counts: HashMap<usize, u8>,
}

impl Session {
    fn record(&mut self, target: u8) {
        let count = self.counts.entry(self.selected).or_default();
        *count = count.saturating_add(1).min(target);
    }

    fn count(&self, index: usize) -> u8 {
        self.counts.get(&index).copied().unwrap_or_default()
    }

    fn next_unfinished(&self, list: &[Zikr]) -> Option<usize> {
        (1..list.len())
            .map(|step| (self.selected + step) % list.len())
            .find(|&index| self.count(index) < list[index].count)
    }
}

#[derive(Default)]
pub(super) struct Azkar {
    evening: bool,
    sessions: [Session; 2],
}

impl Azkar {
    pub(super) fn show(&mut self, ui: &mut egui::Ui, renderer: &mut mushaf::MushafRenderer) {
        let available = ui.available_width();
        let width = (available - 24.0).clamp(1.0, 740.0);
        ui.horizontal_top(|ui| {
            ui.add_space((available - width) / 2.0);
            ui.vertical(|ui| {
                ui.set_width(width);
                ui.add_space(20.0);
                prayer_view::rtl_row(ui, |ui| {
                    ui.label(egui::RichText::new(a("الأذكار")).size(26.0).color(TEXT));
                    ui.separator();
                    ui.selectable_value(&mut self.evening, false, a("الصباح"));
                    ui.selectable_value(&mut self.evening, true, a("المساء"));
                });
                let (list, accent) = if self.evening {
                    (AZKAR_EVENING, Color32::from_rgb(185, 167, 245))
                } else {
                    (AZKAR_MORNING, Color32::from_rgb(247, 191, 114))
                };
                let session = &mut self.sessions[usize::from(self.evening)];
                let completed = list
                    .iter()
                    .enumerate()
                    .filter(|(index, zikr)| session.count(*index) == zikr.count)
                    .count();

                ui.add_space(17.0);
                let progress = format!("الأذكار المكتملة {completed} من {}", list.len());
                prayer_view::rtl_row(ui, |ui| {
                    ui.label(egui::RichText::new(a(&progress)).size(13.0).color(MUTED));
                });

                // Each bead opens its own reading and reflects that reading's progress.
                prayer_view::rtl_row(ui, |ui| {
                    ui.spacing_mut().item_spacing.x = 7.0;
                    for (index, zikr) in list.iter().enumerate() {
                        let (rect, response) =
                            ui.allocate_exact_size(vec2(38.0, 42.0), Sense::click());
                        let response = response
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .on_hover_text(a(zikr.text));
                        let done = session.count(index) == zikr.count;
                        let selected = index == session.selected;
                        let fill = if done {
                            accent
                        } else if selected {
                            accent.gamma_multiply(0.25)
                        } else {
                            CARD_HI
                        };
                        ui.painter().circle_filled(rect.center(), 13.0, fill);
                        if selected {
                            ui.painter().circle_stroke(
                                rect.center(),
                                17.0,
                                Stroke::new(1.0_f32, accent),
                            );
                        }
                        let number = (index + 1).to_string();
                        ui.painter().text(
                            rect.center(),
                            Align2::CENTER_CENTER,
                            number,
                            FontId::proportional(13.0),
                            if done { BG } else { TEXT },
                        );
                        response.widget_info(|| {
                            egui::WidgetInfo::selected(
                                egui::WidgetType::SelectableLabel,
                                ui.is_enabled(),
                                selected,
                                zikr.text,
                            )
                        });
                        if response.clicked() {
                            session.selected = index;
                        }
                    }
                });

                let zikr = &list[session.selected];
                let count = session.count(session.selected);
                let text_size = if width >= 530.0 { 28.0 } else { 23.0 };
                let text_width = (width - 48.0).max(1.0);
                let key = format!("zikr_{}_{}", self.evening, session.selected);
                let texture = renderer
                    .render_block(ui.ctx(), &key, zikr.text, text_size, text_width, true)
                    .map(|(id, size)| (id, size * (text_width / size.x).min(1.0)));
                let fallback = texture
                    .is_none()
                    .then(|| wrap_lines(ui.painter(), zikr.text, text_size, text_width, true));
                ui.add_space(20.0);
                let line_height = text_size * 1.65;
                let text_height = texture.map_or_else(
                    || line_height * fallback.as_ref().map_or(0, Vec::len) as f32,
                    |(_, size)| size.y,
                );
                let (reading, _) = ui
                    .allocate_exact_size(vec2(width, text_height.max(94.0) + 56.0), Sense::hover());
                let painter = ui.painter();
                painter.rect_filled(reading, 20.0, mix(CARD, accent, 0.045));
                painter.rect_stroke(
                    reading,
                    20.0,
                    Stroke::new(1.0_f32, accent.gamma_multiply(0.24)),
                );
                star8(
                    painter,
                    pos2(reading.right() - 24.0, reading.top() + 21.0),
                    10.0,
                    Stroke::new(1.0_f32, accent.gamma_multiply(0.42)),
                );
                let text_center = reading.center() - vec2(0.0, 12.0);
                if let Some((id, size)) = texture {
                    egui::Image::new((id, size))
                        .tint(TEXT)
                        .paint_at(ui, Rect::from_center_size(text_center, size));
                } else if let Some(lines) = fallback {
                    let body = Rect::from_center_size(text_center, vec2(text_width, text_height));
                    let text_painter = painter.with_clip_rect(body);
                    for (index, line) in lines.iter().enumerate() {
                        let y = body.top() + (index as f32 + 0.5) * line_height;
                        text_painter.text(
                            pos2(text_center.x, y),
                            Align2::CENTER_CENTER,
                            a(line),
                            FontId::proportional(text_size),
                            TEXT,
                        );
                    }
                }
                txt(
                    painter,
                    pos2(reading.center().x, reading.bottom() - 17.0),
                    Align2::CENTER_CENTER,
                    zikr.note,
                    13.0,
                    accent,
                    (width - 35.0).max(1.0),
                );

                ui.add_space(18.0);
                ui.vertical_centered(|ui| {
                    let (ring, _) = ui.allocate_exact_size(vec2(112.0, 112.0), Sense::hover());
                    let center = ring.center();
                    ui.painter().circle_filled(center, 48.0, CARD);
                    ui.painter()
                        .circle_stroke(center, 49.0, Stroke::new(4.0_f32, CARD_HI));
                    if count == zikr.count {
                        ui.painter()
                            .circle_stroke(center, 49.0, Stroke::new(4.0_f32, accent));
                    } else if count > 0 {
                        arc(
                            ui.painter(),
                            center,
                            49.0,
                            -90.0,
                            -90.0 + 360.0 * f32::from(count) / f32::from(zikr.count),
                            Stroke::new(4.0_f32, accent),
                        );
                    }
                    ui.painter().text(
                        center,
                        Align2::CENTER_CENTER,
                        format!("{count} / {}", zikr.count),
                        FontId::monospace(22.0),
                        TEXT,
                    );

                    let next = session.next_unfinished(list);
                    let complete = count == zikr.count;
                    let title = if !complete {
                        "سجّل تكرارًا"
                    } else if next.is_some() {
                        "الذكر التالي غير المكتمل"
                    } else {
                        "اكتملت الأذكار"
                    };
                    let button =
                        egui::Button::new(egui::RichText::new(a(title)).size(15.0).color(BG))
                            .fill(accent)
                            .min_size(vec2(168.0, 38.0));
                    if ui
                        .add_enabled(!complete || next.is_some(), button)
                        .clicked()
                    {
                        if !complete {
                            session.record(zikr.count);
                        } else if let Some(index) = next {
                            session.selected = index;
                        }
                    }
                });
            });
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counting_caps_at_target_and_sessions_keep_their_own_place() {
        let mut azkar = Azkar::default();
        let morning = &mut azkar.sessions[0];
        morning.record(AZKAR_MORNING[0].count);
        morning.record(AZKAR_MORNING[0].count);
        assert_eq!(morning.count(0), 1);
        assert_eq!(morning.next_unfinished(AZKAR_MORNING), Some(1));
        morning.selected = 2;
        assert_eq!(azkar.sessions[1].selected, 0);
        assert_eq!(azkar.sessions[1].count(0), 0);
        assert_eq!(azkar.sessions[0].selected, 2);
    }
}
