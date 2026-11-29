use crate::app::*;

impl AdQuranApp {
    pub(in crate::app) fn ui_settings(&mut self, ui: &mut egui::Ui) {
        let avail_w = ui.available_width();
        let col_w = avail_w.min(760.0);
        let pad_x = ((avail_w - col_w) * 0.5).max(0.0);

        ui.horizontal(|ui| {
            if pad_x > 0.0 {
                ui.add_space(pad_x);
            }
            ui.vertical(|ui| {
                ui.set_width(col_w);

                // Page header
                let (hrect, _) = ui.allocate_exact_size(vec2(col_w, 58.0), Sense::hover());
                let hp = ui.painter().clone();
                txt(&hp, pos2(hrect.right(), hrect.center().y - 10.0), Align2::RIGHT_CENTER, "الإعدادات", 30.0, TEXT, col_w);
                txt(&hp, pos2(hrect.right(), hrect.center().y + 20.0), Align2::RIGHT_CENTER, "خصّص الصوت والعرض والتخزين لتجربة استماع مثالية", 13.5, MUTED, col_w);
                ui.add_space(10.0);

                // Local helpers for clean Modern sections & borderless rows
                let section_hdr = |ui: &mut egui::Ui, title: &str, top_div: bool| {
                    if top_div {
                        ui.add_space(10.0);
                        let (dr, _) = ui.allocate_exact_size(vec2(col_w, 1.0), Sense::hover());
                        ui.painter().rect_filled(dr, 0.0, Color32::from_white_alpha(16));
                        ui.add_space(14.0);
                    } else {
                        ui.add_space(6.0);
                    }
                    let (sr, _) = ui.allocate_exact_size(vec2(col_w, 28.0), Sense::hover());
                    txt(&ui.painter().clone(), sr.right_center(), Align2::RIGHT_CENTER, title, 16.5, TEXT, col_w);
                    ui.add_space(4.0);
                };

                let flat_toggle = |ui: &mut egui::Ui, title: &str, desc: &str, val: &mut bool| -> bool {
                    let (rect, _) = ui.allocate_exact_size(vec2(col_w, 56.0), Sense::hover());
                    let resp = click(ui, rect, ("stog", title));
                    let t = hov(ui, &resp);
                    let p = ui.painter().clone();
                    if t > 0.01 {
                        p.rect_filled(rect, 10.0, Color32::from_white_alpha((10.0 * t) as u8));
                    }
                    txt(&p, pos2(rect.right() - 6.0, rect.center().y - 10.0), Align2::RIGHT_CENTER, title, 14.5, TEXT, col_w - 90.0);
                    txt(&p, pos2(rect.right() - 6.0, rect.center().y + 11.0), Align2::RIGHT_CENTER, desc, 12.5, MUTED, col_w - 90.0);
                    let on = ui.ctx().animate_bool_with_time(resp.id.with("on"), *val, 0.16);
                    let sw = Rect::from_center_size(pos2(rect.left() + 30.0, rect.center().y), vec2(46.0, 26.0));
                    p.rect_filled(sw, 13.0, mix(Color32::from_rgb(62, 62, 70), GOLD, on));
                    let kx = sw.right() - 13.0 + (sw.left() + 13.0 - (sw.right() - 13.0)) * on;
                    p.circle_filled(pos2(kx, sw.center().y), 9.5, Color32::WHITE);
                    if resp.clicked() {
                        *val = !*val;
                        return true;
                    }
                    false
                };

                section_hdr(ui, "التشغيل والصوت", false);
                if flat_toggle(ui, "التشغيل التلقائي", "تشغيل السورة أو الحلقة التالية تلقائياً عند انتهاء الحالية", &mut self.settings.autoplay) {
                    save_settings(&self.settings);
                }
                if flat_toggle(ui, "تنقية الصوت وإزالة الضوضاء", "تقليل الوشّ والهمهمة وإبراز تفاصيل الصوت أثناء التشغيل", &mut self.settings.enhance) {
                    self.set_audio_enhancement(self.settings.enhance);
                }
                if flat_toggle(ui, "الصوت الأحادي (Mono Audio)", "دمج القناتين اليمنى واليسرى معاً — مثالي للاستماع بسماعة واحدة", &mut self.settings.mono) {
                    self.audio.mono.store(self.settings.mono, Ordering::SeqCst);
                    save_settings(&self.settings);
                }

                let pill_w = |p: &Painter, lbl: &str| p.layout_no_wrap(a(lbl), FontId::proportional(15.0), TEXT).size().x + 44.0;

                // Playback speed row
                {
                    let (rect, _) = ui.allocate_exact_size(vec2(col_w, 54.0), Sense::hover());
                    let p = ui.painter().clone();
                    txt(&p, pos2(rect.right() - 6.0, rect.center().y - 10.0), Align2::RIGHT_CENTER, "سرعة التشغيل", 14.5, TEXT, col_w - 280.0);
                    txt(&p, pos2(rect.right() - 6.0, rect.center().y + 11.0), Align2::RIGHT_CENTER, "مفيدة لتسريع حلقات البودكاست والدروس", 12.5, MUTED, col_w - 280.0);
                    let mut lx = rect.left();
                    for sp in [1.0_f32, 1.25, 1.5] {
                        let lbl = format!("{}x", sp);
                        let w = pill_w(&p, &lbl);
                        let active = (self.audio.speed - sp).abs() < 0.05;
                        let (r, _) = pill_abs(ui, lx + w, rect.center().y, &lbl, active, false);
                        if r.clicked() {
                            self.audio.set_speed(sp);
                        }
                        lx += w + 8.0;
                    }
                }

                // 6-Band Real-Time Equalizer
                if flat_toggle(ui, "المُعادل الصوتي (Equalizer)", "ضبط ترددات الصوت لحظياً مع أوضاع جاهزة للتلاوة والبودكاست", &mut self.settings.eq_enabled) {
                    self.audio.eq_enabled.store(self.settings.eq_enabled, Ordering::SeqCst);
                    save_settings(&self.settings);
                }
                if self.settings.eq_enabled {
                    ui.add_space(6.0);
                    let (eq_card, _) = ui.allocate_exact_size(vec2(col_w, 250.0), Sense::hover());
                    let ep = ui.painter().clone();
                    ep.rect_filled(eq_card, 16.0, CARD);
                    ep.rect_stroke(eq_card, 16.0, Stroke::new(1.0_f32, Color32::from_white_alpha(14)));

                    // Preset pills row at top of EQ card
                    let presets: &[(&str, [f32; 6])] = &[
                        ("متوازن", [0.0, 0.0, 0.0, 0.0, 0.0, 0.0]),
                        ("وضوح التلاوة", [-2.0, 0.0, 1.5, 2.5, 4.0, 1.5]),
                        ("تلاوة دافئة", [3.0, 2.5, 1.0, 0.0, -1.0, -2.0]),
                        ("تخفيف الباس", [-5.0, -3.5, -1.0, 0.5, 1.5, 0.5]),
                    ];
                    let mut px = eq_card.right() - 16.0;
                    let py = eq_card.top() + 28.0;
                    for (name, vals) in presets {
                        let is_match = (0..6).all(|i| (self.settings.eq_gains[i] - vals[i]).abs() < 0.4);
                        let (pr, left) = pill_abs(ui, px, py, name, is_match, false);
                        if pr.clicked() {
                            self.settings.eq_gains = *vals;
                            self.audio.set_eq_gains(*vals);
                            save_settings(&self.settings);
                        }
                        px = left - 8.0;
                    }
                    let (rst, _) = pill_abs(ui, eq_card.left() + 112.0, py, "إعادة ضبط", false, false);
                    if rst.clicked() {
                        self.settings.eq_gains = [0.0; 6];
                        self.audio.set_eq_gains([0.0; 6]);
                        save_settings(&self.settings);
                    }

                    // Interactive 6-band EQ graph
                    let graph = Rect::from_min_max(
                        pos2(eq_card.left() + 60.0, eq_card.top() + 68.0),
                        pos2(eq_card.right() - 32.0, eq_card.bottom() - 42.0),
                    );
                    let mid_y = graph.center().y;
                    ep.line_segment([pos2(graph.left(), mid_y), pos2(graph.right(), mid_y)], Stroke::new(1.0_f32, Color32::from_white_alpha(26)));
                    txt(&ep, pos2(eq_card.left() + 50.0, graph.top() + 4.0), Align2::RIGHT_CENTER, "+12dB", 11.0, MUTED, 46.0);
                    txt(&ep, pos2(eq_card.left() + 50.0, graph.bottom() - 4.0), Align2::RIGHT_CENTER, "-12dB", 11.0, MUTED, 46.0);

                    let labels = ["60Hz", "150Hz", "400Hz", "1kHz", "2.4kHz", "15kHz"];
                    let mut pts = [Pos2::ZERO; 6];
                    let mut changed = false;
                    for i in 0..6 {
                        let x = graph.left() + graph.width() * (i as f32 / 5.0);
                        ep.line_segment([pos2(x, graph.top()), pos2(x, graph.bottom())], Stroke::new(1.0_f32, Color32::from_white_alpha(14)));
                        txt(&ep, pos2(x, eq_card.bottom() - 18.0), Align2::CENTER_CENTER, labels[i], 11.5, MUTED, 56.0);

                        let col_r = Rect::from_min_max(pos2(x - 26.0, graph.top() - 8.0), pos2(x + 26.0, graph.bottom() + 8.0));
                        let drag = ui.interact(col_r, ui.id().with(("eq_b", i)), Sense::click_and_drag()).on_hover_cursor(CursorIcon::ResizeVertical);
                        if drag.dragged() || drag.clicked() {
                            if let Some(pos) = drag.interact_pointer_pos() {
                                let frac = ((pos.y - graph.top()) / graph.height()).clamp(0.0, 1.0);
                                let db = (1.0 - frac * 2.0) * 12.0;
                                self.settings.eq_gains[i] = (db * 2.0).round() / 2.0;
                                self.audio.set_eq_gains(self.settings.eq_gains);
                                changed = true;
                            }
                        }
                        let norm = (self.settings.eq_gains[i] / 12.0).clamp(-1.0, 1.0);
                        let y = mid_y - norm * (graph.height() * 0.5);
                        pts[i] = pos2(x, y);
                    }
                    if changed {
                        save_settings(&self.settings);
                    }

                    // Gradient fill under EQ curve
                    let mut mesh = Mesh::default();
                    for i in 0..5 {
                        let (a, b) = (pts[i], pts[i + 1]);
                        let base = mesh.vertices.len() as u32;
                        mesh.colored_vertex(a, GOLD.gamma_multiply(0.32));
                        mesh.colored_vertex(b, GOLD.gamma_multiply(0.32));
                        mesh.colored_vertex(pos2(b.x, graph.bottom()), GOLD.gamma_multiply(0.02));
                        mesh.colored_vertex(pos2(a.x, graph.bottom()), GOLD.gamma_multiply(0.02));
                        mesh.add_triangle(base, base + 1, base + 2);
                        mesh.add_triangle(base, base + 2, base + 3);
                    }
                    ep.add(Shape::mesh(mesh));
                    ep.add(Shape::line(pts.to_vec(), Stroke::new(2.5_f32, GOLD_HI)));
                    for pt in pts {
                        ep.circle_filled(pt, 5.5, Color32::WHITE);
                        ep.circle_stroke(pt, 5.5, Stroke::new(1.5_f32, GOLD));
                    }
                    ui.add_space(6.0);
                }

                section_hdr(ui, "العرض والمصحف", true);
                if flat_toggle(ui, "إظهار شريط «يُشغَّل الآن» الجانبي", "عرض غلاف السورة وكارت الآيات المباشر بجانب المحتوى", &mut self.settings.show_now_panel) {
                    self.now_panel_override = None;
                    save_settings(&self.settings);
                }
                #[cfg(windows)]
                if flat_toggle(ui, "الإغلاق إلى جوار الساعة", "زر × يخفي النافذة ويترك التشغيل مستمرًا. للخروج النهائي اضغط يمينًا على أيقونة البرنامج.", &mut self.settings.close_to_tray) {
                    save_settings(&self.settings);
                }

                // Mushaf font size row
                {
                    let (rect, _) = ui.allocate_exact_size(vec2(col_w, 54.0), Sense::hover());
                    let p = ui.painter().clone();
                    txt(&p, pos2(rect.right() - 6.0, rect.center().y - 10.0), Align2::RIGHT_CENTER, "حجم خط المصحف", 14.5, TEXT, col_w - 280.0);
                    txt(&p, pos2(rect.right() - 6.0, rect.center().y + 11.0), Align2::RIGHT_CENTER, "التحكم في حجم الخط العثماني في شاشة الآيات", 12.5, MUTED, col_w - 280.0);
                    let mut lx = rect.left();
                    for (lbl, sz) in [("عادي", 26.0_f32), ("متوسط", 32.0), ("كبير", 38.0)] {
                        let w = pill_w(&p, lbl);
                        let active = (self.settings.mushaf_size - sz).abs() < 1.0;
                        let (r, _) = pill_abs(ui, lx + w, rect.center().y, lbl, active, false);
                        if r.clicked() {
                            self.settings.mushaf_size = sz;
                            save_settings(&self.settings);
                        }
                        lx += w + 8.0;
                    }
                }

                // Zoom Level dot stepper
                {
                    let (rect, _) = ui.allocate_exact_size(vec2(col_w, 92.0), Sense::hover());
                    let p = ui.painter().clone();
                    txt(&p, pos2(rect.right() - 6.0, rect.top() + 14.0), Align2::RIGHT_CENTER, "مستوى تكبير الواجهة (Zoom)", 14.5, TEXT, col_w - 130.0);
                    txt(&p, pos2(rect.right() - 6.0, rect.top() + 34.0), Align2::RIGHT_CENTER, "يمكنك أيضاً التكبير والتصغير بالاختصار Ctrl + و Ctrl -", 12.0, MUTED, col_w - 130.0);
                    let rw = pill_w(&p, "إعادة ضبط");
                    let (zrst, _) = pill_abs(ui, rect.left() + rw, rect.top() + 24.0, "إعادة ضبط", false, false);
                    if zrst.clicked() {
                        self.settings.zoom = 1.0;
                        save_settings(&self.settings);
                    }
                    let stops: &[(f32, &str)] = &[(0.85, "85%"), (0.95, "95%"), (1.0, "100%"), (1.10, "110%"), (1.20, "120%")];
                    let sy = rect.bottom() - 28.0;
                    let x0 = rect.left() + 44.0;
                    let x1 = rect.right() - 44.0;
                    p.line_segment([pos2(x0, sy), pos2(x1, sy)], Stroke::new(1.5_f32, Color32::from_white_alpha(28)));
                    for (i, (zf, lbl)) in stops.iter().enumerate() {
                        let x = x0 + (x1 - x0) * (i as f32 / (stops.len() - 1) as f32);
                        let active = (self.settings.zoom - *zf).abs() < 0.03;
                        let dot_r = Rect::from_center_size(pos2(x, sy), Vec2::splat(26.0));
                        let dr = click(ui, dot_r, ("zm", i));
                        let dt = hov(ui, &dr);
                        if active {
                            p.circle_filled(pos2(x, sy), 7.0, GOLD);
                            p.circle_filled(pos2(x, sy), 3.0, Color32::WHITE);
                        } else {
                            p.circle_filled(pos2(x, sy), 5.0 + dt, SURFACE);
                            p.circle_stroke(pos2(x, sy), 5.0 + dt, Stroke::new(1.5_f32, mix(MUTED, TEXT, dt)));
                        }
                        txt(&p, pos2(x, sy + 18.0), Align2::CENTER_CENTER, lbl, 11.5, if active { TEXT } else { MUTED }, 48.0);
                        if dr.clicked() {
                            self.settings.zoom = *zf;
                            save_settings(&self.settings);
                        }
                    }
                }

                section_hdr(ui, "مؤقت النوم", true);
                {
                    let (trect, _) = ui.allocate_exact_size(vec2(col_w, 56.0), Sense::hover());
                    let tp = ui.painter().clone();
                    let t_sub = if let Some(u) = self.sleep_until {
                        let rem = u.saturating_duration_since(std::time::Instant::now()).as_secs();
                        format!("الإيقاف التلقائي بعد {:02}:{:02}", rem / 60, rem % 60)
                    } else {
                        "إيقاف التلاوة تلقائياً بعد وقت محدد".to_string()
                    };
                    txt(&tp, pos2(trect.right() - 6.0, trect.center().y - 10.0), Align2::RIGHT_CENTER, "إيقاف مؤقت التلاوة", 14.5, TEXT, col_w - 330.0);
                    txt(&tp, pos2(trect.right() - 6.0, trect.center().y + 11.0), Align2::RIGHT_CENTER, &t_sub, 12.5, if self.sleep_until.is_some() { GOLD_HI } else { MUTED }, col_w - 330.0);
                    let mut lx = trect.left();
                    for (lbl, mins) in [("إيقاف", 0u64), ("15 د", 15), ("30 د", 30), ("60 د", 60)] {
                        let w = pill_w(&tp, lbl);
                        let (r, _) = pill_abs(ui, lx + w, trect.center().y, lbl, mins > 0 && self.sleep_until.is_some(), false);
                        if r.clicked() {
                            self.sleep_until = if mins == 0 { None } else { Some(std::time::Instant::now() + std::time::Duration::from_secs(mins * 60)) };
                        }
                        lx += w + 8.0;
                    }
                }

                section_hdr(ui, "التكامل", true);
                if flat_toggle(ui, "إظهار التلاوة على Discord", "يعرض اسم السورة والقارئ الحالي في بروفايلك على Discord", &mut self.settings.discord_rpc) {
                    save_settings(&self.settings);
                    self.sync_discord();
                }

                section_hdr(ui, "التخزين والنسخ الاحتياطي", true);
                {
                    let dl_sz = format_size_mb(offline_audio_bytes());
                    let (r1, _) = ui.allocate_exact_size(vec2(col_w, 54.0), Sense::hover());
                    let p1 = ui.painter().clone();
                    txt(&p1, pos2(r1.right() - 6.0, r1.center().y - 10.0), Align2::RIGHT_CENTER, &format!("التحميلات الأوفلاين: {}", dl_sz), 14.5, TEXT, col_w - 190.0);
                    txt(&p1, pos2(r1.right() - 6.0, r1.center().y + 11.0), Align2::RIGHT_CENTER, "السور وحلقات البودكاست المحفوظة للاستماع بدون إنترنت", 12.5, MUTED, col_w - 190.0);
                    let dw = pill_w(&p1, "حذف التحميلات");
                    let (dbtn, _) = pill_abs(ui, r1.left() + dw, r1.center().y, "حذف التحميلات", false, false);
                    if dbtn.clicked() {
                        self.downloads.clear();
                        self.settings.downloads.clear();
                        save_settings(&self.settings);
                    }

                    let c_sz = format_size_mb(temp_cache_bytes());
                    let (r2, _) = ui.allocate_exact_size(vec2(col_w, 54.0), Sense::hover());
                    let p2 = ui.painter().clone();
                    txt(&p2, pos2(r2.right() - 6.0, r2.center().y - 10.0), Align2::RIGHT_CENTER, &format!("الذاكرة المؤقتة (Cache): {}", c_sz), 14.5, TEXT, col_w - 190.0);
                    txt(&p2, pos2(r2.right() - 6.0, r2.center().y + 11.0), Align2::RIGHT_CENTER, &format!("{} محفوظة لتسريع فتح الصفحات", ar_count(self.images.cached_count(), "صورة واحدة", "صورتان", "صور", "صورة")), 12.5, MUTED, col_w - 190.0);
                    let cw = pill_w(&p2, "مسح الكاش");
                    let (cbtn, _) = pill_abs(ui, r2.left() + cw, r2.center().y, "مسح الكاش", false, false);
                    if cbtn.clicked() {
                        self.images.clear_cache();
                    }

                    let root_str = cache_root().to_string_lossy().to_string();
                    let (r3, _) = ui.allocate_exact_size(vec2(col_w, 54.0), Sense::hover());
                    let p3 = ui.painter().clone();
                    txt(&p3, pos2(r3.right() - 6.0, r3.center().y - 10.0), Align2::RIGHT_CENTER, "مجلد التخزين المحلي", 14.5, TEXT, col_w - 170.0);
                    txt(&p3, pos2(r3.right() - 6.0, r3.center().y + 11.0), Align2::RIGHT_CENTER, &root_str, 12.0, MUTED, col_w - 170.0);
                    let ow = pill_w(&p3, "فتح المجلد");
                    let (obtn, _) = pill_abs(ui, r3.left() + ow, r3.center().y, "فتح المجلد", false, false);
                    if obtn.clicked() {
                        let _ = std::process::Command::new("explorer").arg(cache_root()).spawn();
                    }

                    // JSON Backup row
                    let (brect, _) = ui.allocate_exact_size(vec2(col_w, 58.0), Sense::hover());
                    let bp = ui.painter().clone();
                    txt(&bp, pos2(brect.right() - 6.0, brect.center().y - 10.0), Align2::RIGHT_CENTER, "النسخ الاحتياطي والمزامنة (JSON)", 14.5, TEXT, col_w - 290.0);
                    let bsub = match &self.backup_msg {
                        Some((m, _)) => m.as_str(),
                        None => "تصدير أو استيراد المفضلة وتقدم الاستماع في ملف AD-Quran-Backup.json",
                    };
                    let bcol = match &self.backup_msg {
                        Some((_, true)) => GOLD_HI,
                        Some((_, false)) => ROSE,
                        None => MUTED,
                    };
                    txt(&bp, pos2(brect.right() - 6.0, brect.center().y + 11.0), Align2::RIGHT_CENTER, bsub, 12.0, bcol, col_w - 290.0);
                    let ew = pill_w(&bp, "تصدير نسخة");
                    let (ebtn, _) = pill_abs(ui, brect.left() + ew, brect.center().y, "تصدير نسخة", true, false);
                    if ebtn.clicked() {
                        self.save_current_progress(true);
                        let bundle = BackupBundle {
                            settings: self.settings.clone(),
                            liked: self.liked.clone(),
                            liked_eps: self.liked_eps.clone(),
                            progress: self.progress.clone(),
                        };
                        self.backup_msg = match export_backup(&bundle) {
                            Ok(_) => Some(("تم حفظ النسخة الاحتياطية على سطح المكتب (AD-Quran-Backup.json)".to_string(), true)),
                            Err(e) => Some((format!("فشل التصدير: {}", e), false)),
                        };
                    }
                    let iw = pill_w(&bp, "استيراد نسخة");
                    let (ibtn, _) = pill_abs(ui, brect.left() + ew + 8.0 + iw, brect.center().y, "استيراد نسخة", false, false);
                    if ibtn.clicked() {
                        self.backup_msg = match import_backup() {
                            Ok((b, _)) => {
                                self.settings = b.settings;
                                self.prayer_city_buf.clone_from(&self.settings.prayer_city);
                                self.prayer_country_buf.clone_from(&self.settings.prayer_country);
                                self.prayer_location_request = None;
                                self.prayer_location_error = None;
                                self.adhan_banner = None;
                                self.prayer.sync(&self.settings, false);
                                self.liked = b.liked;
                                self.liked_eps = b.liked_eps;
                                self.progress = b.progress;
                                if self.audio.has_sink() || self.audio.is_loading() {
                                    self.settings.last_playback = self.track.as_ref().map(|track| LastPlayback {
                                        track: track.saved(), duration_secs: self.audio.total_secs(),
                                    });
                                } else {
                                    self.track = Track::restore(&self.settings, &self.progress);
                                    self.active_rec = self.settings.last_rec_idx.min(RECITERS.len().saturating_sub(1));
                                    self.scrub = None;
                                }
                                self.audio.enhance.store(self.settings.enhance, Ordering::SeqCst);
                                self.audio.mono.store(self.settings.mono, Ordering::SeqCst);
                                self.audio.eq_enabled.store(self.settings.eq_enabled, Ordering::SeqCst);
                                self.audio.set_eq_gains(self.settings.eq_gains);
                                save_settings(&self.settings);
                                save_liked(&self.liked);
                                save_liked_episodes(&self.liked_eps);
                                save_progress(&self.progress);
                                Some(("تم استيراد المفضلة وتقدم الاستماع بنجاح!".to_string(), true))
                            }
                            Err(e) => Some((e, false)),
                        };
                    }
                }

                section_hdr(ui, "الخصوصية والأمان وعن التطبيق", true);
                {
                    let (prect, _) = ui.allocate_exact_size(vec2(col_w, 58.0), Sense::hover());
                    let pp = ui.painter().clone();
                    txt(&pp, pos2(prect.right() - 6.0, prect.center().y - 10.0), Align2::RIGHT_CENTER, &format!("AD Quran v{} — شفافية كاملة ومفتوح المصدر", env!("CARGO_PKG_VERSION")), 14.5, TEXT, col_w - 170.0);
                    txt(&pp, pos2(prect.right() - 6.0, prect.center().y + 11.0), Align2::RIGHT_CENTER, "تفاصيل الخصوصية، أمان التحديثات، والتواصل مع المطور داخل التطبيق", 12.5, MUTED, col_w - 170.0);
                    let pw = pill_w(&pp, "عرض التفاصيل");
                    let (pbtn, _) = pill_abs(ui, prect.left() + pw, prect.center().y, "عرض التفاصيل", false, false);
                    if pbtn.clicked() {
                        self.view = View::Privacy;
                    }
                }

                ui.add_space(24.0);
            });
        });
    }
}
