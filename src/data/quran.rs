use std::collections::HashMap;
use super::{arabic::is_harakah, cache_root, AyahItem, AyahTiming};

fn is_quran_pause_mark(c: char) -> bool {
    matches!(c, '\u{06D6}'..='\u{06DC}' | '\u{06DF}'..='\u{06E8}' | '\u{06EA}'..='\u{06ED}')
}

/// Normalizes whitespace, glues Quranic pause/waqf marks directly to their preceding word,
/// and strips leading Basmalah (both plain & Uthmani) from Ayah 1 (except Surah 1 & 9).
pub fn clean_ayah_text(surah_num: usize, ayah_num: usize, raw: &str) -> String {
    let mut words: Vec<&str> = raw.trim_start_matches('\u{feff}').split_whitespace().collect();
    if ayah_num == 1 && surah_num != 1 && surah_num != 9 && words.len() > 4 {
        let norm = |w: &str| -> String {
            w.chars()
                .filter(|&c| !is_harakah(c))
                .map(|c| if c == '\u{0671}' { 'ا' } else { c }) // ٱ -> ا
                .collect()
        };
        if norm(words[0]) == "بسم"
            && norm(words[1]) == "الله"
            && norm(words[2]) == "الرحمن"
            && norm(words[3]) == "الرحيم"
        {
            words.drain(0..4);
        }
    }
    let mut out = String::with_capacity(raw.len());
    for w in words {
        let only_marks = w.chars().all(is_quran_pause_mark);
        if only_marks && !out.is_empty() {
            // Glue pause mark directly onto the preceding word (no space before it)
            out.push_str(w);
        } else {
            if !out.is_empty() {
                out.push(' ');
            }
            out.push_str(w);
        }
    }
    out
}

/// Parses a QuranEnc API v1 surah translation response into a map of `ayah_number -> text`.
pub fn parse_quranenc_surah(val: &serde_json::Value) -> HashMap<usize, String> {
    let mut map = HashMap::new();
    let Some(items) = val.get("result").and_then(|r| r.as_array()) else {
        return map;
    };
    for item in items {
        let aya = item
            .get("aya")
            .and_then(|v| v.as_str().and_then(|s| s.parse::<usize>().ok()).or_else(|| v.as_u64().map(|n| n as usize)))
            .unwrap_or(0);
        let text = item
            .get("translation")
            .and_then(|t| t.as_str())
            .unwrap_or("")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        if aya > 0 && !text.is_empty() {
            map.insert(aya, text);
        }
    }
    map
}

/// Fetches a surah tafsir or translation from QuranEnc (IslamHouse).
fn fetch_quranenc_surah(agent: &ureq::Agent, key: &str, num: usize) -> HashMap<usize, String> {
    let url = format!("https://quranenc.com/api/v1/translation/sura/{}/{}", key, num);
    let Ok(resp) = agent.get(&url).set("User-Agent", "AD-Quran/2.0").call() else {
        return HashMap::new();
    };
    let Ok(val) = resp.into_json::<serde_json::Value>() else {
        return HashMap::new();
    };
    parse_quranenc_surah(&val)
}

