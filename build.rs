fn main() {
    println!("cargo:rerun-if-changed=quran-logo.svg");
    println!("cargo:rerun-if-changed=build.rs");
    let Ok(svg) = std::fs::read("quran-logo.svg") else { return; };
    let Ok(tree) = resvg::usvg::Tree::from_data(&svg, &resvg::usvg::Options::default()) else { return; };
    let sz = tree.size();
    let scale = 256.0 / sz.width().max(sz.height()).max(1.0);
    let Some(mut pixmap) = resvg::tiny_skia::Pixmap::new(256, 256) else { return; };
    let dx = (256.0 - sz.width() * scale) * 0.5;
    let dy = (256.0 - sz.height() * scale) * 0.5;
    let ts = resvg::tiny_skia::Transform::from_scale(scale, scale).post_translate(dx, dy);
    resvg::render(&tree, ts, &mut pixmap.as_mut());
    let Ok(png) = pixmap.encode_png() else { return; };

    let out_dir = std::env::var("OUT_DIR").unwrap();
    let out = std::path::Path::new(&out_dir);
    let ico_path = out.join("app.ico");

    // Build a valid 256x256 PNG-in-ICO file
    let mut ico = Vec::with_capacity(22 + png.len());
    ico.extend_from_slice(&[0, 0, 1, 0, 1, 0]); // ICONDIR (1 image)
    ico.extend_from_slice(&[0, 0, 0, 0, 1, 0, 32, 0]); // 256x256, 32bpp
    ico.extend_from_slice(&(png.len() as u32).to_le_bytes());
    ico.extend_from_slice(&22u32.to_le_bytes());
    ico.extend_from_slice(&png);
    if std::fs::write(&ico_path, &ico).is_err() {
        return;
    }

    // Try direct windres (works cleanly on windows-gnullvm & windows-gnu)
    let rc_path = out.join("app.rc");
    let res_path = out.join("app.res");
    let ico_escaped = ico_path.to_string_lossy().replace('\\', "/");
    let version_display = format!("{}.0", env!("CARGO_PKG_VERSION"));
    let version_commas = version_display.replace('.', ",");
    let rc_content = format!(
        r#"1 ICON "{ico_escaped}"
1 VERSIONINFO
FILEVERSION {version_commas}
PRODUCTVERSION {version_commas}
FILEFLAGSMASK 0x3fL
FILEFLAGS 0x0L
FILEOS 0x40004L
FILETYPE 0x1L
FILESUBTYPE 0x0L
BEGIN
    BLOCK "StringFileInfo"
    BEGIN
        BLOCK "040904b0"
        BEGIN
            VALUE "CompanyName", "DR.AD (AD Studio) - AboElsid\0"
            VALUE "FileDescription", "AD Quran - Native Quran & Islamic Podcasts Player\0"
            VALUE "FileVersion", "{version_display}\0"
            VALUE "InternalName", "AD-Quran\0"
            VALUE "LegalCopyright", "Copyright (C) 2026 DR.AD (AD Studio) - AboElsid | discord.gg/QJC8KWZ6F6\0"
            VALUE "OriginalFilename", "AD-Quran.exe\0"
            VALUE "ProductName", "AD Quran\0"
            VALUE "ProductVersion", "{version_display}\0"
        END
    END
    BLOCK "VarFileInfo"
    BEGIN
        VALUE "Translation", 0x409, 1200
    END
END
"#
    );

    if std::fs::write(&rc_path, rc_content).is_ok() {
        let status = std::process::Command::new("windres")
            .args([rc_path.to_str().unwrap(), "-O", "coff", "-o", res_path.to_str().unwrap()])
            .status();
        if matches!(status, Ok(s) if s.success()) {
            println!("cargo:rustc-link-arg={}", res_path.display());
            return;
        }
    }

    // Fallback to winres for MSVC toolchains
    let mut res = winres::WindowsResource::new();
    res.set_icon(ico_path.to_str().unwrap());
    res.set("ProductName", "AD Quran");
    res.set("FileDescription", "AD Quran - Native Quran & Islamic Podcasts Player");
    res.set("CompanyName", "DR.AD (AD Studio) - AboElsid");
    res.set("LegalCopyright", "Copyright (C) 2026 DR.AD (AD Studio) - AboElsid | discord.gg/QJC8KWZ6F6");
    res.set("OriginalFilename", "AD-Quran.exe");
    res.set("InternalName", "AD-Quran");
    let _ = res.compile();
}
