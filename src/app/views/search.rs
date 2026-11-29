use crate::app::*;

impl AdQuranApp {
    pub(in crate::app) fn ui_search(&mut self, ui: &mut egui::Ui) {
        let query = search_text(self.search.trim());
        self.title_row(ui, "نتائج البحث", &format!("«{}»", self.search.trim()));
        if query.is_empty() {
            return;
        }

        for index in 0..PODCASTS.len() {
            self.ensure_podcast_loaded(ui.ctx(), index);
        }
        let (episodes, feeds_pending) = self
            .pod_eps
            .lock()
            .map(|feeds| {
                let mut hits = Vec::new();
                for (pod_idx, podcast) in PODCASTS.iter().enumerate() {
                    if let Some(episodes) = feeds.get(podcast.id) {
                        for (ep_idx, episode) in episodes.iter().enumerate() {
                            let text =
                                format!("{} {} {}", episode.name, podcast.title, podcast.speaker);
                            if matches_query(&text, &query) {
                                hits.push((pod_idx, ep_idx, episode.clone()));
                            }
                        }
                    }
                }
                (hits, feeds.len() < PODCASTS.len())
            })
            .unwrap_or_default();
        let reciters: Vec<_> = RECITERS
            .iter()
            .enumerate()
            .filter_map(|(index, reciter)| matches_query(reciter.name, &query).then_some(index))
            .collect();
        let surahs: Vec<_> = SURAHS
            .iter()
            .enumerate()
            .filter_map(|(index, name)| {
                matches_query(&format!("سورة {name}"), &query).then_some(index + 1)
            })
            .collect();
        let podcasts: Vec<_> = PODCASTS
            .iter()
            .enumerate()
            .filter_map(|(index, podcast)| {
                matches_query(&format!("{} {}", podcast.title, podcast.speaker), &query)
                    .then_some(index)
            })
            .collect();

        if !reciters.is_empty() {
            self.section(ui, "القرّاء", None);
            let rects = grid_rects(ui, reciters.len(), 172.0, 16.0, 8, |width| width + 56.0);
            for (rect, index) in rects.into_iter().zip(reciters.iter().copied()) {
                let reciter = &RECITERS[index];
                if self
                    .media_card(
                        ui,
                        rect,
                        ("sq", index),
                        CardArt::Circle(reciter.image, reciter.name),
                        reciter.name,
                        "قارئ",
                        MUTED,
                    )
                    .is_some()
                {
                    self.open_reciter(index, None);
                }
            }
        }
        if !surahs.is_empty() {
            self.section(ui, "السور", None);
            let rec_idx = self.active_rec;
            for &num in &surahs {
                let track = Track::Surah { rec_idx, num };
                let playing = self.is_playing_surah(rec_idx, num);
                let (go, _) = self.list_row(
                    ui,
                    ("ss", num),
                    Some(num),
                    &format!("سورة {}", SURAHS[num - 1]),
                    RECITERS[rec_idx].name,
                    playing,
                    None,
                    Some(track),
                );
                if go {
                    self.play_surah(rec_idx, num);
                }
            }
        }
        if !podcasts.is_empty() {
            self.section(ui, "برامج البودكاست", None);
            let rects = grid_rects(ui, podcasts.len(), 172.0, 16.0, 8, |width| width + 56.0);
            for (rect, index) in rects.into_iter().zip(podcasts.iter().copied()) {
                let podcast = &PODCASTS[index];
                let art = CardArt::Photo(podcast.cover, podcast.title);
                if self
                    .media_card(
                        ui,
                        rect,
                        ("search_podcast", index),
                        art,
                        podcast.title,
                        podcast.speaker,
                        MUTED,
                    )
                    .is_some()
                {
                    self.navigate(View::Podcast(index));
                }
            }
        }
        if !episodes.is_empty() {
            self.section(ui, "حلقات البودكاست", None);
            for (pod_idx, ep_idx, episode) in &episodes {
                ui.push_id(("search_episodes", pod_idx), |ui| {
                    let playing = self.is_playing_ep_url(&episode.url);
                    let track = self.podcast_track(*pod_idx, *ep_idx, episode);
                    let (go, _) = self.list_row(
                        ui,
                        ("search_episode", *ep_idx),
                        Some(ep_idx + 1),
                        &episode.name,
                        PODCASTS[*pod_idx].title,
                        playing,
                        None,
                        Some(track.clone()),
                    );
                    if go {
                        self.start_track(track);
                    }
                });
            }
        }
        if feeds_pending
            || (reciters.is_empty()
                && surahs.is_empty()
                && podcasts.is_empty()
                && episodes.is_empty())
        {
            ui.vertical_centered(|ui| {
                if feeds_pending {
                    ui.spinner();
                    ui.label(a("جاري البحث في حلقات البودكاست"));
                } else {
                    ui.label(a("لا توجد نتائج مطابقة"));
                }
            });
        }
    }
}

fn matches_query(text: &str, query: &str) -> bool {
    let text = search_text(text);
    query.split_whitespace().all(|word| text.contains(word))
}

fn search_text(text: &str) -> String {
    text.chars()
        .flat_map(char::to_lowercase)
        .filter_map(|character| {
            Some(match character {
                'ـ'
                | '\u{0610}'..='\u{061a}'
                | '\u{064b}'..='\u{065f}'
                | '\u{0670}'
                | '\u{06d6}'..='\u{06ed}' => return None,
                'أ' | 'إ' | 'آ' | 'ٱ' => 'ا',
                'ى' | 'ئ' => 'ي',
                'ؤ' => 'و',
                'ة' => 'ه',
                '٠'..='٩' => {
                    char::from_u32('0' as u32 + (character as u32 - '٠' as u32)).unwrap()
                }
                '۰'..='۹' => {
                    char::from_u32('0' as u32 + (character as u32 - '۰' as u32)).unwrap()
                }
                character if character.is_alphanumeric() => character,
                _ => ' ',
            })
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_arabic_spellings_diacritics_and_episode_numbers() {
        assert!(matches_query("أَحْمَد الحُصَري", &search_text("احمد الحصري")));
        assert!(matches_query(
            "الحلقة ١٢ – قصص الأنبياء",
            &search_text("12 الانبياء")
        ));
        assert!(!matches_query("قصة يوسف", &search_text("قصة موسى")));
    }
}