/// Fetches verified Uthmani Quran text (with full Tashkeel) + Tafsir Muyassar & Sahih International
/// from QuranEnc (IslamHouse) with Al Quran Cloud fallback.
pub fn fetch_surah_ayahs(num: usize) -> Vec<AyahItem> {
    let dir = cache_root().join("surah_data");
    let _ = std::fs::create_dir_all(&dir);
    let cache_file = dir.join(format!("uthmani_{:03}.json", num));
    if let Ok(s) = std::fs::read_to_string(&cache_file) {
        if let Ok(mut v) = serde_json::from_str::<Vec<AyahItem>>(&s) {
            if !v.is_empty() {
                for item in &mut v {
                    item.text = clean_ayah_text(num, item.number, &item.text);
                }
                return v;
            }
        }
    }
    let url = format!("https://api.alquran.cloud/v1/surah/{}/editions/quran-uthmani,ar.muyassar,en.sahih", num);
    let agent = ureq::AgentBuilder::new().timeout(std::time::Duration::from_secs(15)).build();
    let Ok(resp) = agent.get(&url).set("User-Agent", "AD-Quran/2.0").call() else { return Vec::new(); };
    let Ok(val) = resp.into_json::<serde_json::Value>() else { return Vec::new(); };
    let Some(editions) = val.get("data").and_then(|d| d.as_array()) else { return Vec::new(); };
    if editions.len() < 3 {
        return Vec::new();
    }
    let Some(ar_list) = editions[0].get("ayahs").and_then(|a| a.as_array()) else { return Vec::new(); };
    let tafsir_list = editions[1].get("ayahs").and_then(|a| a.as_array());
    let en_list = editions[2].get("ayahs").and_then(|a| a.as_array());

    // Primary Tafsir & English translation from QuranEnc.com (IslamHouse)
    let qe_tafsir = fetch_quranenc_surah(&agent, "arabic_moyassar", num);
    let qe_en = fetch_quranenc_surah(&agent, "english_saheeh", num);

    let mut out = Vec::with_capacity(ar_list.len());
    for (i, a) in ar_list.iter().enumerate() {
        let number = a.get("numberInSurah").and_then(|n| n.as_u64()).unwrap_or((i + 1) as u64) as usize;
        let raw_text = a.get("text").and_then(|t| t.as_str()).unwrap_or("");
        let text = clean_ayah_text(num, number, raw_text);
        let tafsir = qe_tafsir.get(&number).cloned().unwrap_or_else(|| {
            tafsir_list
                .and_then(|l| l.get(i))
                .and_then(|x| x.get("text"))
                .and_then(|t| t.as_str())
                .unwrap_or("")
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        });
        let en = qe_en.get(&number).cloned().unwrap_or_else(|| {
            en_list
                .and_then(|l| l.get(i))
                .and_then(|x| x.get("text"))
                .and_then(|t| t.as_str())
                .unwrap_or("")
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        });
        out.push(AyahItem { number, text, tafsir, en });
    }
    if !out.is_empty() {
        if let Ok(j) = serde_json::to_string(&out) {
            let _ = std::fs::write(&cache_file, j);
        }
    }
    out
}

/// Fetches millisecond-accurate Ayah timings from mp3quran.net (cached locally).
pub fn fetch_ayat_timing(rec_id: u32, num: usize) -> Vec<AyahTiming> {
    let dir = cache_root().join("ayat_timing");
    let _ = std::fs::create_dir_all(&dir);
    let cache_file = dir.join(format!("{}_{:03}.json", rec_id, num));
    if let Ok(s) = std::fs::read_to_string(&cache_file) {
        if let Ok(v) = serde_json::from_str::<Vec<AyahTiming>>(&s) {
            return v;
        }
    }
    let url = format!("https://mp3quran.net/api/v3/ayat_timing?surah={}&read={}", num, rec_id);
    let Ok(resp) = ureq::get(&url).set("User-Agent", "AD-Quran/2.0").call() else { return Vec::new(); };
    let Ok(val) = resp.into_json::<serde_json::Value>() else { return Vec::new(); };
    let mut out = Vec::new();
    if let Some(arr) = val.as_array() {
        for item in arr {
            let ayah = item.get("ayah").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
            let start_ms = item.get("start_time").and_then(|v| v.as_u64()).unwrap_or(0);
            let end_ms = item.get("end_time").and_then(|v| v.as_u64()).unwrap_or(0);
            if ayah > 0 && end_ms > start_ms {
                out.push(AyahTiming { ayah, start_ms, end_ms });
            }
        }
    }
    if let Ok(j) = serde_json::to_string(&out) {
        let _ = std::fs::write(&cache_file, j);
    }
    out
}
