use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, BufReader, Read, Write};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::audio_cache_path;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DownloadStatus {
    Missing,
    Downloading,
    Ready,
    Failed,
}

#[derive(PartialEq, Eq)]
enum Job {
    Running(u64),
    Failed,
}

#[derive(Default)]
struct DownloadState {
    jobs: HashMap<String, Job>,
    next_id: u64,
}

impl DownloadState {
    fn finish(&mut self, url: String, id: u64, partial: &Path, path: &Path, verified: bool) {
        if self.jobs.get(&url) == Some(&Job::Running(id)) {
            if verified && fs::rename(partial, path).is_ok() {
                self.jobs.remove(&url);
            } else {
                self.jobs.insert(url, Job::Failed);
            }
        }
        let _ = fs::remove_file(partial);
    }
}

#[derive(Default)]
pub struct Downloads {
    state: Arc<Mutex<DownloadState>>,
}

impl Downloads {
    pub fn status(&self, url: &str) -> DownloadStatus {
        let state = self.state.lock().unwrap();
        match state.jobs.get(url) {
            Some(Job::Running(_)) => DownloadStatus::Downloading,
            _ if file_ready(&audio_cache_path(url)) => DownloadStatus::Ready,
            Some(Job::Failed) => DownloadStatus::Failed,
            None => DownloadStatus::Missing,
        }
    }

    pub fn start(&self, url: String) {
        let path = audio_cache_path(&url);
        let id = {
            let mut state = self.state.lock().unwrap();
            if file_ready(&path) || matches!(state.jobs.get(&url), Some(Job::Running(_))) {
                return;
            }
            state.next_id += 1;
            let id = state.next_id;
            state.jobs.insert(url.clone(), Job::Running(id));
            id
        };
        let state = self.state.clone();
        std::thread::spawn(move || {
            let partial = path.with_extension(format!("{}-{id}.part", std::process::id()));
            let still_requested =
                || state.lock().unwrap().jobs.get(&url) == Some(&Job::Running(id));
            let downloaded = download(&url, &partial, still_requested);
            state
                .lock()
                .unwrap()
                .finish(url, id, &partial, &path, downloaded.is_ok());
        });
    }

    pub fn remove(&self, url: &str) {
        let mut state = self.state.lock().unwrap();
        state.jobs.remove(url);
        let _ = fs::remove_file(audio_cache_path(url));
    }

    pub fn clear(&self) {
        let mut state = self.state.lock().unwrap();
        state.jobs.clear();
        crate::data::clear_offline_audio();
    }
}

fn file_ready(path: &Path) -> bool {
    path.metadata()
        .is_ok_and(|meta| meta.is_file() && meta.len() > 0)
}

fn download(url: &str, path: &Path, still_requested: impl Fn() -> bool) -> io::Result<()> {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(20))
        .build();
    let response = agent
        .get(url)
        .set("User-Agent", "AD-Quran/2.5")
        .call()
        .map_err(io::Error::other)?;
    let length = response
        .header("Content-Length")
        .and_then(|value| value.parse::<u64>().ok());
    let mut body = response.into_reader();
    let mut file = File::create(path)?;
    let mut chunk = [0; 64 * 1024];
    let mut bytes = 0;
    loop {
        if !still_requested() {
            return Err(io::Error::new(
                io::ErrorKind::Interrupted,
                "download cancelled",
            ));
        }
        let len = body.read(&mut chunk)?;
        if len == 0 {
            break;
        }
        file.write_all(&chunk[..len])?;
        bytes += len as u64;
    }
    drop(file);
    if bytes == 0 || length.is_some_and(|length| length != bytes) {
        return Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            "incomplete audio",
        ));
    }
    rodio::Decoder::new(BufReader::new(File::open(path)?)).map_err(io::Error::other)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cancelled_download_cannot_install_after_a_retry_starts() {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let folder = std::env::temp_dir().join(format!(
            "ad-quran-download-test-{}-{stamp}",
            std::process::id()
        ));
        fs::create_dir(&folder).unwrap();
        let partial = folder.join("download.part");
        let path = folder.join("download.mp3");
        let url = "https://example.invalid/episode.mp3".to_owned();
        let mut state = DownloadState::default();
        state.jobs.insert(url.clone(), Job::Running(2));
        fs::write(&partial, b"old result").unwrap();
        state.finish(url.clone(), 1, &partial, &path, true);
        assert!(!path.exists());
        assert!(!partial.exists());
        assert!(state.jobs.get(&url) == Some(&Job::Running(2)));

        fs::write(&partial, b"new result").unwrap();
        state.finish(url.clone(), 2, &partial, &path, true);
        assert_eq!(fs::read(&path).unwrap(), b"new result");
        assert!(!state.jobs.contains_key(&url));
        fs::remove_file(path).unwrap();
        fs::remove_dir(folder).unwrap();
    }
}
