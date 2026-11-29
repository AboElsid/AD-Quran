use super::{cache_root, Episode};

pub fn fetch_podcast_episodes(series_id: &str) -> Vec<Episode> {
    let pod_dir = cache_root().join("podcasts");
    let _ = std::fs::create_dir_all(&pod_dir);
    let safe_id: String = series_id.chars().map(|c| if c.is_alphanumeric() { c } else { '_' }).collect();
    let cache_file = pod_dir.join(format!("{}.json", safe_id));
    if let Ok(s) = std::fs::read_to_string(&cache_file) {
        if let Ok(eps) = serde_json::from_str::<Vec<Episode>>(&s) {
            if !eps.is_empty() { return eps; }
        }
    }
    let mut eps = Vec::new();
    let agent = ureq::AgentBuilder::new().timeout(std::time::Duration::from_secs(15)).build();
    if let Some(rss_url) = series_id.strip_prefix("rss:") {
        if let Ok(r) = agent.get(rss_url).set("User-Agent", "AD-Quran/2.0").call() {
            if let Ok(xml) = r.into_string() {
                for item in xml.split("<item>").skip(1) {
                    let title = item.split("<title>").nth(1)
                        .and_then(|s| s.split("</title>").next())
                        .map(|s| s.trim().trim_start_matches("<![CDATA[").trim_end_matches("]]>").trim().to_string())
                        .unwrap_or_default();
                    let url = item.split("<enclosure").nth(1)
                        .and_then(|s| s.split("url=\"").nth(1))
                        .and_then(|s| s.split('"').next())
                        .map(|s| s.replace("&amp;", "&"))
                        .unwrap_or_default();
                    if !title.is_empty() && !url.is_empty() {
                        eps.push(Episode { name: title, url });
                    }
                }
                eps.reverse(); // Oldest to newest (Episode 1 first!)
            }
        }
        if let Ok(j) = serde_json::to_string(&eps) { let _ = std::fs::write(cache_file, j); }
        return eps;
    }
    let url = format!("https://archive.org/metadata/{}/files", series_id);
    let resp = agent.get(&url).set("User-Agent", "AD-Quran/2.0").call();
    let Ok(r) = resp else { return Vec::new(); };
    let Ok(val) = r.into_json::<serde_json::Value>() else { return Vec::new(); };
    if let Some(arr) = val.get("result").and_then(|v| v.as_array()) {
        for f in arr {
            if let Some(name) = f.get("name").and_then(|n| n.as_str()) {
                if name.to_lowercase().ends_with(".mp3") {
                    let title = f.get("title").and_then(|t| t.as_str())
                        .map(|s| s.to_string())
                        .unwrap_or_else(|| name.trim_end_matches(".mp3").replace(['_', '-'], " "));
                    let encoded = name.replace(' ', "%20");
                    eps.push(Episode {
                        name: title,
                        url: format!("https://archive.org/download/{}/{}", series_id, encoded),
                    });
                }
            }
        }
    }
    if let Ok(j) = serde_json::to_string(&eps) { let _ = std::fs::write(cache_file, j); }
    eps
}
