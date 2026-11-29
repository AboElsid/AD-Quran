mod session;
mod widgets;

use std::path::PathBuf;

use chrono::{DateTime, Local, Timelike};
use serde::{Deserialize, Serialize};

use super::*;
use crate::data::{
    Zikr, AZKAR_AFTER_PRAYER, AZKAR_BEDTIME, AZKAR_DAILY, AZKAR_EVENING, AZKAR_MORNING,
};
use session::{AzkarStreak, DailyProgress, Session};
use widgets::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Category {
    Morning,
    Evening,
    AfterPrayer,
    Bedtime,
    Daily,
}

impl Category {
    const ALL: [Self; 5] = [
        Self::Morning,
        Self::Evening,
        Self::AfterPrayer,
        Self::Bedtime,
        Self::Daily,
    ];

    fn list(self) -> &'static [Zikr] {
        match self {
            Self::Morning => AZKAR_MORNING,
            Self::Evening => AZKAR_EVENING,
            Self::AfterPrayer => AZKAR_AFTER_PRAYER,
            Self::Bedtime => AZKAR_BEDTIME,
            Self::Daily => AZKAR_DAILY,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Morning => "الصباح",
            Self::Evening => "المساء",
            Self::AfterPrayer => "بعد الصلاة",
            Self::Bedtime => "قبل النوم",
            Self::Daily => "أذكار يومية",
        }
    }

    fn accent(self) -> Color32 {
        match self {
            Self::Morning => Color32::from_rgb(246, 193, 121),
            Self::Evening => Color32::from_rgb(196, 173, 247),
            Self::AfterPrayer => Color32::from_rgb(139, 216, 186),
            Self::Bedtime => Color32::from_rgb(153, 189, 249),
            Self::Daily => Color32::from_rgb(240, 168, 178),
        }
    }
}

pub(super) struct Azkar {
    progress: DailyProgress,
    path: PathBuf,
    streak: AzkarStreak,
    streak_path: PathBuf,
    streak_dirty: bool,
    index_open: bool,
    reset_open: bool,
    save_failed: bool,
}

enum Action {
    Select(usize),
    Record,
    Undo,
}

impl Azkar {
    pub(super) fn new() -> Self {
        let path = cache_root().join("azkar_progress.json");
        let streak_path = cache_root().join("azkar_streak.json");
        let now = Local::now();
        let mut progress = DailyProgress::load(&path, now.date_naive());
        let mut streak = AzkarStreak::load(&streak_path);
        let streak_dirty = streak.sync(&progress) && streak.save(&streak_path).is_err();
        progress.roll_to(now.date_naive());
        if Category::ALL
            .iter()
            .all(|category| !progress.session(*category).started(category.list()))
        {
            select_category_for_time(&mut progress, now);
        }
        Self {
            progress,
            path,
            streak,
            streak_path,
            streak_dirty,
            index_open: false,
            reset_open: false,
            save_failed: streak_dirty,
        }
    }

    pub(super) fn home_shortcuts(&mut self, ui: &mut egui::Ui) -> bool {
        let today = Local::now().date_naive();
        let category = widgets::home_shortcuts(
            ui,
            self.streak.morning_done(today),
            self.streak.evening_done(today),
        );
        let Some(category) = category else {
            return false;
        };
        self.roll_day(Local::now());
        self.progress.category = category;
        self.reset_open = false;
        self.save();
        true
    }

    pub(super) fn show(&mut self, ui: &mut egui::Ui, renderer: &mut mushaf::MushafRenderer) {
        let new_day = self.roll_day(Local::now());
        let available = ui.available_rect_before_wrap();
        let inset = (available.width() - 1120.0).max(0.0) * 0.5;
        let changed = ui
            .allocate_new_ui(
                egui::UiBuilder::new()
                    .max_rect(available.shrink2(vec2(inset, 0.0)))
                    .layout(Layout::top_down(Align::Min)),
                |ui| self.draw(ui, renderer),
            )
            .inner;
        if changed || new_day {
            self.streak_dirty |= self.streak.sync(&self.progress);
            self.save();
            ui.ctx().request_repaint();
        }
    }

    fn roll_day(&mut self, now: DateTime<Local>) -> bool {
        if !self.progress.roll_to(now.date_naive()) {
            return false;
        }
        select_category_for_time(&mut self.progress, now);
        self.reset_open = false;
        true
    }

    fn save(&mut self) {
        if self.streak_dirty {
            self.streak_dirty = self.streak.save(&self.streak_path).is_err();
        }
        self.save_failed = self.progress.save(&self.path).is_err() || self.streak_dirty;
    }

