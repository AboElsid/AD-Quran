use crate::app::*;

const READING_COLUMN_WIDTH: f32 = 1120.0;
const READING_END_SPACE: f32 = 36.0;
const BOOKMARK_ACCENT: Color32 = Color32::from_rgb(255, 167, 178);
const DIM_VERSE_COLOR: Color32 = Color32::from_rgb(132, 131, 143);

#[derive(Clone, Copy)]
struct PinnedVerse {
    number: usize,
    scroll_offset: Option<f32>,
}

enum ReadingAction {
    Select(usize),
    Resume,
}

impl AdQuranApp {
    pub(in crate::app) fn ui_reading_header(&mut self, ui: &mut egui::Ui) {
        let surah = self.reading_surah;
        let saved = self
            .settings
            .reading_position
            .filter(|(number, _)| (1..=SURAHS.len()).contains(number));
        let subtitle = match saved {
            Some((number, ayah)) if number == surah => format!(
                "موضع القراءة المحفوظ · الآية {}",
                mushaf::to_arabic_digits(ayah)
            ),
            _ => "اضغط على الآية لحفظ موضع القراءة".to_owned(),
        };
        let available = ui.available_rect_before_wrap();
        let inset = (available.width() - READING_COLUMN_WIDTH).max(0.0) * 0.5;
        let action = ui
            .allocate_new_ui(
                egui::UiBuilder::new()
                    .max_rect(available.shrink2(vec2(inset, 0.0)))
                    .layout(Layout::top_down(Align::Min)),
                |ui| {
                    ui.add_space(6.0);
                    self.title_row(ui, "المصحف", &subtitle);
                    let action = reading_toolbar(ui, surah, saved.is_some()).inner;
                    if let Some((number, ayah)) = self.pending_khatma_mark.filter(|(number, _)| *number == surah) {
                        ui.add_space(6.0);
                        prayer_view::rtl_row(ui, |ui| {
                            let label = format!(
                                "سجّل في الختمة لحد الآية {}",
                                mushaf::to_arabic_digits(ayah)
                            );
                            let confirmed = ui.button(a(&label))
                                .on_hover_text(a("أكّد فقط لو قرأت كل الآيات لحد الموضع ده"))
                                .clicked();
                            let dismissed = ui.button(a("تجاهل")).clicked();
                            if confirmed {
                                self.khatma.record(number, ayah, true);
                            }
                            if confirmed || dismissed {
                                self.pending_khatma_mark = None;
                            }
                        });
                    }
                    ui.add_space(8.0);
                    ui.separator();
                    action
                },
            )
            .inner;
        match action {
            Some(ReadingAction::Select(number)) => self.change_reading_surah(number, saved),
            Some(ReadingAction::Resume) => {
                if let Some((number, _)) = saved {
                    self.change_reading_surah(number, saved);
                }
            }
            None => {}
        }
    }

    pub(in crate::app) fn ui_reading(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let surah = self.reading_surah;
        self.ensure_ayahs_loaded(ctx, surah);
        let ayahs = self
            .ayah_cache
            .lock()
            .ok()
            .and_then(|cache| cache.get(&surah).cloned());
        let Some(ayahs) = ayahs else {
            ui.vertical_centered(|ui| {
                ui.add_space(22.0);
                ui.spinner();
                ui.label(a("جاري تحميل الآيات"));
            });
            return;
        };
        if ayahs.is_empty() {
            ui.vertical_centered(|ui| {
                ui.add_space(22.0);
                ui.label(a("تعذّر تحميل الآيات. تأكد من اتصال الإنترنت."));
                if ui.button(a("إعادة المحاولة")).clicked() {
                    self.ayah_cache.lock().unwrap().remove(&surah);
                    ctx.request_repaint();
                }
            });
            return;
        }

        let saved_ayah = self
            .settings
            .reading_position
            .filter(|(number, _)| *number == surah)
            .map(|(_, ayah)| ayah);
        let font = self.settings.mushaf_size.clamp(24.0, 42.0);
        if let Some(ayah) = reading_verses(
            ui,
            &mut self.mushaf,
            surah,
            &ayahs,
            font,
            saved_ayah,
            self.reading_jump.take(),
        ) {
            let position = Some((surah, ayah));
            if self.settings.reading_position != position {
                self.settings.reading_position = position;
                save_settings(&self.settings);
            }
            self.pending_khatma_mark = self.khatma.far_jump_target(surah, ayah);
            if self.pending_khatma_mark.is_none() {
                self.khatma.record(surah, ayah, false);
            }
            ctx.request_repaint();
        }
    }

