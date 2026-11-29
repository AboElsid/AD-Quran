use super::*;

impl AdQuranApp {
    pub(in crate::app) fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut fonts = FontDefinitions::default();
        fonts.font_data.insert("ad_arabic".to_owned(), FontData::from_static(FONT_BYTES));
        fonts.families.entry(FontFamily::Proportional).or_default().insert(0, "ad_arabic".to_owned());
        fonts.families.entry(FontFamily::Monospace).or_default().insert(0, "ad_arabic".to_owned());
        cc.egui_ctx.set_fonts(fonts);

        let mut style = (*cc.egui_ctx.style()).clone();
        let mut v = egui::Visuals::dark();
        v.panel_fill = BG;
        v.window_fill = SURFACE;
        v.extreme_bg_color = CARD;
        v.faint_bg_color = CARD;
        v.selection.bg_fill = GOLD.gamma_multiply(0.35);
        v.selection.stroke = Stroke::new(1.0_f32, GOLD);
        v.window_rounding = Rounding::same(16.0);
        v.menu_rounding = Rounding::same(12.0);
        v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT);
        for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active] {
            w.rounding = Rounding::same(12.0);
            w.bg_stroke = Stroke::NONE;
        }
        v.widgets.inactive.weak_bg_fill = CARD;
        v.widgets.hovered.weak_bg_fill = CARD_HI;
        v.widgets.active.weak_bg_fill = CARD_HI;
        v.popup_shadow = Shadow { offset: vec2(0.0, 8.0), blur: 24.0, spread: 0.0, color: Color32::from_black_alpha(160) };
        style.visuals = v;
        style.spacing.scroll = egui::style::ScrollStyle::floating();
        style.interaction.selectable_labels = false;
        cc.egui_ctx.set_style(style);

        let logo_tex = resvg::usvg::Tree::from_data(LOGO_SVG, &resvg::usvg::Options::default()).ok().and_then(|tree| {
            let sz = tree.size();
            let scale = 128.0 / sz.width().max(sz.height()).max(1.0);
            let w = (sz.width() * scale).round().max(1.0) as u32;
            let h = (sz.height() * scale).round().max(1.0) as u32;
            let mut pixmap = resvg::tiny_skia::Pixmap::new(w, h)?;
            let ts = resvg::tiny_skia::Transform::from_scale(scale, scale);
            resvg::render(&tree, ts, &mut pixmap.as_mut());
            Some(cc.egui_ctx.load_texture("ad_logo", egui::ColorImage::from_rgba_premultiplied([w as usize, h as usize], pixmap.data()), egui::TextureOptions::LINEAR))
        });
        let pattern_tex = image::load_from_memory(GEOMETRIC_PATTERN).ok().map(|image| {
            let rgba = image.into_rgba8();
            let size = [rgba.width() as usize, rgba.height() as usize];
            cc.egui_ctx.load_texture(
                "geometric_pattern",
                egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw()),
                egui::TextureOptions::LINEAR_REPEAT,
            )
        });
        let settings = load_settings();
        let prayer_city_buf = settings.prayer_city.clone();
        let prayer_country_buf = settings.prayer_country.clone();
        let audio = AudioEngine::new(settings.enhance, settings.mono, settings.eq_enabled, settings.eq_gains);
        let active_rec = settings.last_rec_idx.min(RECITERS.len().saturating_sub(1));
        let progress = load_progress();
        let track = Track::restore(&settings, &progress);
        let reading_surah = settings.reading_position.map_or(1, |(surah, _)| surah.clamp(1, SURAHS.len()));
        Self {
            view: View::Home,
            search: String::new(),
            active_rec,
            selected_reciter_surah: None,
            track,
            repeat: false,
            scrub: None,
            settings,
            liked: load_liked(),
            liked_eps: load_liked_episodes(),
            progress,
            last_prog_save: std::time::Instant::now(),
            lyrics_mode: LyricsMode::AyahOnly,
            ayah_cache: Arc::new(Mutex::new(HashMap::new())),
            ayah_loading: Arc::new(Mutex::new(HashMap::new())),
            timing_cache: Arc::new(Mutex::new(HashMap::new())),
            timing_loading: Arc::new(Mutex::new(HashMap::new())),
            last_active_ayah: 0,
            backup_msg: None,
            mushaf: mushaf::MushafRenderer::new(),
            images: ImageStore::new(),
            logo_tex,
            pattern_tex,
            now_panel_override: None,
            audio,
            downloads: audio::Downloads::default(),
            discord: discord::DiscordRpc::new("1576038189687246965"),
            updater: updater::Updater::check_in_background(),
            show_update_notes: false,
            sleep_until: None,
            azkar: azkar::Azkar::new(),
            khatma: khatma::Khatma::new(),
            pod_eps: Arc::new(Mutex::new(HashMap::new())),
            pod_loading: Arc::new(Mutex::new(HashMap::new())),
            prayer: prayer::PrayerManager::new(),
            #[cfg(windows)]
            taskbar_prayer: None,
            #[cfg(windows)]
            tray: None,
            force_exit: false,
            prayer_city_buf,
            prayer_country_buf,
            prayer_location_request: None,
            prayer_location_error: None,
            prayer_location_expanded: false,
            adhan_banner: None,
            resume_after_adhan: false,
            reading_surah,
            reading_jump: None,
            pending_khatma_mark: None,
        }
    }
}

pub(crate) fn run() -> eframe::Result<()> {
    let icon = resvg::usvg::Tree::from_data(LOGO_SVG, &resvg::usvg::Options::default()).ok().and_then(|tree| {
        let sz = tree.size();
        let scale = 64.0 / sz.width().max(sz.height()).max(1.0);
        let mut pixmap = resvg::tiny_skia::Pixmap::new(64, 64)?;
        let dx = (64.0 - sz.width() * scale) * 0.5;
        let dy = (64.0 - sz.height() * scale) * 0.5;
        let ts = resvg::tiny_skia::Transform::from_scale(scale, scale).post_translate(dx, dy);
        resvg::render(&tree, ts, &mut pixmap.as_mut());
        Some(std::sync::Arc::new(egui::IconData { rgba: pixmap.take(), width: 64, height: 64 }))
    });
    let mut vp = egui::ViewportBuilder::default()
        .with_decorations(false)
        .with_inner_size([1280.0, 820.0])
        .with_min_inner_size([940.0, 640.0])
        .with_title("AD Quran");
    if let Some(ic) = icon {
        vp = vp.with_icon(ic);
    }
    let options = eframe::NativeOptions {
        viewport: vp,
        ..Default::default()
    };
    eframe::run_native("AD Quran", options, Box::new(|cc| Ok(Box::new(AdQuranApp::new(cc)))))
}
