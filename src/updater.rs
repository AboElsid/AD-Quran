use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

const CURRENT_VER: &str = env!("CARGO_PKG_VERSION");
const API_URL: &str = "https://api.github.com/repos/AboElsid/AD-Quran/releases/latest";

#[derive(Clone, Debug)]
pub struct UpdateInfo {
    pub version: String,
    pub download_url: String,
    pub notes: Vec<String>,
}

pub struct Updater {
    pub available: Arc<Mutex<Option<UpdateInfo>>>,
    pub downloading: Arc<AtomicBool>,
}

fn parse_ver(v: &str) -> (u32, u32, u32) {
    let mut parts = v.trim_start_matches('v').split('.').map(|s| s.parse::<u32>().unwrap_or(0));
    (parts.next().unwrap_or(0), parts.next().unwrap_or(0), parts.next().unwrap_or(0))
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

impl Updater {
    pub fn check_in_background() -> Self {
        let available = Arc::new(Mutex::new(None));
        let downloading = Arc::new(AtomicBool::new(false));
        let av_c = available.clone();

        std::thread::spawn(move || {
            let Ok(resp) = ureq::get(API_URL).set("User-Agent", "AD-Quran-Updater").call() else { return; };
            let Ok(val) = resp.into_json::<serde_json::Value>() else { return; };
            let Some(tag) = val.get("tag_name").and_then(|v| v.as_str()) else { return; };
            if parse_ver(tag) <= parse_ver(CURRENT_VER) {
                return;
            }
            let dl = val.get("assets")
                .and_then(|a| a.as_array())
                .and_then(|arr| {
                    arr.iter().find_map(|item| {
                        let name = item.get("name")?.as_str()?;
                        if name.to_lowercase().ends_with(".exe") {
                            item.get("browser_download_url")?.as_str().map(|s| s.to_string())
                        } else {
                            None
                        }
                    })
                });
            if let Some(download_url) = dl {
                let notes = val
                    .get("body")
                    .and_then(|b| b.as_str())
                    .map(parse_release_notes)
                    .unwrap_or_default();
                if let Ok(mut g) = av_c.lock() {
                    *g = Some(UpdateInfo {
                        version: tag.to_string(),
                        download_url,
                        notes,
                    });
                }
            }
        });

        Self { available, downloading }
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