    fn change_reading_surah(&mut self, surah: usize, saved: Option<(usize, usize)>) {
        self.pending_khatma_mark = None;
        self.reading_surah = surah;
        self.reading_jump = Some(
            saved
                .filter(|(number, _)| *number == surah)
                .map_or(1, |(_, ayah)| ayah),
        );
    }
}

fn reading_verses(
    ui: &mut egui::Ui,
    renderer: &mut mushaf::MushafRenderer,
    surah: usize,
    ayahs: &[AyahItem],
    font: f32,
    saved: Option<usize>,
    jump: Option<usize>,
) -> Option<usize> {
    let top = ui.next_widget_position();
    let ctx = ui.ctx().clone();
    let viewport = ui.clip_rect();
    let scroll_offset = viewport.top() - top.y;
    let focus_id = ui.id().with("pinned_verse");
    let pinned = ui.data_mut(|data| {
        let mut pin = data.get_temp::<PinnedVerse>(focus_id)?;
        if (*pin.scroll_offset.get_or_insert(scroll_offset) - scroll_offset).abs() > 0.5 {
            data.remove::<PinnedVerse>(focus_id);
            return None;
        }
        data.insert_temp(focus_id, pin);
        Some(pin.number)
    });
    ui.add_space(8.0);
    let available = ui.available_width();
    let width = available.min(READING_COLUMN_WIDTH);
    let text_width = ((width - 68.0) / 24.0).floor().max(7.0) * 24.0;
    if surah != 1 && surah != 9 {
        let bismillah = "بِسْمِ ٱللَّهِ ٱلرَّحْمَٰنِ ٱلرَّحِيمِ";
        if let Some((texture, size)) =
            renderer.render_block(&ctx, "basmalah", bismillah, 30.0, text_width, true)
        {
            let row = ui
                .allocate_exact_size(vec2(available, size.y), Sense::hover())
                .0;
            egui::Image::new((texture, size))
                .paint_at(ui, Rect::from_center_size(row.center(), size));
        }
    }
    let target = jump
        .zip(ayahs.last())
        .map(|(ayah, last)| ayah.clamp(1, last.number.max(1)));
    if target == Some(1) {
        ui.scroll_to_rect(Rect::from_min_size(top, Vec2::ZERO), Some(Align::Min));
    }
    let mut selected = None;
    let mut visible = Vec::new();
    for item in ayahs {
        let lines = renderer.reading_lines((surah, item.number), &item.text, font, text_width);
        let height = font * (1.0 + 2.15 * lines.len().max(1) as f32) + 8.0;
        let row = ui
            .allocate_exact_size(vec2(available, height), Sense::hover())
            .0;
        let verse = Rect::from_center_size(row.center(), vec2(width, height));
        if target == Some(item.number) && item.number > 1 {
            ui.scroll_to_rect(verse, Some(Align::Min));
        }
        if !ui.is_rect_visible(row) {
            continue;
        }
        let marked = saved == Some(item.number);
        let hint = if marked {
            "موضع القراءة المحفوظ"
        } else {
            "حفظ موضع القراءة عند هذه الآية"
        };
        let response = click(ui, verse, ("reading_verse", item.number)).on_hover_text(a(hint));
        if response.clicked() {
            selected = Some(item.number);
            ui.scroll_to_rect(verse, Some(Align::Min));
        }
        visible.push((item, verse, response, marked, hint, lines));
    }
    ui.add_space(READING_END_SPACE);

    let requested = selected.or(target);
    if let Some(number) = requested {
        // Adopt the final scroll position on the next frame, including clamped jumps.
        ui.data_mut(|data| {
            data.insert_temp(
                focus_id,
                PinnedVerse {
                    number,
                    scroll_offset: None,
                },
            )
        });
        ctx.request_repaint();
    }
    let mut reading_line = viewport.top() + (font * 2.5).min(viewport.height() * 0.25);
    let end = ui.next_widget_position().y;
    if end - top.y > viewport.height() {
        let remaining = (end - viewport.bottom()).max(0.0);
        // Move the reading line toward the last verse as the remaining scroll space runs out.
        reading_line =
            reading_line.max(viewport.bottom() - READING_END_SPACE - 16.0 - remaining * 2.0);
    }
    let active = requested
        .or(pinned)
        .filter(|number| visible.iter().any(|(item, ..)| item.number == *number))
        .or_else(|| {
            visible
                .iter()
                .find(|(_, verse, ..)| verse.bottom() > reading_line)
                .or_else(|| visible.last())
                .map(|(item, ..)| item.number)
        });

    for (item, verse, response, marked, hint, lines) in visible {
        let number = mushaf::to_arabic_digits(item.number);
        response.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::WidgetType::SelectableLabel,
                ui.is_enabled(),
                marked,
                format!("الآية {number} · {hint}"),
            )
        });
        let painter = ui.painter();
        let marker = pos2(verse.right() - 28.0, verse.top() + font * 1.4);
        let hover = hov(ui, &response);
        let is_active = active == Some(item.number);
        let verse_color = if is_active { TEXT } else { DIM_VERSE_COLOR };
        let fill = if marked {
            mix(WINE, GOLD, hover * 0.14)
        } else {
            mix(CARD, CARD_HI, hover)
        };
        painter.circle_filled(marker, 14.0, fill);
        if response.has_focus() {
            painter.circle_stroke(marker, 14.0, Stroke::new(1.0_f32, BOOKMARK_ACCENT));
        }
        if marked {
            let icon = marker + vec2(0.0, 25.0);
            painter.add(Shape::closed_line(
                vec![
                    icon + vec2(-4.0, -5.0),
                    icon + vec2(4.0, -5.0),
                    icon + vec2(4.0, 5.0),
                    icon + vec2(0.0, 2.0),
                    icon + vec2(-4.0, 5.0),
                ],
                Stroke::new(1.3_f32, BOOKMARK_ACCENT),
            ));
        }
        txt(
            painter,
            marker,
            Align2::CENTER_CENTER,
            &number,
            13.5,
            if marked {
                BOOKMARK_ACCENT
            } else if is_active {
                mix(MUTED, TEXT, hover)
            } else {
                DIM_VERSE_COLOR
            },
            28.0,
        );
        if let Some((texture, size)) =
            renderer.render_reading_verse(&ctx, (surah, item.number), &lines, font, text_width)
        {
            let origin = pos2(verse.right() - size.x - 56.0, verse.top() + 4.0);
            egui::Image::new((texture, size))
                .tint(verse_color)
                .paint_at(ui, Rect::from_min_size(origin, size));
        }
    }
    selected
}

