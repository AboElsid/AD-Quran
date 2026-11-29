use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const CURRENT_VER: &str = env!("CARGO_PKG_VERSION");
const API_URL: &str = "https://api.github.com/repos/AboElsid/AD-Quran/releases/latest";

#[derive(Clone, Debug)]
pub struct UpdateInfo {
    pub version: String,
    pub download_url: String,
    pub notes: Vec<String>,
}

#[derive(Clone, Debug)]
pub enum UpdateStatus {
    Checking,
    Current,
    Available(UpdateInfo),
    Unavailable,
}

pub struct Updater {
    status: Arc<Mutex<UpdateStatus>>,
    pub downloading: Arc<AtomicBool>,
}

fn parse_ver(v: &str) -> Option<(u32, u32, u32)> {
    let mut parts = v.trim_start_matches('v').split('.');
    let version = (parts.next()?.parse().ok()?, parts.next()?.parse().ok()?, parts.next()?.parse().ok()?);
    parts.next().is_none().then_some(version)
}

/// Extracts concise, user-facing Arabic/English bullet points from a GitHub Release markdown body.
pub fn parse_release_notes(body: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut in_code = false;
    for raw in body.lines() {
        let line = raw.trim();
        if line.starts_with("```") {
            in_code = !in_code;
            continue;
        }
        if in_code || line.is_empty() {
            continue;
        }
        // Stop before technical footer sections (SHA-256 / Discord links)
        if line.starts_with("###") && (line.contains("SHA-256") || line.contains("التحقق") || line.contains("الدعم")) {
            break;
        }
        if line.starts_with('#') {
            continue;
        }
        let cleaned = line
            .trim_start_matches(['-', '*', '•', ' '])
            .replace("**", "")
            .replace('`', "")
            .trim()
            .to_string();
        if !cleaned.is_empty() && !cleaned.starts_with("http") {
            out.push(cleaned);
            if out.len() >= 6 {
                break;
            }
        }
    }
    out
}

fn release_status(release: &serde_json::Value) -> Option<UpdateStatus> {
    let tag = release.get("tag_name")?.as_str()?;
    if parse_ver(tag)? <= parse_ver(CURRENT_VER)? {
        return Some(UpdateStatus::Current);
    }
    let download_url = release.get("assets")?.as_array()?.iter().find_map(|item| {
        let name = item.get("name")?.as_str()?;
        if name.to_ascii_lowercase().ends_with(".exe") {
            item.get("browser_download_url")?.as_str()
        } else {
            None
        }
    })?;
    let notes = release.get("body").and_then(|b| b.as_str()).map(parse_release_notes).unwrap_or_default();
    Some(UpdateStatus::Available(UpdateInfo {
        version: tag.to_string(),
        download_url: download_url.to_string(),
        notes,
    }))
}

impl Updater {
    pub fn check_in_background() -> Self {
        let updater = Self {
            status: Arc::new(Mutex::new(UpdateStatus::Unavailable)),
            downloading: Arc::new(AtomicBool::new(false)),
        };
        updater.check_for_updates();
        updater
    }

    pub fn status(&self) -> UpdateStatus {
        self.status.lock().map(|status| status.clone()).unwrap_or(UpdateStatus::Unavailable)
    }

    pub fn check_for_updates(&self) {
        let Ok(mut status) = self.status.lock() else { return };
        if matches!(*status, UpdateStatus::Checking) {
            return;
        }
        *status = UpdateStatus::Checking;
        drop(status);
        let status = self.status.clone();
        std::thread::spawn(move || {
            let result = ureq::get(API_URL)
                .set("User-Agent", "AD-Quran-Updater")
                .timeout(Duration::from_secs(12))
                .call()
                .ok()
                .and_then(|resp| resp.into_json::<serde_json::Value>().ok())
                .and_then(|release| release_status(&release))
                .unwrap_or(UpdateStatus::Unavailable);
            if let Ok(mut status) = status.lock() {
                *status = result;
            }
        });
    }

    pub fn start_silent_update(&self, url: String) {
        if self.downloading.swap(true, Ordering::SeqCst) {
            return;
        }
        let downloading = self.downloading.clone();
        std::thread::spawn(move || {
            let tmp = std::env::temp_dir().join("AD-Quran-Setup-Update.exe");
            let ok = ureq::get(&url)
                .set("User-Agent", "AD-Quran-Updater")
                .call()
                .ok()
                .and_then(|r| {
                    let mut buf = Vec::new();
                    use std::io::Read;
                    r.into_reader().read_to_end(&mut buf).ok()?;
                    std::fs::write(&tmp, &buf).ok()?;
                    Some(())
                })
                .is_some();
            if ok {
                let _ = std::process::Command::new(&tmp)
                    .args(["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/CLOSEAPPLICATIONS"])
                    .spawn();
                std::process::exit(0);
            } else {
                downloading.store(false, Ordering::SeqCst);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn reports_current_only_for_valid_release_versions() {
        assert!(matches!(release_status(&json!({"tag_name": CURRENT_VER})), Some(UpdateStatus::Current)));
        assert!(release_status(&json!({"tag_name": "unknown"})).is_none());
    }

    #[test]
    fn reports_an_update_only_when_an_installer_is_available() {
        let mut release = json!({"tag_name": "v9999.0.0", "assets": [], "body": "- New audio controls"});
        assert!(release_status(&release).is_none());
        release["assets"] = json!([{"name": "Setup.EXE", "browser_download_url": "https://example.invalid/Setup.EXE"}]);
        let Some(UpdateStatus::Available(info)) = release_status(&release) else { panic!("missing update") };
        assert_eq!(info.version, "v9999.0.0");
        assert_eq!(info.notes, ["New audio controls"]);
    }
}
