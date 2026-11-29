use eframe::egui::{self, ColorImage, TextureHandle, TextureOptions, Vec2};
use resvg::{tiny_skia, usvg};
use std::collections::HashMap;
use std::sync::Arc;

const QURAN_FONT_BYTES: &[u8] = include_bytes!("ui/quran_font.ttf");

/// Converts ASCII digits to Eastern Arabic-Indic digits (٠١٢٣٤٥٦٧٨٩) for Mushaf verse markers.
pub fn to_arabic_digits(n: usize) -> String {
    n.to_string()
        .chars()
        .map(|c| match c {
            '0'..='9' => char::from_u32(0x0660 + (c as u32 - '0' as u32)).unwrap_or(c),
            _ => c,
        })
        .collect()
}

/// Prevents Amiri Quran's `ٱ + ل + ك` kerning collision (e.g. `ٱلْكِتَٰبُ`) without touching `ٱللَّهِ`.
fn fix_alef_lam_kaf(s: &str) -> String {
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len() + 8);
    let mut i = 0;
    while i < chars.len() {
        out.push(chars[i]);
        if chars[i] == '\u{0671}' && i + 1 < chars.len() && chars[i + 1] == '\u{0644}' {
            // Look past any harakat after ل to see if the next base letter is ك (U+0643)
            let mut j = i + 2;
            while j < chars.len()
                && matches!(
                    chars[j],
                    '\u{0610}'..='\u{061A}'
                        | '\u{064B}'..='\u{065F}'
                        | '\u{0670}'
                        | '\u{06D6}'..='\u{06ED}'
                )
            {
                j += 1;
            }
            if j < chars.len() && chars[j] == '\u{0643}' {
                out.push('\u{200C}');
            }
        }
        i += 1;
    }
    out
}

fn xml_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(c),
        }
    }
    out
}

fn base_char_count(s: &str) -> usize {
    s.chars()
        .filter(|&c| {
            !matches!(
                c,
                '\u{0610}'..='\u{061A}'
                    | '\u{064B}'..='\u{065F}'
                    | '\u{0670}'
                    | '\u{06D6}'..='\u{06ED}'
            )
        })
        .count()
}

/// Wraps Uthmani Quran text into balanced logical lines based on base-letter count & target width.
pub fn wrap_mushaf_lines(text: &str, font_size: f32, max_w: f32) -> Vec<String> {
    // Average advance width per Arabic base letter in Amiri Quran is ~0.46 * font_size
    let max_chars = ((max_w / (font_size * 0.48)).floor() as usize).max(16);
    let mut lines = Vec::new();
    for paragraph in text.lines() {
        if paragraph.trim().is_empty() {
            if !lines.is_empty() {
                lines.push(String::new());
            }
        } else {
            wrap_mushaf_paragraph(paragraph, max_chars, &mut lines);
        }
    }
    lines
}

