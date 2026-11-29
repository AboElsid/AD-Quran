use super::*;

#[test]
fn azkar_reader_and_index_fit_wide_and_narrow_views() {
    for width in [440.0, 1120.0] {
        let ctx = test_context();
        let mut azkar = test_azkar();
        let mut renderer = mushaf::MushafRenderer::new();
        for category in Category::ALL {
            azkar.progress.category = category;
            let screen = Rect::from_min_size(Pos2::ZERO, vec2(width, 1000.0));
            let _ = ctx.run(
                egui::RawInput {
                    screen_rect: Some(screen),
                    ..Default::default()
                },
                |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        let available = ui.available_width();
                        let rendered = ui.scope(|ui| azkar.draw(ui, &mut renderer));
                        assert!(!rendered.inner);
                        assert!(
                            rendered.response.rect.width() <= available + 1.0,
                            "{width}: {:?}",
                            rendered.response.rect
                        );
                        let height = rendered.response.rect.height();
                        assert!((365.0..=1230.0).contains(&height), "{width}: {height}");
                    });
                },
            );
        }
    }
}

#[test]
fn index_keeps_multiple_rows_visible_and_follows_the_current_zikr() {
    let ctx = test_context();
    let mut session = Session::default();
    let list = Category::Bedtime.list();
    let screen = Rect::from_min_size(Pos2::ZERO, vec2(800.0, 600.0));
    let draw = |category, session: &Session| {
        ctx.run(
            egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    // The side column has no preallocated height in the application.
                    ui.horizontal_top(|ui| {
                        let sidebar = ui.allocate_ui_with_layout(
                            vec2(270.0, 0.0),
                            Layout::top_down(Align::Min),
                            |ui| index(ui, 270.0, category, session, true),
                        );
                        assert!((400.0..=450.0).contains(&sidebar.response.rect.height()));
                    });
                });
            },
        )
    };
    let visible = |output: &egui::FullOutput, zikr: &Zikr| {
        let title = a(zikr.title);
        output.shapes.iter().any(|paint| {
            matches!(&paint.shape, Shape::Text(text) if text.galley.text() == title
                && paint.clip_rect.contains_rect(Rect::from_min_size(text.pos, text.galley.size())))
        })
    };

    let first = draw(Category::Bedtime, &session);
    assert!(visible(&first, &list[0]));
    assert!(visible(&first, &list[5]));
    assert!(!visible(&first, list.last().unwrap()));

    session.select(list.last().unwrap());
    let _ = draw(Category::Bedtime, &session);
    assert!(visible(
        &draw(Category::Bedtime, &session),
        list.last().unwrap()
    ));

    let _ = draw(Category::Morning, &Session::default());
    let _ = draw(Category::Bedtime, &Session::default());
    assert!(visible(
        &draw(Category::Bedtime, &Session::default()),
        &list[0]
    ));
}

#[test]
fn primary_button_counts_and_undo_reopens_the_current_zikr() {
    let ctx = test_context();
    let mut azkar = test_azkar();
    let mut renderer = mushaf::MushafRenderer::new();
    let screen = Rect::from_min_size(Pos2::ZERO, vec2(1120.0, 1000.0));
    let mut draw = |azkar: &mut Azkar, events| {
        ctx.run(
            egui::RawInput {
                screen_rect: Some(screen),
                events,
                ..Default::default()
            },
            |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| azkar.draw(ui, &mut renderer));
            },
        )
    };
    let click_at = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    let primary = button_rect(&draw(&mut azkar, vec![]), Category::Morning.accent());
    let undo = pos2(primary.left() - 25.0, primary.center().y);
    let list = Category::Morning.list();
    for (position, expected_count, expected_selection) in [
        (primary.center(), 1, 0),
        (undo, 0, 0),
        (primary.center(), 1, 0),
        (primary.center(), 1, 1),
    ] {
        let _ = draw(&mut azkar, vec![egui::Event::PointerMoved(position)]);
        let _ = draw(&mut azkar, vec![click_at(position, true)]);
        let _ = draw(&mut azkar, vec![click_at(position, false)]);
        let current = azkar.progress.current();
        assert_eq!(current.count(&list[0]), expected_count, "{position:?}");
        assert_eq!(
            current.selected_index(list),
            expected_selection,
            "{position:?}"
        );
    }
}

fn button_rect(output: &egui::FullOutput, fill: Color32) -> Rect {
    output
        .shapes
        .iter()
        .find_map(|paint| match &paint.shape {
            Shape::Rect(button)
                if button.fill == fill && (button.rect.height() - 38.0).abs() < 0.1 =>
            {
                Some(button.rect)
            }
            _ => None,
        })
        .expect("the counter action is visible")
}

fn test_azkar() -> Azkar {
    Azkar {
        progress: DailyProgress::new(chrono::NaiveDate::from_ymd_opt(2026, 11, 29).unwrap()),
        path: PathBuf::new(),
        streak: AzkarStreak::default(),
        streak_path: PathBuf::new(),
        streak_dirty: false,
        index_open: false,
        reset_open: false,
        save_failed: false,
    }
}

fn test_context() -> egui::Context {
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
    ctx
}
