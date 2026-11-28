fn main() {
    println!("cargo:rerun-if-changed=quran-logo.svg");
    if let Ok(svg) = std::fs::read("quran-logo.svg") {
        if let Ok(tree) = resvg::usvg::Tree::from_data(&svg, &resvg::usvg::Options::default()) {
            let sz = tree.size();
            let scale = 256.0 / sz.width().max(sz.height()).max(1.0);
            if let Some(mut pixmap) = resvg::tiny_skia::Pixmap::new(256, 256) {
                let dx = (256.0 - sz.width() * scale) * 0.5;
                let dy = (256.0 - sz.height() * scale) * 0.5;
                let ts = resvg::tiny_skia::Transform::from_scale(scale, scale).post_translate(dx, dy);
                resvg::render(&tree, ts, &mut pixmap.as_mut());
                if let Ok(png) = pixmap.encode_png() {
                    let out_dir = std::env::var("OUT_DIR").unwrap();
                    let ico_path = std::path::Path::new(&out_dir).join("app.ico");
                    // Build a valid 256x256 PNG-in-ICO file
                    let mut ico = Vec::with_capacity(22 + png.len());
                    ico.extend_from_slice(&[0, 0, 1, 0, 1, 0]); // ICONDIR (1 image)
                    ico.extend_from_slice(&[0, 0, 0, 0, 1, 0, 32, 0]); // 256x256, 32bpp
                    ico.extend_from_slice(&(png.len() as u32).to_le_bytes());
                    ico.extend_from_slice(&22u32.to_le_bytes());
                    ico.extend_from_slice(&png);
                    if std::fs::write(&ico_path, &ico).is_ok() {
                        let mut res = winres::WindowsResource::new();
                        res.set_icon(ico_path.to_str().unwrap());
                        res.set("ProductName", "AD Quran");
                        res.set("FileDescription", "AD Quran - Native Quran & Islamic Podcasts Player");
                        res.set("CompanyName", "DR.AD (AD Studio) - AboElsid");
                        res.set("LegalCopyright", "Copyright (C) 2026 DR.AD (AD Studio) - AboElsid | discord.gg/QJC8KWZ6F6");
                        res.set("OriginalFilename", "AD-Quran.exe");
                        res.set("InternalName", "AD-Quran");
                        res.set("Comments", "https://github.com/AboElsid/AD-Quran");
                        let _ = res.compile();
                    }
                }
            }
        }
    }
}
