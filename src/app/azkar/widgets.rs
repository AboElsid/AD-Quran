use super::*;

pub(super) const INDEX_VIEWPORT_HEIGHT: f32 = 370.0;

pub(super) fn home_shortcuts(
    ui: &mut egui::Ui,
    morning_done: bool,
    evening_done: bool,
) -> Option<Category> {
    prayer_view::rtl_row(ui, |ui| {
        let mut action = None;
        for (category, label, done) in [
            (Category::Morning, "أذكار الصباح", morning_done),
            (Category::Evening, "أذكار المساء", evening_done),
        ] {
            let label = if done {
                format!("{label} · اكتملت اليوم")
            } else {
                label.to_owned()
            };
            let color = if done { category.accent() } else { TEXT };
            if ui
                .add(
                    egui::Button::new(egui::RichText::new(a(&label)).color(color))
                        .fill(CARD)
                        .rounding(12.0)
                        .min_size(vec2(0.0, 32.0)),
                )
                .clicked()
            {
                action = Some(category);
            }
        }
        action
    })
    .inner
}

pub(super) fn header(ui: &mut egui::Ui, category: Category, completed: usize, streak: u32) {
    let width = ui.available_width();
    let accent = category.accent();
    let (rect, _) = ui.allocate_exact_size(vec2(width, 86.0), Sense::hover());
    let painter = ui.painter();
    rounded_grad(painter, rect, 18.0, |point| {
        let t = (point.x - rect.left()) / width.max(1.0);
        mix(CARD, accent, 0.035 + t * 0.09)
    });
    painter.rect_stroke(rect, 18.0, Stroke::new(1.0_f32, mix(BORDER, accent, 0.25)));

    let icon = Rect::from_center_size(rect.right_center() - vec2(47.0, 0.0), Vec2::splat(46.0));
    painter.rect_filled(icon, 13.0, mix(CARD_HI, accent, 0.16));
    category_icon(painter, icon.center(), category, accent);
    txt(
        painter,
        icon.left_center() - vec2(15.0, 11.0),
        Align2::RIGHT_CENTER,
        "الأذكار",
        30.0,
        TEXT,
        width * 0.42,
    );
    let streak_text = if streak > 0 {
        format!("المواظبة · {}", crate::app::streak::streak_label(streak))
    } else {
        "ابدأ سلسلتك اليوم بإتمام الصباح أو المساء".to_owned()
    };
    txt(
        painter,
        icon.left_center() + vec2(-15.0, 17.0),
        Align2::RIGHT_CENTER,
        &streak_text,
        12.5,
        if streak > 0 { accent } else { MUTED },
        width * 0.48,
    );

    let total = category.list().len();
    let progress_width = (width * 0.32).min(200.0);
    let x = rect.left() + 21.0;
    let y = rect.center().y;
    let label = if completed == total {
        "اكتملت الجلسة"
    } else {
        "تقدّم الجلسة"
    };
    txt(
        painter,
        pos2(x + progress_width, y - 16.0),
        Align2::RIGHT_CENTER,
        label,
        12.5,
        MUTED,
        progress_width,
    );
    txt(
        painter,
        pos2(x + progress_width, y + 4.0),
        Align2::RIGHT_CENTER,
        &count_label(completed, total),
        17.0,
        TEXT,
        progress_width,
    );
    meter(
        painter,
        Rect::from_min_size(pos2(x, y + 23.0), vec2(progress_width, 4.0)),
        completed as f32 / total as f32,
        accent,
    );
}

pub(super) fn categories(ui: &mut egui::Ui, progress: &DailyProgress) -> Option<Category> {
    let max_columns = if ui.available_width() >= 730.0 { 5 } else { 3 };
    let rects = grid_rects(ui, Category::ALL.len(), 130.0, 10.0, max_columns, |_| 50.0);
    let mut selection = None;
    for (category, rect) in Category::ALL.into_iter().zip(rects) {
        let active = progress.category == category;
        let accent = category.accent();
        let response = click(ui, rect, ("zikr_category", category.label()));
        response.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::WidgetType::SelectableLabel,
                ui.is_enabled(),
                active,
                category.label(),
            )
        });
        let hover = hov(ui, &response);
        let painter = ui.painter();
        let background = if active {
            mix(CARD, accent, 0.12 + hover * 0.05)
        } else {
            mix(CARD, CARD_HI, hover)
        };
        let outline = if response.has_focus() || active {
            mix(BORDER, accent, 0.7)
        } else {
            BORDER
        };
        painter.rect_filled(rect, 13.0, background);
        painter.rect_stroke(rect, 13.0, Stroke::new(1.0_f32, outline));
        let cat_list = category.list();
        let all_done = progress.session(category).completed(cat_list) == cat_list.len();
        let icon = rect.right_center() - vec2(22.0, 0.0);
        category_icon(painter, icon, category, if active || all_done { accent } else { MUTED });
        if all_done {
            let badge = rect.left_center() + vec2(16.0, 0.0);
            painter.circle_filled(badge, 9.0, mix(CARD, accent, 0.22));
            check(painter, badge, accent);
        }
        txt(
            painter,
            icon - vec2(17.0, 0.0),
            Align2::RIGHT_CENTER,
            category.label(),
            15.5,
            TEXT,
            rect.width() - if all_done { 72.0 } else { 52.0 },
        );
        if response.clicked() && !active {
            selection = Some(category);
        }
    }
    selection
}

