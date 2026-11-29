use super::*;

impl AdQuranApp {
    pub(in crate::app) fn navigate(&mut self, view: View) {
        self.search.clear();
        if view == View::Reading {
            self.pending_khatma_mark = None;
            if let Some((surah, ayah)) = self.settings.reading_position {
                self.reading_surah = surah.clamp(1, SURAHS.len());
                self.reading_jump = Some(ayah.max(1));
            }
        }
        self.view = view;
    }

    pub(in crate::app) fn view_key(&self) -> String {
        match &self.view {
            View::Home => "home".into(),
            View::Reciters => "reciters".into(),
            View::Reciter(i) => format!("rec{i}"),
            View::Podcasts => "pods".into(),
            View::Podcast(i) => format!("pod{i}"),
            View::Liked => "liked".into(),
            View::Downloads => "downloads".into(),
            View::Reading => format!("reading{}", self.reading_surah),
            View::Khatma => "khatma".into(),
            View::Lyrics => "lyrics".into(),
            View::Settings => "settings".into(),
            View::Privacy => "privacy".into(),
            View::Search => "search".into(),
            View::Azkar => "azkar".into(),
            View::Prayer => "prayer".into(),
        }
    }

    pub(in crate::app) fn open_reciter(&mut self, idx: usize, selected_surah: Option<usize>) {
        self.active_rec = idx;
        self.selected_reciter_surah = selected_surah;
        self.search.clear();
        self.view = View::Reciter(idx);
        self.now_panel_override = Some(false);
    }
}