fn wrap_mushaf_paragraph(text: &str, max_chars: usize, lines: &mut Vec<String>) {
    let mut cur = String::new();
    let mut cur_len = 0usize;

    for word in text.split_whitespace() {
        let wlen = base_char_count(word).max(1);
        if cur_len > 0 && cur_len + 1 + wlen > max_chars {
            lines.push(cur);
            cur = word.to_string();
            cur_len = wlen;
        } else {
            if !cur.is_empty() {
                cur.push(' ');
                cur_len += 1;
            }
            cur.push_str(word);
            cur_len += wlen;
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
}

/// HarfBuzz-powered (via `resvg` + `Amiri Quran`) Uthmani Mushaf text renderer with GPU texture cache.
pub struct MushafRenderer {
    opts: usvg::Options<'static>,
    family: String,
    cache: HashMap<String, (TextureHandle, Vec2)>,
    verse_layouts: HashMap<(usize, usize, u32, u32), Arc<[String]>>,
}

impl MushafRenderer {
    pub fn new() -> Self {
        let mut db = usvg::fontdb::Database::new();
        db.load_font_data(QURAN_FONT_BYTES.to_vec());
        let family = db
            .faces()
            .next()
            .and_then(|f| f.families.first().map(|(name, _)| name.clone()))
            .unwrap_or_else(|| "Amiri Quran".to_string());
        let mut opts = usvg::Options::default();
        opts.fontdb = Arc::new(db);
        opts.font_family = family.clone();
        Self {
            opts,
            family,
            cache: HashMap::new(),
            verse_layouts: HashMap::new(),
        }
    }

    /// Renders multi-line Uthmani Arabic text in pure white (so caller can tint smoothly at 60 FPS).
    pub fn render_block(
        &mut self,
        ctx: &egui::Context,
        key: &str,
        text: &str,
        font_size: f32,
        max_w: f32,
        align_center: bool,
    ) -> Option<(egui::TextureId, Vec2)> {
        self.render_with_layout(ctx, key, font_size, max_w, align_center, |width| {
            wrap_mushaf_lines(text, font_size, width - 12.0)
        })
    }

    pub fn reading_lines(
        &mut self,
        verse: (usize, usize),
        text: &str,
        font_size: f32,
        width: f32,
    ) -> Arc<[String]> {
        let key = (verse.0, verse.1, font_size.to_bits(), width.to_bits());
        if let Some(lines) = self.verse_layouts.get(&key) {
            return Arc::clone(lines);
        }
        let lines: Arc<[String]> = self.wrap_by_glyph_width(text, font_size, width).into();
        if self.verse_layouts.len() >= 1536 {
            self.verse_layouts.clear();
        }
        self.verse_layouts.insert(key, Arc::clone(&lines));
        lines
    }

    pub fn render_reading_verse(
        &mut self,
        ctx: &egui::Context,
        verse: (usize, usize),
        lines: &[String],
        font_size: f32,
        width: f32,
    ) -> Option<(egui::TextureId, Vec2)> {
        let key = format!("reading_{}_{}", verse.0, verse.1);
        self.render_with_layout(ctx, &key, font_size, width, false, |_| lines)
    }

    fn wrap_by_glyph_width(&self, text: &str, font_size: f32, width: f32) -> Vec<String> {
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        if text.is_empty() {
            return Vec::new();
        }
        if self.line_fits(&text, font_size, width) {
            return vec![text];
        }

        let word_ends: Vec<_> = text
            .match_indices(' ')
            .filter_map(|(index, _)| {
                // Keep standalone Quranic pause marks with the word before them.
                let mark_follows =
                    text[index + 1..].starts_with(|ch| matches!(ch, '\u{06D6}'..='\u{06ED}'));
                (!mark_follows).then_some(index)
            })
            .chain(std::iter::once(text.len()))
            .collect();
        let mut lines = Vec::new();
        let mut start = 0;
        let mut remaining = word_ends.as_slice();
        while !remaining.is_empty() {
            let count = remaining
                .partition_point(|&end| self.line_fits(&text[start..end], font_size, width))
                .max(1);
            let end = remaining[count - 1];
            lines.push(text[start..end].to_owned());
            start = end + 1;
            remaining = &remaining[count..];
        }
        lines
    }

    fn line_fits(&self, line: &str, font_size: f32, width: f32) -> bool {
        let Some(tree) = self.text_tree(&[line], font_size, width, false) else {
            return false;
        };
        tree.root().children().iter().all(|node| {
            let bounds = match node {
                usvg::Node::Text(text) => text.flattened().abs_bounding_box(),
                _ => node.abs_bounding_box(),
            };
            bounds.left() >= 4.0 && bounds.right() <= width - 1.0
        })
    }

    fn render_with_layout<L: AsRef<[String]>>(
        &mut self,
        ctx: &egui::Context,
        key: &str,
        font_size: f32,
        max_w: f32,
        align_center: bool,
        layout: impl FnOnce(f32) -> L,
    ) -> Option<(egui::TextureId, Vec2)> {
        let width_bucket = ((max_w / 24.0).round() as i32 * 24).max(160) as f32;
        let cache_key = format!(
            "{}|{}|{}|{}",
            key,
            width_bucket as u32,
            font_size.to_bits(),
            align_center as u8
        );
        if let Some((tex, sz)) = self.cache.get(&cache_key) {
            return Some((tex.id(), *sz));
        }

        let lines = layout(width_bucket);
        let lines = lines.as_ref();
        if lines.is_empty() {
            return None;
        }

        let (rgba, w, h, logical_sz) =
            self.rasterize_lines(lines, font_size, width_bucket, align_center)?;
        let cimg = ColorImage::from_rgba_premultiplied([w as usize, h as usize], &rgba);
        let tex = ctx.load_texture(&cache_key, cimg, TextureOptions::LINEAR);
        let tid = tex.id();
        if self.cache.len() > 450 {
            self.cache.clear();
        }
        self.cache.insert(cache_key, (tex, logical_sz));
        Some((tid, logical_sz))
    }

    fn rasterize_lines(
        &self,
        lines: &[String],
        font_size: f32,
        width: f32,
        align_center: bool,
    ) -> Option<(Vec<u8>, u32, u32, Vec2)> {
        let tree = self.text_tree(lines, font_size, width, align_center)?;
        let height = tree.size().height();

        // Render at 1.5x–2x supersampling for razor-sharp Arabic diacritics
        let scale = 1.75_f32;
        let pw = (width * scale).ceil().max(1.0) as u32;
        let ph = (height * scale).ceil().max(1.0) as u32;
        let mut pixmap = tiny_skia::Pixmap::new(pw, ph)?;
        let ts = tiny_skia::Transform::from_scale(scale, scale);
        resvg::render(&tree, ts, &mut pixmap.as_mut());

        Some((pixmap.take(), pw, ph, Vec2::new(width, height)))
    }

    fn text_tree(
        &self,
        lines: &[impl AsRef<str>],
        font_size: f32,
        width: f32,
        align_center: bool,
    ) -> Option<usvg::Tree> {
        let line_h = font_size * 2.15;
        let pad_top = font_size * 0.45;
        let pad_bot = font_size * 0.55;
        let height = pad_top + lines.len() as f32 * line_h + pad_bot;
        let (anchor, x_pos) = if align_center {
            ("middle", width * 0.5)
        } else {
            ("end", width - 4.0)
        };

        let mut svg = String::with_capacity(512 + lines.len() * 128);
        svg.push_str(&format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{width:.1}" height="{height:.1}" viewBox="0 0 {width:.1} {height:.1}">"#,
        ));
        for (i, line) in lines.iter().enumerate() {
            let y = pad_top + font_size * 1.15 + i as f32 * line_h;
            // Enforce strict RTL paragraph embedding + prevent Amiri Quran ٱلْك kerning overlap
            let fixed = fix_alef_lam_kaf(line.as_ref());
            let escaped = xml_escape(&fixed);
            svg.push_str(&format!(
                r#"<text x="{x_pos:.1}" y="{y:.1}" fill="white" font-family="{fam}" font-size="{font_size:.1}" text-anchor="{anchor}" direction="rtl">&#x200F;{escaped}&#x200F;</text>"#,
                fam = self.family,
            ));
        }
        svg.push_str("</svg>");

        usvg::Tree::from_str(&svg, &self.opts).ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reading_uses_one_line_when_the_shaped_verse_fits() {
        let renderer = MushafRenderer::new();
        let verses = [
            "خَتَمَ ٱللَّهُ عَلَىٰ قُلُوبِهِمْ وَعَلَىٰ سَمْعِهِمْ ۖ وَعَلَىٰٓ أَبْصَـٰرِهِمْ غِشَـٰوَةٌ ۖ وَلَهُمْ عَذَابٌ عَظِيمٌ",
            "وَمِنَ ٱلنَّاسِ مَن يَقُولُ ءَامَنَّا بِٱللَّهِ وَبِٱلْيَوْمِ ٱلْـَٔاخِرِ وَمَا هُم بِمُؤْمِنِينَ",
        ];
        for verse in verses {
            for (width, single_line) in [(480.0, false), (1032.0, true)] {
                let lines = renderer.wrap_by_glyph_width(verse, 42.0, width);
                assert_eq!(lines.len() == 1, single_line, "{width}: {lines:?}");
                assert_eq!(lines.join(" "), verse);
                assert!(lines
                    .iter()
                    .all(|line| renderer.line_fits(line, 42.0, width)));
                let (rgba, pixel_width, _, _) = renderer
                    .rasterize_lines(&lines, 42.0, width, false)
                    .unwrap();
                assert!(rgba.chunks_exact(4).any(|pixel| pixel[3] > 20));
                assert!(rgba
                    .chunks_exact(pixel_width as usize * 4)
                    .all(|row| { row[3] == 0 && row[row.len() - 1] == 0 }));
            }
        }
    }

    #[test]
    fn renders_uthmani_basmalah_with_harfbuzz_tashkeel() {
        let mr = MushafRenderer::new();
        let lines = vec!["بِسْمِ ٱللَّهِ ٱلرَّحْمَٰنِ ٱلرَّحِيمِ".to_string()];
        let (rgba, w, h, _) = mr
            .rasterize_lines(&lines, 32.0, 600.0, true)
            .expect("should rasterize Uthmani Basmalah");
        assert!(w > 0 && h > 0);
        let non_empty_pixels = rgba.chunks_exact(4).filter(|px| px[3] > 20).count();
        assert!(
            non_empty_pixels > 500,
            "expected visible rendered glyphs, got {} pixels",
            non_empty_pixels
        );
    }

    #[test]
    fn renders_azkar_from_each_category_without_clipping() {
        use crate::data::{
            AZKAR_AFTER_PRAYER, AZKAR_BEDTIME, AZKAR_DAILY, AZKAR_EVENING, AZKAR_MORNING,
        };

        let renderer = MushafRenderer::new();
        for (width, font_size) in [(240.0, 23.0), (696.0, 28.0)] {
            for zikr in [
                AZKAR_MORNING,
                AZKAR_EVENING,
                AZKAR_AFTER_PRAYER,
                AZKAR_BEDTIME,
                AZKAR_DAILY,
            ]
            .into_iter()
            .flatten()
            {
                let lines = wrap_mushaf_lines(zikr.text, font_size, width - 12.0);
                let (rgba, raster_width, _, _) = renderer
                    .rasterize_lines(&lines, font_size, width, true)
                    .expect("zikr text should rasterize");
                assert!(rgba.chunks_exact(4).any(|pixel| pixel[3] > 20));
                assert!(
                    rgba.chunks_exact(raster_width as usize * 4)
                        .all(|row| { row[3] == 0 && row[row.len() - 1] == 0 }),
                    "text reaches the edge at width {width}: {}",
                    zikr.text
                );
            }
        }
    }
}
