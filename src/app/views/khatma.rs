use crate::app::*;

use khatma::{ayah_at, Khatma, Plan, Portion, Setup, TOTAL_AYAHS};
use streak::streak_label;

const KHATMA_COLUMN_WIDTH: f32 = 1120.0;
const KHATMA_ACCENT: Color32 = Color32::from_rgb(139, 216, 186);

enum KhatmaAction {
    Choose(u32),
    Start(u32),
    Continue,
    CompleteToday,
    OpenSetup(Setup),
    NewKhatma,
}

/// Plan presets: label and number of days.
const PRESETS: [(&str, u32); 5] = [
    ("شهر", 30),
    ("١٥ يوم", 15),
    ("شهرين", 60),
    ("٤ شهور", 120),
    ("أسبوع", 7),
];

fn place_label(read: usize) -> String {
    let (surah, ayah) = ayah_at(read);
    format!(
        "سورة {} · آية {}",
        SURAHS[surah - 1],
        mushaf::to_arabic_digits(ayah)
    )
}

fn portion_label(portion: Portion) -> (String, String) {
    (
        place_label(portion.from),
        place_label(portion.to.saturating_sub(1).max(portion.from)),
    )
}

fn percent_label(fraction: f32) -> String {
    let percent = (fraction * 100.0).clamp(0.0, 100.0);
    let rounded = if percent > 0.0 && percent < 1.0 {
        1
    } else {
        percent.floor() as usize
    };
    format!("{}٪", mushaf::to_arabic_digits(rounded))
}

fn card<R>(ui: &mut egui::Ui, accent: Color32, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::Frame::none()
        .fill(CARD)
        .rounding(Rounding::same(18.0))
        .stroke(Stroke::new(1.0_f32, mix(BORDER, accent, 0.25)))
        .inner_margin(Margin::same(20.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

fn line(ui: &mut egui::Ui, text: &str, size: f32, color: Color32) {
    prayer_view::rtl_row(ui, |ui| {
        ui.label(egui::RichText::new(a(text)).size(size).color(color));
    });
}

fn progress_bar(ui: &mut egui::Ui, fraction: f32, accent: Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 8.0), Sense::hover());
    let painter = ui.painter();
    painter.rect_filled(rect, 4.0, CARD_HI);
    let width = rect.width() * fraction.clamp(0.0, 1.0);
    if width > 0.5 {
        // Right-to-left fill to match the Arabic reading direction.
        let filled = Rect::from_min_max(pos2(rect.right() - width.max(8.0), rect.top()), rect.max);
        painter.rect_filled(filled, 4.0, accent);
    }
}

fn primary_button(ui: &mut egui::Ui, label: &str) -> bool {
    ui.add(
        egui::Button::new(
            egui::RichText::new(a(label))
                .color(Color32::WHITE)
                .size(15.0),
        )
        .fill(GOLD)
        .rounding(16.0)
        .min_size(vec2(130.0, 34.0)),
    )
    .clicked()
}

fn secondary_button(ui: &mut egui::Ui, label: &str) -> bool {
    ui.add(
        egui::Button::new(a(label))
            .rounding(15.0)
            .min_size(vec2(0.0, 32.0)),
    )
    .clicked()
}

fn stats(ui: &mut egui::Ui, items: &[(String, &str, Color32)]) {
    let rects = grid_rects(ui, items.len(), 160.0, 12.0, items.len(), |_| 74.0);
    for (rect, (value, label, color)) in rects.iter().zip(items).rev() {
        let painter = ui.painter();
        painter.rect_filled(*rect, 14.0, CARD_HI);
        txt(
            painter,
            pos2(rect.right() - 16.0, rect.center().y - 11.0),
            Align2::RIGHT_CENTER,
            value,
            20.0,
            *color,
            rect.width() - 24.0,
        );
        txt(
            painter,
            pos2(rect.right() - 16.0, rect.center().y + 15.0),
            Align2::RIGHT_CENTER,
            label,
            12.5,
            MUTED,
            rect.width() - 24.0,
        );
    }
}

fn setup_card(ui: &mut egui::Ui, custom_days: &mut u32, can_cancel: bool) -> Option<KhatmaAction> {
    let mut action = None;
    card(ui, GOLD, |ui| {
        line(ui, "اختار خطة الختمة", 20.0, TEXT);
        ui.add_space(4.0);
        line(
            ui,
            "هنقسّم لك القرآن على الأيام، ولو فاتك يوم الورد بيتوزّع تلقائيًا على الأيام الباقية.",
            13.0,
            MUTED,
        );
        ui.add_space(14.0);
        prayer_view::rtl_row(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
            for (label, days) in PRESETS {
                if chip(ui, label, false).clicked() {
                    action = Some(KhatmaAction::Choose(days));
                }
            }
        });
        ui.add_space(14.0);
        prayer_view::rtl_row(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            ui.label(egui::RichText::new(a("أو عدد أيام مخصص:")).color(MUTED));
            ui.add(
                egui::DragValue::new(custom_days)
                    .range(1..=730)
                    .suffix(a(" يوم ")),
            );
            let ayahs = TOTAL_AYAHS.div_ceil((*custom_days).max(1) as usize);
            ui.label(
                egui::RichText::new(a(&format!(
                    "حوالي {} آية يوميًا",
                    mushaf::to_arabic_digits(ayahs)
                )))
                .size(12.5)
                .color(MUTED),
            );
            if primary_button(ui, "ابدأ الختمة") {
                action = Some(KhatmaAction::Choose(*custom_days));
            }
            if can_cancel && secondary_button(ui, "إلغاء") {
                action = Some(KhatmaAction::OpenSetup(Setup::Closed));
            }
        });
    });
    action
}

