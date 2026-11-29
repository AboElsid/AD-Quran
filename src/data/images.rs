use super::cache_root;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use eframe::egui::{ColorImage, Context, TextureHandle, TextureOptions};

/// Persistent disk + GPU texture cache for images.
pub struct ImageStore {
    textures: HashMap<String, TextureHandle>,
    pending: Arc<Mutex<HashMap<String, Option<ColorImage>>>>,
    cache_dir: PathBuf,
}

impl ImageStore {
    const PHOTO_OPTIONS: TextureOptions = TextureOptions {
        mipmap_mode: Some(eframe::egui::TextureFilter::Linear),
        ..TextureOptions::LINEAR
    };

    pub fn new() -> Self {
        let cache_dir = cache_root().join("img_cache");
        let _ = std::fs::create_dir_all(&cache_dir);
        Self {
            textures: HashMap::new(),
            pending: Arc::new(Mutex::new(HashMap::new())),
            cache_dir,
        }
    }

    pub fn cached_count(&self) -> usize {
        std::fs::read_dir(&self.cache_dir).map(|d| d.count()).unwrap_or(0)
    }

    pub fn clear_cache(&mut self) {
        let _ = std::fs::remove_dir_all(&self.cache_dir);
        let _ = std::fs::create_dir_all(&self.cache_dir);
        self.textures.clear();
        if let Ok(mut p) = self.pending.lock() { p.clear(); }
    }

    fn hash_url(url: &str) -> String {
        let mut h: u64 = 14695981039346656037;
        for b in url.as_bytes() {
            h ^= *b as u64;
            h = h.wrapping_mul(1099511628211);
        }
        format!("{:016x}.img", h)
    }

fn builtin_image_bytes(key: &str) -> Option<&'static [u8]> {
    Some(match key {
        "surah-cover" => include_bytes!("../ui/surah-cover.png"),
        "qatami" => include_bytes!("../ui/portraits/qatami.jpg"),
        "maher" => include_bytes!("../ui/portraits/maher.jpg"),
        "mishary" => include_bytes!("../ui/portraits/mishary.jpg"),
        "abdulbasit" => include_bytes!("../ui/portraits/abdulbasit.jpg"),
        "minshawi" => include_bytes!("../ui/portraits/minshawi.jpg"),
        "husary" => include_bytes!("../ui/portraits/husary.jpg"),
        "sudais" => include_bytes!("../ui/portraits/sudais.jpg"),
        "dosari" => include_bytes!("../ui/portraits/dosari.jpg"),
        "ghamdi" => include_bytes!("../ui/portraits/ghamdi.jpg"),
        "shuraim" => include_bytes!("../ui/portraits/shuraim.jpg"),
        "hudhaifi" => include_bytes!("../ui/portraits/hudhaifi.jpg"),
        "ismail" => include_bytes!("../ui/portraits/ismail.jpg"),
        "baleela" => include_bytes!("../ui/portraits/baleela.jpg"),
        "kalbani" => include_bytes!("../ui/portraits/kalbani.jpg"),
        "ajmi" => include_bytes!("../ui/portraits/ajmi.jpg"),
        "abbad" => include_bytes!("../ui/portraits/abbad.jpg"),
        "sobhi" => include_bytes!("../ui/portraits/sobhi.jpg"),
        "balushi" => include_bytes!("../ui/portraits/balushi.jpg"),
        "shatri" => include_bytes!("../ui/portraits/shatri.jpg"),
        "jaber" => include_bytes!("../ui/portraits/jaber.jpg"),
        "sharawy" => include_bytes!("../ui/portraits/sharawy.jpg"),
        "pod_hassan" => include_bytes!("../ui/portraits/pod_hassan.jpg"),
        "pod_sahaba" => include_bytes!("../ui/portraits/pod_sahaba.jpg"),
        "pod_sharawy" => include_bytes!("../ui/portraits/pod_sharawy.jpg"),
        "pod_shoman" => include_bytes!("../ui/portraits/pod_shoman.jpg"),
        "pod_makki" => include_bytes!("../ui/portraits/pod_makki.jpg"),
        "pod_madani" => include_bytes!("../ui/portraits/pod_madani.jpg"),
        _ => return None,
    })
}

    pub fn get(&mut self, ctx: &Context, url: &str) -> Option<&TextureHandle> {
        if url.is_empty() { return None; }
        if self.textures.contains_key(url) {
            return self.textures.get(url);
        }
        // Embedded images can be decoded without a network request.
        if let Some(key) = url.strip_prefix("builtin:") {
            if let Some(bytes) = Self::builtin_image_bytes(key) {
                if let Ok(dyn_img) = image::load_from_memory(bytes) {
                    let rgba = dyn_img.to_rgba8();
                    let size = [rgba.width() as usize, rgba.height() as usize];
                    let cimg = ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
                    let tex = ctx.load_texture(url, cimg, Self::PHOTO_OPTIONS);
                    self.textures.insert(url.to_string(), tex);
                    return self.textures.get(url);
                }
            }
            return None;
        }
        let mut ready: Option<ColorImage> = None;
        let mut needs_spawn = false;
        if let Ok(mut p) = self.pending.lock() {
            if let Some(entry) = p.get_mut(url) {
                if let Some(img) = entry.take() {
                    ready = Some(img);
                }
            } else {
                p.insert(url.to_string(), None);
                needs_spawn = true;
            }
        }
        if let Some(cimg) = ready {
            let tex = ctx.load_texture(url, cimg, Self::PHOTO_OPTIONS);
            self.textures.insert(url.to_string(), tex);
            return self.textures.get(url);
        }
        if needs_spawn {
            let url_s = url.to_string();
            let pending = self.pending.clone();
            let path = self.cache_dir.join(Self::hash_url(url));
            let ctx_c = ctx.clone();
            std::thread::spawn(move || {
                let bytes = std::fs::read(&path).ok().or_else(|| {
                    let resp = ureq::get(&url_s).set("User-Agent", "AD-Quran/2.0").call().ok()?;
                    let mut buf = Vec::new();
                    use std::io::Read;
                    resp.into_reader().read_to_end(&mut buf).ok()?;
                    let _ = std::fs::write(&path, &buf);
                    Some(buf)
                });
                if let Some(b) = bytes {
                    if let Ok(dyn_img) = image::load_from_memory(&b) {
                        let resized = dyn_img.thumbnail(360, 360).to_rgba8();
                        let size = [resized.width() as usize, resized.height() as usize];
                        let cimg = ColorImage::from_rgba_unmultiplied(size, resized.as_raw());
                        if let Ok(mut p) = pending.lock() {
                            p.insert(url_s, Some(cimg));
                        }
                        ctx_c.request_repaint();
                    }
                }
            });
        }
        None
    }
}
