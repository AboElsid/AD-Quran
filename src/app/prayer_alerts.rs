use super::*;

impl AdQuranApp {
    pub(super) fn tick_prayer_alerts(&mut self, _frame: &eframe::Frame) {
        self.poll_prayer_location();
        self.prayer.sync(&self.settings, false);

        #[cfg(windows)]
        {
            let mask = if self.settings.prayer_adhan_alert {
                self.settings.prayer_alert_mask
            } else {
                0
            };
            if mask != 0 && self.tray.is_none() {
                self.tray = tray::Tray::attach(_frame);
            }
            if let Some(tray) = &self.tray {
                tray.set_prayer_notifications(self.prayer.display(), mask);
            }
        }

        if !self.prayer.is_adhan_playing()
            && std::mem::take(&mut self.resume_after_adhan)
            && self.audio.is_paused()
            && !self.audio.is_finished()
        {
            self.audio.toggle_pause();
        }
        if let Some(name) = self
            .prayer
            .check_adhan_trigger(self.settings.prayer_alert_mask)
        {
            if self.settings.prayer_adhan_alert {
                self.adhan_banner = Some((name.to_owned(), std::time::Instant::now()));
            }
            if self.settings.prayer_adhan_audio {
                if !self.audio.is_paused() && !self.audio.is_finished() {
                    self.audio.toggle_pause();
                    self.resume_after_adhan = self.audio.is_paused();
                }
                self.prayer.play_adhan();
            }
        }
        if self
            .adhan_banner
            .as_ref()
            .is_some_and(|(_, at)| at.elapsed().as_secs() > 180)
            && !self.prayer.is_adhan_playing()
        {
            self.adhan_banner = None;
        }
    }
}