fn restart_card(ui: &mut egui::Ui, days: u32) -> Option<KhatmaAction> {
    card(ui, GOLD, |ui| {
        line(ui, "ابدأ خطة جديدة؟", 20.0, TEXT);
        line(
            ui,
            "الخطة الجديدة هتبدأ من أول المصحف وتستبدل تقدّم الخطة الحالية.",
            14.0,
            MUTED,
        );
        ui.add_space(12.0);
        prayer_view::rtl_row(ui, |ui| {
            if primary_button(ui, "ابدأ من الأول") {
                Some(KhatmaAction::Start(days))
            } else if secondary_button(ui, "ارجع للاختيارات") {
                Some(KhatmaAction::OpenSetup(Setup::Choosing))
            } else {
                None
            }
        })
        .inner
    })
}

fn plan_card(ui: &mut egui::Ui, plan: &Plan, today: chrono::NaiveDate) -> Option<KhatmaAction> {
    let mut action = None;
    let portion = plan.portion(today);
    let done = plan.wird_done(today);
    let accent = if done { KHATMA_ACCENT } else { GOLD_HI };
    card(ui, accent, |ui| {
        let headline = if done {
            "ورد النهارده خلص، ربنا يتقبّل"
        } else {
            "ورد النهارده"
        };
        line(ui, headline, 20.0, if done { KHATMA_ACCENT } else { TEXT });
        ui.add_space(8.0);
        let (from, to) = portion_label(portion);
        line(ui, &format!("من {from}"), 15.0, TEXT);
        line(ui, &format!("إلى {to}"), 15.0, TEXT);
        ui.add_space(10.0);
        let span = (portion.to - portion.from).max(1);
        let today_read = plan.read.saturating_sub(portion.from).min(span);
        progress_bar(ui, today_read as f32 / span as f32, accent);
        ui.add_space(6.0);
        line(
            ui,
            &format!(
                "قرأت {} من {} آية النهارده",
                mushaf::to_arabic_digits(today_read),
                mushaf::to_arabic_digits(span)
            ),
            12.5,
            MUTED,
        );
        ui.add_space(14.0);
        prayer_view::rtl_row(ui, |ui| {
            ui.spacing_mut().item_spacing.x = 10.0;
            let label = if done {
                "كمّل قراءة"
            } else {
                "اكمل وردك"
            };
            if primary_button(ui, label) {
                action = Some(KhatmaAction::Continue);
            }
            if !done && secondary_button(ui, "قرأته من مصحف تاني") {
                action = Some(KhatmaAction::CompleteToday);
            }
        });
    });
    ui.add_space(14.0);

    let streak = plan.wird_days.streak(today);
    stats(
        ui,
        &[
            (percent_label(plan.percent()), "من الختمة", GOLD_HI),
            (
                format!(
                    "{} من {}",
                    mushaf::to_arabic_digits(plan.day_number(today).min(plan.days) as usize),
                    mushaf::to_arabic_digits(plan.days as usize)
                ),
                "اليوم من الخطة",
                TEXT,
            ),
            (
                mushaf::to_arabic_digits(plan.days_left(today) as usize),
                "يوم متبقي",
                TEXT,
            ),
            (
                streak_label(streak),
                "سلسلة الورد",
                if streak > 0 { KHATMA_ACCENT } else { MUTED },
            ),
        ],
    );
    ui.add_space(14.0);
    card(ui, GOLD, |ui| {
        line(ui, "تقدّم الختمة", 15.0, TEXT);
        ui.add_space(8.0);
        progress_bar(ui, plan.percent(), GOLD);
        ui.add_space(8.0);
        line(
            ui,
            &format!("الآية التالية · {}", place_label(plan.read)),
            13.0,
            MUTED,
        );
        ui.add_space(4.0);
        line(
            ui,
            "التقدّم بيتحسب لما تحفظ موضعك في المصحف بالضغط على الآية.",
            12.5,
            MUTED,
        );
        ui.add_space(10.0);
        prayer_view::rtl_row(ui, |ui| {
            if secondary_button(ui, "تغيير الخطة") {
                action = Some(KhatmaAction::OpenSetup(Setup::Choosing));
            }
        });
    });
    action
}