pub(super) fn prayer_choices(ui: &mut egui::Ui, selected: usize) -> Option<usize> {
    prayer_view::rtl_row(ui, |ui| {
        let accent = Category::AfterPrayer.accent();
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.visuals_mut().selection.bg_fill = mix(CARD, accent, 0.16);
        ui.visuals_mut().selection.stroke = Stroke::new(1.0_f32, mix(BORDER, accent, 0.55));
        ui.label(egui::RichText::new(a("الصلاة")).size(13.0).color(MUTED));
        let mut choice = None;
        for (index, (_, label)) in prayer::ALERT_PRAYERS.iter().enumerate() {
            let active = selected == index;
            let button = egui::Button::new(egui::RichText::new(a(label)).color(if active {
                accent
            } else {
                TEXT
            }))
            .selected(active)
            .rounding(15.0)
            .min_size(vec2(56.0, 30.0));
            let response = ui.add(button).on_hover_cursor(CursorIcon::PointingHand);
            response.widget_info(|| {
                egui::WidgetInfo::selected(
                    egui::WidgetType::SelectableLabel,
                    ui.is_enabled(),
                    active,
                    *label,
                )
            });
            if response.clicked() && !active {
                choice = Some(index);
            }
        }
        choice
    })
    .inner
}

pub(super) fn index(
    ui: &mut egui::Ui,
    width: f32,
    category: Category,
    session: &Session,
    show_title: bool,
) -> Option<usize> {
    let list = category.list();
    let selected = session.selected_index(list);
    let accent = category.accent();
    egui::Frame::none()
        .fill(CARD)
        .rounding(16.0)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .inner_margin(12.0)
        .show(ui, |ui| {
            let inner_width = width - 24.0;
            ui.set_width(inner_width);
            if show_title {
                let (title, _) = ui.allocate_exact_size(vec2(inner_width, 27.0), Sense::hover());
                txt(
                    ui.painter(),
                    title.right_center() - vec2(5.0, 0.0),
                    Align2::RIGHT_CENTER,
                    "فهرس الأذكار",
                    16.0,
                    TEXT,
                    inner_width - 10.0,
                );
                ui.add_space(8.0);
            }
            let selection_id = ui.id().with("zikr_index_selection");
            let follow = ui.data_mut(|data| {
                let current = (category, selected);
                let previous = data.get_temp::<(Category, usize)>(selection_id);
                data.insert_temp(selection_id, current);
                previous != Some(current)
            });
            let salt = ("zikr_index_scroll", category.label());
            let row_pitch = 47.0 + ui.spacing().item_spacing.y;
            let content_height = (list.len() as f32 * row_pitch).max(0.0);
            let viewport_height = content_height.min(INDEX_VIEWPORT_HEIGHT);
            let mut area = egui::ScrollArea::vertical()
                .id_salt(salt)
                .max_height(viewport_height)
                .min_scrolled_height(viewport_height)
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysVisible)
                .auto_shrink([false, true])
                .animated(false);
            if follow {
                // Scroll only the index itself so the selected zikr stays visible,
                // without dragging the outer page along.
                let current = egui::scroll_area::State::load(ui.ctx(), ui.make_persistent_id(salt))
                    .map_or(0.0, |state| state.offset.y);
                let row_top = selected as f32 * row_pitch;
                let row_bottom = row_top + 44.0;
                let max_offset = (content_height - viewport_height).max(0.0);
                let target = if row_top < current {
                    row_top
                } else if row_bottom > current + viewport_height {
                    row_bottom - viewport_height
                } else {
                    current
                };
                area = area.vertical_scroll_offset(target.clamp(0.0, max_offset));
            }
            area.show_viewport(ui, |ui, _viewport| {
                    let inner_width = ui.available_width();
                    let mut choice = None;
                    for (index, zikr) in list.iter().enumerate() {
                        let count = session.count(zikr);
                        let complete = count == zikr.count;
                        let active = index == selected;
                        let (row, _) =
                            ui.allocate_exact_size(vec2(inner_width, 44.0), Sense::hover());
                        let response =
                            click(ui, row, ("zikr_index", zikr.id)).on_hover_text(a(zikr.title));
                        response.widget_info(|| {
                            egui::WidgetInfo::selected(
                                egui::WidgetType::SelectableLabel,
                                ui.is_enabled(),
                                active,
                                zikr.title,
                            )
                        });
                        let hover = hov(ui, &response);
                        let painter = ui.painter();
                        let fill = if active {
                            mix(CARD, accent, 0.11)
                        } else {
                            mix(CARD, CARD_HI, hover)
                        };
                        painter.rect_filled(row, 10.0, fill);
                        if active || response.has_focus() {
                            painter.rect_stroke(
                                row,
                                10.0,
                                Stroke::new(1.0_f32, mix(BORDER, accent, 0.57)),
                            );
                        }
                        let indicator = row.right_center() - vec2(18.0, 0.0);
                        painter.circle_filled(
                            indicator,
                            10.5,
                            if complete {
                                accent
                            } else {
                                mix(CARD_HI, accent, if active { 0.2 } else { 0.0 })
                            },
                        );
                        if complete {
                            check(painter, indicator, BG);
                        } else {
                            txt(
                                painter,
                                indicator,
                                Align2::CENTER_CENTER,
                                &digits(index + 1),
                                12.0,
                                if active { accent } else { MUTED },
                                18.0,
                            );
                        }
                        txt(
                            painter,
                            indicator - vec2(18.0, 0.0),
                            Align2::RIGHT_CENTER,
                            zikr.title,
                            14.0,
                            TEXT,
                            inner_width - 90.0,
                        );
                        txt(
                            painter,
                            row.left_center() + vec2(9.0, 0.0),
                            Align2::LEFT_CENTER,
                            &format!("{} / {}", digits(count.into()), digits(zikr.count.into())),
                            11.0,
                            if complete { accent } else { MUTED },
                            39.0,
                        );
                        if response.clicked() && !active {
                            choice = Some(index);
                        }
                        ui.add_space(3.0);
                    }
                    choice
                })
                .inner
        })
        .inner
}

