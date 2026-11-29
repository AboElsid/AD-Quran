use super::*;

impl eframe::App for AdQuranApp {
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.save_current_progress(true);
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if let Some(Track::PodcastEp { pod_idx, .. }) = &self.track {
            self.ensure_podcast_loaded(ctx, *pod_idx);
        }
        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::Q)) {
            self.force_exit = true;
            self.save_current_progress(true);
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        if ctx.input(|input| input.viewport().close_requested()) {
            #[cfg(windows)]
            if self.settings.close_to_tray
                && !self.force_exit
                && !self.tray.as_ref().is_some_and(tray::Tray::is_exiting)
            {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                if self.tray.is_none() {
                    self.tray = tray::Tray::attach(_frame);
                }
                if !self.tray.as_ref().is_some_and(tray::Tray::hide) {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                }
            }
            self.save_current_progress(true);
        }

        // Apply saved UI zoom factor & Ctrl +/-/0 zoom shortcuts
        let desired_zoom = self.settings.zoom.clamp(0.85, 1.25);
        if (ctx.zoom_factor() - desired_zoom).abs() > 0.005 {
            ctx.set_zoom_factor(desired_zoom);
        }
        let (ctrl_plus, ctrl_minus, ctrl_zero) = ctx.input(|i| {
            let c = i.modifiers.ctrl;
            (
                c && (i.key_pressed(egui::Key::Plus) || i.key_pressed(egui::Key::Equals)),
                c && i.key_pressed(egui::Key::Minus),
                c && i.key_pressed(egui::Key::Num0),
            )
        });
        if ctrl_plus || ctrl_minus || ctrl_zero {
            self.settings.zoom = if ctrl_zero {
                1.0
            } else if ctrl_plus {
                (self.settings.zoom + 0.05).clamp(0.85, 1.25)
            } else {
                (self.settings.zoom - 0.05).clamp(0.85, 1.25)
            };
            ctx.set_zoom_factor(self.settings.zoom);
            save_settings(&self.settings);
        }

        // Sleep timer check
        if let Some(until) = self.sleep_until {
            if std::time::Instant::now() >= until {
                self.sleep_until = None;
                self.resume_after_adhan = false;
                if !self.audio.is_paused() {
                    self.audio.toggle_pause();
                    self.discord.clear();
                }
            } else {
                ctx.request_repaint_after(std::time::Duration::from_secs(1));
            }
        }

        // Keyboard shortcuts (when not typing in search box)
        if !ctx.wants_keyboard_input() {
            let (sp, left, right, up, down, mute) = ctx.input(|i| (
                i.key_pressed(egui::Key::Space),
                i.key_pressed(egui::Key::ArrowLeft),
                i.key_pressed(egui::Key::ArrowRight),
                i.key_pressed(egui::Key::ArrowUp),
                i.key_pressed(egui::Key::ArrowDown),
                i.key_pressed(egui::Key::M),
            ));
            if sp {
                self.toggle_playback();
            }
            if self.view != View::Azkar {
                if left || right {
                    let (elapsed, duration) = self.playback_position();
                    if duration > 0 {
                        let target = (elapsed + if right { 5.0 } else { -5.0 })
                            .clamp(0.0, (duration as f32 - 0.5).max(0.0));
                        self.seek_playback(target);
                    }
                }
                if up { self.audio.set_volume(self.audio.volume + 0.05); }
                if down { self.audio.set_volume(self.audio.volume - 0.05); }
            }
            if mute { self.audio.toggle_mute(); }
        }

        self.tick_prayer_alerts(_frame);

        let busy = self.track.is_some() && (self.audio.is_loading() || !self.audio.is_paused());
        if !busy {
            let delay = if self.prayer_location_request.is_some() || self.prayer.loading() || self.resume_after_adhan {
                200
            } else if self.settings.prayer_taskbar
                || matches!(self.view, View::Prayer | View::Home) || self.adhan_banner.is_some()
            {
                500
            } else {
                1000
            };
            ctx.request_repaint_after(std::time::Duration::from_millis(delay));
        }
        if busy {
            self.save_current_progress(false);
            ctx.request_repaint_after(std::time::Duration::from_millis(120));
            if self.audio.is_finished() {
                self.save_current_progress(true);
                if self.repeat {
                    if let Some(t) = self.track.clone() {
                        self.start_track(t);
                    }
                } else if self.settings.autoplay {
                    self.play_next();
                }
            }
        }

        self.top_bar(ctx);
        self.player_bar(ctx);
        self.rail(ctx);
        self.now_panel(ctx);

        // Main content
        let is_lyrics_view = self.view == View::Lyrics;
        let panel_bg = if is_lyrics_view { Color32::from_rgb(44, 22, 34) } else { SURFACE };
        egui::CentralPanel::default().frame(egui::Frame::none().fill(panel_bg).inner_margin(Margin { left: 30.0, right: 30.0, top: 10.0, bottom: 0.0 })).show(ctx, |ui| {
            let full = ctx.available_rect();
            let p = ui.painter();
            if is_lyrics_view {
                // Modern immersive full-canvas atmospheric gradient
                let (c0, c1) = (Color32::from_rgb(66, 30, 46), Color32::from_rgb(26, 13, 21));
                let mut m = Mesh::default();
                m.colored_vertex(full.left_top(), c0);
                m.colored_vertex(full.right_top(), c0);
                m.colored_vertex(full.left_bottom(), c1);
                m.colored_vertex(full.right_bottom(), c1);
                m.add_triangle(0, 1, 2);
                m.add_triangle(1, 3, 2);
                p.add(Shape::mesh(m));
            } else if let Some(pattern) = &self.pattern_tex {
                paint_geometric_pattern(p, full, pattern.id());
            }

            // Adhan live notification banner
            if let Some((pname, _)) = self.adhan_banner.clone() {
                let adhan_on = self.prayer.is_adhan_playing();
                let (arect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 50.0), Sense::hover());
                let ap = ui.painter().clone();
                ap.rect_filled(arect, 14.0, WINE.gamma_multiply(0.32));
                ap.rect_stroke(arect, 14.0, Stroke::new(1.2_f32, GOLD.gamma_multiply(0.75)));
                let msg = format!("حان الآن موعد أذان صلاة {} — {}", pname, self.prayer_location_label());
                txt(&ap, pos2(arect.right() - 18.0, arect.center().y), Align2::RIGHT_CENTER, &msg, 14.5, TEXT, (arect.width() - 220.0).max(120.0));
                let mut bx = arect.left() + 18.0;
                if adhan_on {
                    let (sbtn, _) = pill_abs(ui, bx + 110.0, arect.center().y, "إيقاف الأذان", true, false);
                    if sbtn.clicked() {
                        self.prayer.stop_adhan();
                    }
                    bx += 126.0;
                }
                let (cbtn, _) = pill_abs(ui, bx + 72.0, arect.center().y, "إغلاق", false, false);
                if cbtn.clicked() {
                    self.prayer.stop_adhan();
                    self.adhan_banner = None;
                }
                ui.add_space(8.0);
            }
            if self.view == View::Reading {
                self.ui_reading_header(ui);
            }
            let key = self.view_key();
            ui.push_id(key, |ui| {
                let reading_view = self.view == View::Reading;
                egui::ScrollArea::vertical().scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).auto_shrink([false, false]).animated(!reading_view).show_viewport(ui, |ui, viewport| {
                    let prayer_view = matches!(self.view, View::Prayer);
                    if !prayer_view {
                        ui.add_space(6.0);
                    }
                    match self.view.clone() {
                        View::Home => self.ui_home(ui),
                        View::Reciters => self.ui_reciters(ui),
                        View::Reciter(idx) => self.ui_reciter(ui, idx),
                        View::Podcasts => self.ui_podcasts(ui),
                        View::Podcast(idx) => self.ui_podcast_detail(ui, ctx, idx),
                        View::Liked => self.ui_liked(ui),
                        View::Downloads => self.ui_downloads(ui),
                        View::Reading => self.ui_reading(ui, ctx),
                        View::Khatma => self.ui_khatma(ui),
                        View::Lyrics => self.ui_lyrics(ui, ctx),
                        View::Azkar => self.azkar.show(ui, &mut self.mushaf),
                        View::Prayer => self.ui_prayer(ui, viewport.height()),
                        View::Settings => self.ui_settings(ui),
                        View::Privacy => self.ui_privacy(ui),
                        View::Search => self.ui_search(ui),
                    }
                    if !prayer_view && !reading_view {
                        ui.add_space(36.0);
                    }
                });
            });
        });

        #[cfg(windows)]
        {
            if self.settings.prayer_taskbar {
                let offset = self.settings.prayer_taskbar_offset;
                if let Some(widget) = &self.taskbar_prayer {
                    widget.set_offset(offset);
                } else {
                    self.taskbar_prayer = prayer_taskbar::PrayerTaskbar::new(self.prayer.display(), offset).ok();
                }
            } else {
                self.taskbar_prayer = None;
            }
        }
    }
}