fn finished_card(ui: &mut egui::Ui, plan: &Plan, completed: u32) -> Option<KhatmaAction> {
    let mut action = None;
    card(ui, KHATMA_ACCENT, |ui| {
        ui.vertical_centered(|ui| {
            ui.label(
                egui::RichText::new(a("مبروك! ختمت القرآن"))
                    .size(26.0)
                    .color(KHATMA_ACCENT),
            );
            ui.add_space(6.0);
            ui.label(
                egui::RichText::new(a("اللهم ارحمني بالقرآن واجعله لي إمامًا ونورًا وهدى ورحمة"))
                    .size(15.0)
                    .color(TEXT),
            );
            ui.add_space(6.0);
            let summary = format!(
                "خلصت خطة {} يوم · عدد ختماتك: {}",
                mushaf::to_arabic_digits(plan.days as usize),
                mushaf::to_arabic_digits(completed as usize)
            );
            ui.label(egui::RichText::new(a(&summary)).size(13.0).color(MUTED));
            ui.add_space(14.0);
            if primary_button(ui, "ابدأ ختمة جديدة") {
                action = Some(KhatmaAction::NewKhatma);
            }
        });
    });
    action
}

impl AdQuranApp {
    pub(in crate::app) fn ui_khatma(&mut self, ui: &mut egui::Ui) {
        let today = Khatma::today();
        if let Some(plan) = self.khatma.state.plan.as_mut() {
            plan.roll_to(today);
        }
        let available = ui.available_rect_before_wrap();
        let inset = (available.width() - KHATMA_COLUMN_WIDTH).max(0.0) * 0.5;
        let action = ui
            .allocate_new_ui(
                egui::UiBuilder::new()
                    .max_rect(available.shrink2(vec2(inset, 0.0)))
                    .layout(Layout::top_down(Align::Min)),
                |ui| {
                    let completed = self.khatma.state.completed;
                    let subtitle = if completed > 0 {
                        format!(
                            "عدد ختماتك: {}",
                            mushaf::to_arabic_digits(completed as usize)
                        )
                    } else {
                        "خطة يومية لختم القرآن مع متابعة وردك".to_owned()
                    };
                    self.title_row(ui, "ختمتي", &subtitle);
                    let khatma = &mut self.khatma;
                    if khatma.save_failed {
                        prayer_view::rtl_row(ui, |ui| {
                            ui.label(egui::RichText::new(a("تعذّر حفظ تقدّم الختمة")).color(ROSE));
                            if secondary_button(ui, "أعد المحاولة") {
                                khatma.save();
                            }
                        });
                        ui.add_space(8.0);
                    }
                    match (&khatma.state.plan, &khatma.setup) {
                        (Some(plan), _) if plan.finished.is_some() => {
                            finished_card(ui, plan, completed)
                        }
                        (Some(plan), Setup::Closed) => plan_card(ui, plan, today),
                        (Some(_), Setup::ConfirmRestart(days)) => restart_card(ui, *days),
                        (plan, _) => setup_card(ui, &mut khatma.custom_days, plan.is_some()),
                    }
                },
            )
            .inner;
        match action {
            Some(KhatmaAction::Choose(days)) if self.khatma.state.plan.is_some() => {
                self.khatma.setup = Setup::ConfirmRestart(days);
            }
            Some(KhatmaAction::Start(days) | KhatmaAction::Choose(days)) => {
                self.khatma.start(days);
                self.khatma.setup = Setup::Closed;
                self.pending_khatma_mark = None;
            }
            Some(KhatmaAction::Continue) => self.continue_khatma(),
            Some(KhatmaAction::CompleteToday) => self.khatma.complete_today(),
            Some(KhatmaAction::OpenSetup(setup)) => self.khatma.setup = setup,
            Some(KhatmaAction::NewKhatma) => {
                self.khatma.state.plan = None;
                self.khatma.setup = Setup::Closed;
                self.khatma.save();
            }
            None => {}
        }
    }