pub(super) fn reader(
    ui: &mut egui::Ui,
    renderer: &mut mushaf::MushafRenderer,
    width: f32,
    category: Category,
    session: &Session,
) -> Option<Action> {
    let list = category.list();
    let selected = session.selected_index(list);
    let zikr = &list[selected];
    let accent = category.accent();
    let text_width = width - 52.0;
    let text_size = if width >= 540.0 { 30.0 } else { 24.0 };
    let key = format!("zikr_{}_{}", category.label(), zikr.id);
    let texture = renderer
        .render_block(ui.ctx(), &key, zikr.text, text_size, text_width, true)
        .map(|(id, size)| (id, size * (text_width / size.x).min(1.0)));
    let fallback = texture.is_none().then(|| {
        zikr.text
            .lines()
            .flat_map(|line| wrap_lines(ui.painter(), line, text_size, text_width, true))
            .collect::<Vec<_>>()
    });
    let line_height = text_size * 1.65;
    let text_height = texture.map_or_else(
        || line_height * fallback.as_ref().map_or(0, Vec::len) as f32,
        |(_, size)| size.y,
    );
    let note_lines = wrap_lines(ui.painter(), zikr.note, 12.5, text_width, true);
    let note_height = if note_lines.is_empty() {
        0.0
    } else {
        9.0 + note_lines.len() as f32 * 19.0
    };
    let (rect, _) = ui.allocate_exact_size(
        vec2(width, 69.0 + text_height.max(96.0) + note_height),
        Sense::hover(),
    );
    let painter = ui.painter();
    rounded_grad(painter, rect, 17.0, |point| {
        let t = (rect.bottom() - point.y) / rect.height();
        mix(CARD, accent, 0.025 + t * 0.047)
    });
    painter.rect_stroke(rect, 17.0, Stroke::new(1.0_f32, mix(BORDER, accent, 0.4)));
    let top = rect.top() + 26.0;
    let count_rect = txt(
        painter,
        pos2(rect.left() + 23.0, top),
        Align2::LEFT_CENTER,
        &format!("الذكر {}", count_label(selected + 1, list.len())),
        12.0,
        MUTED,
        130.0,
    );
    let copy_id = ui.id().with("zikr_copied");
    let now = ui.input(|i| i.time);
    let copied = ui.data(|data| {
        data.get_temp::<(Category, &'static str, f64)>(copy_id)
            .is_some_and(|(cat, id, at)| cat == category && id == zikr.id && now - at < 2.0)
    });
    let copy_label = if copied { "تم النسخ ✓" } else { "نسخ" };
    let copy_w = if copied { 76.0 } else { 48.0 };
    let copy_rect = Rect::from_min_size(pos2(count_rect.right() + 10.0, top - 11.0), vec2(copy_w, 22.0));
    let copy_resp = click(ui, copy_rect, ("zikr_copy", zikr.id)).on_hover_text(a("نسخ نص الذكر"));
    let copy_hover = hov(ui, &copy_resp);
    let painter = ui.painter();
    painter.rect_filled(
        copy_rect,
        11.0,
        if copied {
            mix(CARD, accent, 0.22)
        } else {
            mix(CARD, CARD_HI, copy_hover)
        },
    );
    txt(
        painter,
        copy_rect.center(),
        Align2::CENTER_CENTER,
        copy_label,
        11.5,
        if copied { accent } else { mix(MUTED, TEXT, copy_hover) },
        copy_w - 6.0,
    );
    if copy_resp.clicked() {
        let formatted = if zikr.note.is_empty() {
            format!("{}\n{}", zikr.title, zikr.text)
        } else {
            format!("{}\n{}\n({})", zikr.title, zikr.text, zikr.note)
        };
        ui.ctx().copy_text(formatted);
        ui.data_mut(|data| data.insert_temp(copy_id, (category, zikr.id, now)));
    }
    txt(
        painter,
        pos2(rect.right() - 23.0, top),
        Align2::RIGHT_CENTER,
        zikr.title,
        19.0,
        accent,
        (width - 250.0).max(120.0),
    );
    painter.line_segment(
        [
            rect.left_top() + vec2(22.0, 48.0),
            rect.right_top() + vec2(-22.0, 48.0),
        ],
        Stroke::new(1.0_f32, mix(BORDER, accent, 0.22)),
    );
    let center = pos2(
        rect.center().x,
        rect.top() + 54.0 + text_height.max(96.0) * 0.5,
    );
    if let Some((id, size)) = texture {
        egui::Image::new((id, size))
            .tint(TEXT)
            .paint_at(ui, Rect::from_center_size(center, size));
    } else if let Some(lines) = fallback {
        let first = center.y - text_height * 0.5 + line_height * 0.5;
        for (index, line) in lines.iter().enumerate() {
            txt(
                painter,
                pos2(center.x, first + index as f32 * line_height),
                Align2::CENTER_CENTER,
                line,
                text_size,
                TEXT,
                text_width,
            );
        }
    }
    for (index, line) in note_lines.iter().enumerate() {
        txt(
            painter,
            pos2(
                rect.center().x,
                rect.bottom() - note_height + 6.0 + index as f32 * 19.0,
            ),
            Align2::CENTER_CENTER,
            line,
            12.5,
            MUTED,
            text_width,
        );
    }
    ui.add_space(12.0);

    let count = session.count(zikr);
    let next = session.next_unfinished(list, selected);
    let recorded = count == zikr.count;
    let (action_label, action) = match (recorded, next) {
        (false, _) => ("عدّ تكرارًا", Some(Action::Record)),
        (true, Some(index)) => ("التالي غير المكتمل", Some(Action::Select(index))),
        (true, None) => ("اكتملت الجلسة", None),
    };
    let (counter, _) = ui.allocate_exact_size(vec2(width, 88.0), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(counter, 15.0, CARD);
    painter.rect_stroke(counter, 15.0, Stroke::new(1.0_f32, BORDER));
    let counter_right = counter.right() - 17.0;
    let top = counter.top();
    let counter_width = (width * 0.34).min(176.0);
    txt(
        painter,
        pos2(counter_right, top + 19.0),
        Align2::RIGHT_CENTER,
        if recorded {
            "تمّ الذكر"
        } else {
            "التكرارات"
        },
        12.5,
        if recorded { accent } else { MUTED },
        counter_width,
    );
    txt(
        painter,
        pos2(counter_right, top + 43.0),
        Align2::RIGHT_CENTER,
        &count_label(count.into(), zikr.count.into()),
        21.0,
        TEXT,
        counter_width,
    );
    let progress = Rect::from_min_size(
        pos2(counter_right - counter_width, top + 66.0),
        vec2(counter_width, 4.0),
    );
    meter(
        painter,
        progress,
        f32::from(count) / f32::from(zikr.count),
        accent,
    );

    let left = counter.left() + 14.0;
    let y = counter.center().y - 19.0;
    let undo_width = if width >= 450.0 { 76.0 } else { 57.0 };
    let undo = Rect::from_min_size(pos2(left, y), vec2(undo_width, 38.0));
    let action_width = (progress.left() - undo.right() - 28.0).clamp(80.0, 166.0);
    let primary = Rect::from_min_size(pos2(undo.right() + 8.0, y), vec2(action_width, 38.0));
    let undo_clicked = action_button(ui, undo, "تراجع", count > 0, None);
    let submitted = action_button(ui, primary, action_label, action.is_some(), Some(accent));
    ui.add_space(10.0);
    let navigation = prayer_view::rtl_row(ui, |ui| {
        let previous = ui.add_enabled(
            selected > 0,
            egui::Button::new(a("السابق"))
                .rounding(13.0)
                .min_size(vec2(70.0, 30.0)),
        );
        let next = ui.add_enabled(
            selected + 1 < list.len(),
            egui::Button::new(a("التالي"))
                .rounding(13.0)
                .min_size(vec2(70.0, 30.0)),
        );
        if previous.clicked() {
            Some(Action::Select(selected - 1))
        } else if next.clicked() {
            Some(Action::Select(selected + 1))
        } else {
            None
        }
    })
    .inner;
    if submitted {
        action
    } else if undo_clicked {
        Some(Action::Undo)
    } else {
        navigation
    }
}

fn action_button(
    ui: &egui::Ui,
    rect: Rect,
    label: &str,
    enabled: bool,
    accent: Option<Color32>,
) -> bool {
    let response = if enabled {
        click(ui, rect, ("zikr_action", label))
    } else {
        ui.interact(
            rect,
            ui.id().with(("inactive_zikr_action", label)),
            Sense::hover(),
        )
    };
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, label));
    let hover = hov(ui, &response);
    let (fill, foreground) = match (accent, enabled) {
        (Some(accent), true) => (mix(accent, TEXT, hover * 0.21), BG),
        (Some(accent), false) => (mix(CARD, accent, 0.12), accent),
        (None, true) => (mix(CARD_HI, BORDER, hover), TEXT),
        (None, false) => (CARD, MUTED),
    };
    let painter = ui.painter();
    painter.rect_filled(rect, 11.0, fill);
    if response.has_focus() || accent.is_none() {
        painter.rect_stroke(
            rect,
            11.0,
            Stroke::new(1.0_f32, if response.has_focus() { TEXT } else { BORDER }),
        );
    }
    txt(
        painter,
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        14.0,
        foreground,
        rect.width() - 10.0,
    );
    response.clicked()
}