    fn draw(&mut self, ui: &mut egui::Ui, renderer: &mut mushaf::MushafRenderer) -> bool {
        ui.spacing_mut().item_spacing.y = 0.0;
        ui.add_space(20.0);
        let category = self.progress.category;
        let completed = self.progress.session(category).completed(category.list());
        header(ui, category, completed, self.streak.streak(self.progress.date()));
        ui.add_space(14.0);
        let mut changed = false;
        if let Some(category) = categories(ui, &self.progress) {
            self.progress.category = category;
            self.reset_open = false;
            changed = true;
        }
        let category = self.progress.category;
        if category == Category::AfterPrayer {
            ui.add_space(12.0);
            if let Some(index) = prayer_choices(ui, self.progress.prayer) {
                self.progress.prayer = index;
                self.reset_open = false;
                changed = true;
            }
        }
        ui.add_space(16.0);

        let list = category.list();
        let session = self.progress.current();
        let selected = session.selected_index(list);
        let width = ui.available_width();
        let action = if width >= 820.0 {
            let index_width = 270.0;
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 16.0;
                let reader_width = width - index_width - 16.0;
                let action = ui
                    .allocate_ui_with_layout(
                        vec2(reader_width, 0.0),
                        Layout::top_down(Align::Min),
                        |ui| reader(ui, renderer, reader_width, category, session),
                    )
                    .inner;
                ui.allocate_ui_with_layout(
                    // A zero max height clamps the index ScrollArea to a sliver.
                    vec2(index_width, INDEX_VIEWPORT_HEIGHT + 80.0),
                    Layout::top_down(Align::Min),
                    |ui| index(ui, index_width, category, session, true),
                )
                .inner
                .map(Action::Select)
                .or(action)
            })
            .inner
        } else {
            let reading = ui.scope(|ui| reader(ui, renderer, width, category, session));
            ui.add_space(16.0);
            prayer_view::rtl_row(ui, |ui| {
                let label = if self.index_open {
                    "إخفاء الفهرس"
                } else {
                    "فهرس الأذكار"
                };
                if ui
                    .add(
                        egui::Button::new(a(label))
                            .rounding(14.0)
                            .min_size(vec2(108.0, 32.0)),
                    )
                    .clicked()
                {
                    self.index_open = !self.index_open;
                }
            });
            if self.index_open {
                ui.add_space(8.0);
            }
            if let Some(index) = self
                .index_open
                .then(|| index(ui, width, category, session, false))
                .flatten()
            {
                ui.scroll_to_rect(reading.response.rect, Some(Align::Min));
                Some(Action::Select(index))
            } else {
                reading.inner
            }
        };
        let action = action.or_else(|| keyboard_action(ui, list.len(), selected));
        if let Some(action) = action {
            match action {
                Action::Select(index) => session.select(&list[index]),
                Action::Record => session.record(&list[selected]),
                Action::Undo => session.undo(&list[selected]),
            }
            changed = true;
        }

        if session.started(list) || self.save_failed {
            ui.add_space(14.0);
            prayer_view::rtl_row(ui, |ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                if self.reset_open {
                    ui.label(egui::RichText::new(a("ترجع عدادات الجلسة دي للصفر؟")).color(MUTED));
                    if ui.button(a("ابدأ من جديد")).clicked() {
                        *session = Session::default();
                        self.reset_open = false;
                        changed = true;
                    }
                    if ui.button(a("إلغاء")).clicked() {
                        self.reset_open = false;
                    }
                } else if session.started(list) && ui.button(a("إعادة الجلسة")).clicked()
                {
                    self.reset_open = true;
                }
                if self.save_failed && ui.button(a("تعذّر الحفظ · أعد المحاولة")).clicked()
                {
                    changed = true;
                }
            });
        }
        if !ui.ctx().wants_keyboard_input() {
            ui.add_space(10.0);
            prayer_view::rtl_row(ui, |ui| {
                ui.label(
                    egui::RichText::new(a("اختصارات: Enter للعدّ · Backspace للتراجع · الأسهم للتنقل"))
                        .size(12.0)
                        .color(MUTED),
                );
            });
        }
        changed
    }
}

fn select_category_for_time(progress: &mut DailyProgress, now: DateTime<Local>) {
    progress.category = match now.hour() {
        4..=11 => Category::Morning,
        15..=20 => Category::Evening,
        21..=23 | 0..=3 => Category::Bedtime,
        _ => progress.category,
    };
}

/// Enter counts, Backspace undoes, arrows move (RTL: left goes forward).
/// Space stays reserved for the app-wide play/pause.
fn keyboard_action(ui: &egui::Ui, len: usize, selected: usize) -> Option<Action> {
    if ui.ctx().wants_keyboard_input() {
        return None;
    }
    ui.input_mut(|input| {
        use egui::{Key, Modifiers};
        if input.consume_key(Modifiers::NONE, Key::Enter) {
            Some(Action::Record)
        } else if input.consume_key(Modifiers::NONE, Key::Backspace) {
            Some(Action::Undo)
        } else if (input.consume_key(Modifiers::NONE, Key::ArrowLeft)
            || input.consume_key(Modifiers::NONE, Key::ArrowDown))
            && selected + 1 < len
        {
            Some(Action::Select(selected + 1))
        } else if (input.consume_key(Modifiers::NONE, Key::ArrowRight)
            || input.consume_key(Modifiers::NONE, Key::ArrowUp))
            && selected > 0
        {
            Some(Action::Select(selected - 1))
        } else {
            None
        }
    })
}

#[cfg(test)]
mod tests;