    /// Opens the Mushaf at the next unread ayah of the khatma.
    pub(in crate::app) fn continue_khatma(&mut self) {
        let Some(plan) = &self.khatma.state.plan else {
            self.navigate(View::Khatma);
            return;
        };
        let (surah, ayah) = plan.next_ayah();
        self.search.clear();
        self.reading_surah = surah;
        self.reading_jump = Some(ayah);
        self.pending_khatma_mark = None;
        self.view = View::Reading;
    }

    /// Compact khatma strip for the home page.
    pub(in crate::app) fn home_khatma_strip(&mut self, ui: &mut egui::Ui) {
        let today = Khatma::today();
        let (title, detail, done) = match &self.khatma.state.plan {
            Some(plan) if plan.finished.is_some() => (
                "ختمتي · مبروك الختمة!".to_owned(),
                "ابدأ ختمة جديدة".to_owned(),
                true,
            ),
            Some(plan) => {
                let portion = plan.portion(today);
                let done = plan.wird_done(today);
                let detail = if done {
                    format!(
                        "ورد النهارده خلص · {} من الختمة",
                        percent_label(plan.percent())
                    )
                } else {
                    format!(
                        "ورد النهارده من {}",
                        place_label(portion.from.max(plan.read))
                    )
                };
                (
                    format!("ختمتي · {}", percent_label(plan.percent())),
                    detail,
                    done,
                )
            }
            None => (
                "ختمتي".to_owned(),
                "اعمل خطة لختم القرآن وتابع وردك اليومي".to_owned(),
                false,
            ),
        };
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 64.0), Sense::hover());
        let response = click(ui, rect, "home_khatma");
        response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, &title));
        let t = hov(ui, &response);
        let painter = ui.painter().clone();
        let accent = if done { KHATMA_ACCENT } else { GOLD_HI };
        painter.rect_filled(rect, 16.0, mix(CARD, CARD_HI, t));
        painter.rect_stroke(rect, 16.0, Stroke::new(1.0_f32, mix(BORDER, accent, 0.25)));
        let icon = Rect::from_center_size(rect.right_center() - vec2(34.0, 0.0), Vec2::splat(40.0));
        painter.rect_filled(icon, 12.0, mix(CARD_HI, accent, 0.18));
        // Open-book glyph.
        let c = icon.center();
        let stroke = Stroke::new(1.5_f32, accent);
        painter.add(Shape::closed_line(
            vec![
                c + vec2(0.0, -6.0),
                c + vec2(-9.0, -8.0),
                c + vec2(-9.0, 7.0),
                c + vec2(0.0, 9.0),
            ],
            stroke,
        ));
        painter.add(Shape::closed_line(
            vec![
                c + vec2(0.0, -6.0),
                c + vec2(9.0, -8.0),
                c + vec2(9.0, 7.0),
                c + vec2(0.0, 9.0),
            ],
            stroke,
        ));
        let text_right = icon.left() - 14.0;
        txt(
            &painter,
            pos2(text_right, rect.center().y - 10.0),
            Align2::RIGHT_CENTER,
            &title,
            15.5,
            TEXT,
            rect.width() - 220.0,
        );
        txt(
            &painter,
            pos2(text_right, rect.center().y + 12.0),
            Align2::RIGHT_CENTER,
            &detail,
            12.5,
            MUTED,
            rect.width() - 220.0,
        );
        let has_wird = self
            .khatma
            .state
            .plan
            .as_ref()
            .is_some_and(|plan| plan.finished.is_none());
        let cta = match (has_wird, done) {
            (true, false) => "اكمل وردك",
            (true, true) => "كمّل قراءة",
            _ => "افتح ختمتي",
        };
        let (button, _) = pill_abs(
            ui,
            rect.left() + 18.0 + pill_w(&painter, cta),
            rect.center().y,
            cta,
            true,
            false,
        );
        button.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, cta));
        if button.clicked() {
            if has_wird {
                self.continue_khatma();
            } else {
                self.navigate(View::Khatma);
            }
        } else if response.clicked() {
            self.navigate(View::Khatma);
        }
    }
}