fn reading_toolbar(
    ui: &mut egui::Ui,
    surah: usize,
    can_resume: bool,
) -> egui::InnerResponse<Option<ReadingAction>> {
    prayer_view::rtl_row(ui, |ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.spacing_mut().interact_size.y = 30.0;
        ui.visuals_mut().widgets.inactive.fg_stroke.color = TEXT;
        let mut action = None;
        egui::ComboBox::from_id_salt("reading_surah")
            .width(144.0)
            .selected_text(a(&format!("سورة {}", SURAHS[surah - 1])))
            .height(340.0)
            .show_ui(ui, |ui| {
                for (index, name) in SURAHS.iter().enumerate() {
                    if ui.selectable_label(index + 1 == surah, a(name)).clicked() {
                        action = Some(ReadingAction::Select(index + 1));
                    }
                }
            });
        if ui
            .add_enabled(
                surah > 1,
                egui::Button::new(a("السورة السابقة")).rounding(15.0),
            )
            .clicked()
        {
            action = Some(ReadingAction::Select(surah - 1));
        }
        if ui
            .add_enabled(
                surah < SURAHS.len(),
                egui::Button::new(a("السورة التالية")).rounding(15.0),
            )
            .clicked()
        {
            action = Some(ReadingAction::Select(surah + 1));
        }
        if can_resume
            && ui
                .add(
                    egui::Button::new(
                        egui::RichText::new(a("متابعة القراءة")).color(BOOKMARK_ACCENT),
                    )
                    .fill(Color32::from_rgb(69, 29, 37))
                    .rounding(15.0),
                )
                .on_hover_text(a("الانتقال إلى الآية المحفوظة"))
                .clicked()
        {
            action = Some(ReadingAction::Resume);
        }
        action
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_one_verse_stays_bright_while_scrolling() {
        let ctx = egui::Context::default();
        let mut renderer = mushaf::MushafRenderer::new();
        let ayahs: Vec<_> = (1..=12)
            .map(|number| AyahItem {
                number,
                text: "ٱلْحَمْدُ لِلَّهِ رَبِّ ٱلْعَٰلَمِينَ".into(),
                tafsir: String::new(),
                en: String::new(),
            })
            .collect();
        let mut bottom_offset = 0.0;
        for (offset, expected_active) in [
            (Some(0.0), Some(0)),
            (Some(80.0), Some(1)),
            (Some(0.0), Some(0)),
            (None, None),
        ] {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 620.0))),
                ..Default::default()
            };
            let offset = offset.unwrap_or(bottom_offset);
            let output = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let scroll = egui::ScrollArea::vertical()
                        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                        .vertical_scroll_offset(offset)
                        .show(ui, |ui| {
                            reading_verses(ui, &mut renderer, 1, &ayahs, 32.0, Some(3), None);
                        });
                    bottom_offset = scroll.content_size.y - scroll.inner_rect.height();
                });
            });
            let colors = verse_colors(&output);
            let active = expected_active.unwrap_or(colors.len() - 1);
            assert_eq!(colors.iter().filter(|&&color| color == TEXT).count(), 1);
            assert!(
                colors.iter().enumerate().all(|(index, &color)| {
                    color
                        == if index == active {
                            TEXT
                        } else {
                            DIM_VERSE_COLOR
                        }
                }),
                "{offset}: {colors:?}"
            );
        }
    }

    #[test]
    fn selected_or_saved_verse_stays_bright_when_scrolling_is_clamped() {
        let ctx = egui::Context::default();
        let mut renderer = mushaf::MushafRenderer::new();
        let ayahs: Vec<_> = (1..=3)
            .map(|number| AyahItem {
                number,
                text: "ٱلْحَمْدُ لِلَّهِ رَبِّ ٱلْعَٰلَمِينَ".into(),
                tafsir: String::new(),
                en: String::new(),
            })
            .collect();
        let click = |pressed| egui::Event::PointerButton {
            pos: pos2(400.0, 180.0),
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        for (jump, events, expected_selection, active) in [
            (Some(3), vec![], None, 2),
            (None, vec![], None, 2),
            (None, vec![click(true)], None, 2),
            (None, vec![click(false)], Some(2), 1),
            (None, vec![], None, 1),
        ] {
            let input = egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(800.0, 620.0))),
                events,
                ..Default::default()
            };
            let output = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    let scroll = egui::ScrollArea::vertical().animated(false).show(ui, |ui| {
                        reading_verses(ui, &mut renderer, 1, &ayahs, 32.0, Some(3), jump)
                    });
                    assert_eq!(scroll.state.offset.y, 0.0);
                    assert_eq!(scroll.inner, expected_selection);
                });
            });
            let mut expected_colors = vec![DIM_VERSE_COLOR; 3];
            expected_colors[active] = TEXT;
            assert_eq!(verse_colors(&output), expected_colors);
        }
    }

    fn verse_colors(output: &egui::FullOutput) -> Vec<Color32> {
        output
            .shapes
            .iter()
            .filter_map(|paint| match &paint.shape {
                Shape::Rect(rect) if rect.fill_texture_id != egui::TextureId::default() => {
                    Some(rect.fill)
                }
                _ => None,
            })
            .collect()
    }

    #[test]
    fn reading_toolbar_stays_compact_when_jumping_to_a_bookmark() {
        for width in [420.0, 1520.0] {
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
            let mut renderer = mushaf::MushafRenderer::new();
            let ayahs: Vec<_> = (1..=20)
                .map(|number| AyahItem {
                    number,
                    text: "ٱلْحَمْدُ لِلَّهِ رَبِّ ٱلْعَٰلَمِينَ".into(),
                    tafsir: String::new(),
                    en: String::new(),
                })
                .collect();
            for jump in [Some(10), None, Some(1)] {
                let input = egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, 620.0))),
                    ..Default::default()
                };
                let output = ctx.run(input, |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        let toolbar = reading_toolbar(ui, 1, true).response.rect;
                        let scroll = egui::ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .animated(false)
                            .show(ui, |ui| {
                                reading_verses(ui, &mut renderer, 1, &ayahs, 32.0, Some(10), jump)
                            });
                        assert!(toolbar.height() <= 75.0, "{toolbar:?}");
                        assert!(scroll.inner_rect.top() >= toolbar.bottom());
                        assert!(scroll.inner_rect.height() > 500.0);
                        if jump == Some(1) {
                            assert!(scroll.state.offset.y <= 1.0);
                        } else {
                            assert!(scroll.state.offset.y > 950.0);
                        }
                        assert!(scroll.inner.is_none());
                    });
                });
                if jump.is_none() {
                    assert!(output.shapes.iter().any(|paint| {
                        matches!(&paint.shape, Shape::Circle(marker) if marker.radius == 14.0 && marker.fill == WINE)
                    }));
                    assert!(!output.shapes.iter().any(|paint| {
                        matches!(&paint.shape, Shape::Rect(rect) if rect.rect.width() > 300.0
                            && rect.fill == GOLD.gamma_multiply(0.13))
                    }));
                }
            }
        }
    }
}