fn meter(painter: &Painter, rect: Rect, value: f32, accent: Color32) {
    painter.rect_filled(rect, 2.0, CARD_HI);
    if value > 0.0 {
        let done = Rect::from_min_max(
            pos2(rect.right() - rect.width() * value, rect.top()),
            rect.right_bottom(),
        );
        painter.rect_filled(done, 2.0, accent);
    }
}

fn count_label(count: usize, total: usize) -> String {
    format!("{} من {}", digits(count), digits(total))
}

fn digits(count: usize) -> String {
    mushaf::to_arabic_digits(count)
}

fn check(painter: &Painter, center: Pos2, color: Color32) {
    painter.add(Shape::line(
        vec![
            center + vec2(-4.5, 0.0),
            center + vec2(-1.4, 3.0),
            center + vec2(4.8, -3.5),
        ],
        Stroke::new(1.5_f32, color),
    ));
}

fn category_icon(painter: &Painter, center: Pos2, category: Category, color: Color32) {
    let stroke = Stroke::new(1.4_f32, color);
    match category {
        Category::Morning => {
            painter.circle_stroke(center, 4.5, stroke);
            for angle in 0..8 {
                let direction = Vec2::angled(angle as f32 * std::f32::consts::FRAC_PI_4);
                painter.line_segment([center + direction * 7.0, center + direction * 9.5], stroke);
            }
        }
        Category::Evening => {
            arc(
                painter,
                center - vec2(1.0, 0.0),
                7.5,
                -65.0,
                63.0 - 360.0,
                stroke,
            );
            arc(painter, center + vec2(5.5, 0.0), 7.0, 105.0, 255.0, stroke);
        }
        Category::AfterPrayer => star8(painter, center, 6.6, stroke),
        Category::Bedtime => {
            ic_sparkle(painter, center - vec2(2.0, 1.0), 16.0, color, false);
            painter.circle_filled(center + vec2(7.0, -5.0), 1.35, color);
        }
        Category::Daily => ic_lyrics(painter, center, 17.0, color),
    }
}
