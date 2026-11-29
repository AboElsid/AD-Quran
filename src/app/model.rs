use super::*;

#[derive(Clone, PartialEq)]
pub(super) enum View {
    Home,
    Reciters,
    Reciter(usize),
    Podcasts,
    Podcast(usize),
    Liked,
    Downloads,
    Reading,
    Khatma,
    Lyrics,
    Azkar,
    Prayer,
    Settings,
    Privacy,
    Search,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum LyricsMode {
    Tafsir,
    English,
    Both,
    AyahOnly,
}

#[derive(Clone)]
pub(super) enum Track {
    Surah { rec_idx: usize, num: usize },
    PodcastEp { pod_idx: usize, ep_idx: usize, title: String, url: String },
}

impl Track {
    pub(super) fn restore(settings: &AppSettings, progress: &HashMap<String, f32>) -> Option<Self> {
        if let Some(last) = &settings.last_playback {
            return Self::from_saved(&last.track);
        }
        // The previous format only remembered the most recent surah and reciter.
        let rec_idx = settings.last_rec_idx;
        let num = settings.last_surah;
        if rec_idx >= RECITERS.len() || !(1..=SURAHS.len()).contains(&num) {
            return None;
        }
        let track = Self::Surah { rec_idx, num };
        let defaults = AppSettings::default();
        (rec_idx != defaults.last_rec_idx || num != defaults.last_surah
            || progress.contains_key(&track.progress_key())).then_some(track)
    }

    pub(super) fn from_saved(saved: &SavedTrack) -> Option<Self> {
        match saved {
            SavedTrack::Surah { rec_id, num } => {
                let rec_idx = RECITERS.iter().position(|rec| rec.id == *rec_id)?;
                (1..=SURAHS.len()).contains(num).then_some(Self::Surah { rec_idx, num: *num })
            }
            SavedTrack::Podcast { pod_id, ep_idx, title, url } => {
                let pod_idx = PODCASTS.iter().position(|pod| pod.id == pod_id)?;
                (url.starts_with("https://") || url.starts_with("http://")).then(|| {
                    Self::PodcastEp { pod_idx, ep_idx: *ep_idx, title: title.clone(), url: url.clone() }
                })
            }
        }
    }

    pub(super) fn url(&self) -> String {
        match self {
            Self::Surah { rec_idx, num } => RECITERS[*rec_idx].surah_url(*num),
            Self::PodcastEp { url, .. } => url.clone(),
        }
    }

    pub(super) fn saved(&self) -> SavedTrack {
        match self {
            Self::Surah { rec_idx, num } => SavedTrack::Surah { rec_id: RECITERS[*rec_idx].id, num: *num },
            Self::PodcastEp { pod_idx, ep_idx, title, url } => SavedTrack::Podcast {
                pod_id: PODCASTS[*pod_idx].id.into(), ep_idx: *ep_idx, title: title.clone(), url: url.clone(),
            },
        }
    }

    pub(super) fn progress_key(&self) -> String {
        match self {
            Self::Surah { rec_idx, num } => format!("surah:{}:{num}", RECITERS[*rec_idx].id),
            Self::PodcastEp { url, .. } => format!("ep:{url}"),
        }
    }

    pub(super) fn resume_at(&self, progress: &HashMap<String, f32>) -> f32 {
        progress.get(&self.progress_key()).copied().filter(|seconds| {
            *seconds > 0.0 && std::time::Duration::try_from_secs_f32(*seconds).is_ok()
        }).unwrap_or(0.0)
    }
}

#[cfg(test)]
mod playback_restore_tests {
    use super::*;

    #[test]
    fn restores_a_saved_episode_and_its_position_after_reopening() {
        let track = Track::PodcastEp {
            pod_idx: 0, ep_idx: 2, title: "حلقة".into(), url: "https://example.test/episode.mp3".into(),
        };
        let saved = track.saved();
        let settings = AppSettings {
            last_playback: Some(LastPlayback { track: saved.clone(), duration_secs: 600 }),
            ..AppSettings::default()
        };
        let reloaded: AppSettings = serde_json::from_slice(&serde_json::to_vec(&settings).unwrap()).unwrap();
        let progress = HashMap::from([(track.progress_key(), 86.5)]);
        let restored = Track::restore(&reloaded, &progress).unwrap();
        assert_eq!(restored.saved(), saved);
        assert_eq!(restored.resume_at(&progress), 86.5);
        assert_eq!(reloaded.last_playback.unwrap().duration_secs, 600);
    }

    #[test]
    fn restores_the_last_surah_from_legacy_settings_but_leaves_a_fresh_player_empty() {
        let settings = AppSettings::default();
        assert!(Track::restore(&settings, &HashMap::new()).is_none());
        let track = Track::Surah { rec_idx: settings.last_rec_idx, num: settings.last_surah };
        let progress = HashMap::from([(track.progress_key(), 3.25)]);
        let restored = Track::restore(&settings, &progress).unwrap();
        assert_eq!(restored.saved(), track.saved());
        assert_eq!(restored.resume_at(&progress), 3.25);

        let legacy = AppSettings { last_rec_idx: 1, last_surah: 36, ..settings };
        assert!(matches!(Track::restore(&legacy, &progress), Some(Track::Surah { rec_idx: 1, num: 36 })));
    }
}
