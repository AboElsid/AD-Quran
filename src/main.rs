#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio;
mod azkar;
mod data;
mod discord;
mod location;
mod mushaf;
mod prayer;
#[cfg(windows)]
mod prayer_taskbar;
mod prayer_view;
#[cfg(windows)]
mod tray;
mod updater;

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

use eframe::egui::{
    self, pos2, vec2, Align, Align2, Color32, CursorIcon, FontData, FontDefinitions, FontFamily, FontId, Id, Layout,
    Margin, Mesh, Painter, Pos2, Rect, Rounding, Sense, Shadow, Shape, Stroke, Vec2,
};

use audio::AudioEngine;
use data::{
    ar, ar_count, cache_root, clear_offline_audio, export_backup, fetch_ayat_timing, fetch_podcast_episodes,
    fetch_surah_ayahs, format_size_mb, import_backup, load_liked, load_liked_episodes, load_progress, load_settings,
    offline_audio_bytes, save_liked, save_liked_episodes, save_progress, save_settings, surah_cover, temp_cache_bytes,
    AppSettings, AyahItem, AyahTiming, BackupBundle, Episode, ImageStore, LastPlayback, LikedEpisode, LikedItem, SavedTrack, PODCASTS, RECITERS,
    SURAHS,
};

const FONT_BYTES: &[u8] = include_bytes!("ui/font.ttf");
const LOGO_SVG: &[u8] = include_bytes!("../quran-logo.svg");
const GEOMETRIC_PATTERN: &[u8] = include_bytes!("ui/geometric-pattern.png");

// ───────────────────────────── Palette ─────────────────────────────
const BG: Color32 = Color32::from_rgb(9, 9, 11);
const SURFACE: Color32 = Color32::from_rgb(14, 14, 17);
const CARD: Color32 = Color32::from_rgb(22, 22, 26);
const CARD_HI: Color32 = Color32::from_rgb(34, 34, 40);
const GOLD: Color32 = Color32::from_rgb(225, 29, 38);
const GOLD_HI: Color32 = Color32::from_rgb(255, 62, 72);
const WINE: Color32 = Color32::from_rgb(90, 12, 18);
const ROSE: Color32 = Color32::from_rgb(225, 29, 38);
const TEXT: Color32 = Color32::from_rgb(245, 245, 247);
const MUTED: Color32 = Color32::from_rgb(154, 154, 164);
const INK: Color32 = Color32::from_rgb(255, 255, 255);

// ───────────────────────────── Text helpers ─────────────────────────────
thread_local! {
    static AR_CACHE: RefCell<HashMap<String, String>> = RefCell::new(HashMap::new());
}

/// Cached Arabic shaping (reshape + bidi) so we don't redo it every frame.
fn a(s: &str) -> String {
    AR_CACHE.with(|c| {
        if let Some(v) = c.borrow().get(s) {
            return v.clone();
        }
        let v = ar(s);
        if c.borrow().len() < 4000 {
            c.borrow_mut().insert(s.to_string(), v.clone());
        }
        v
    })
}

/// Paint (shaped) Arabic text anchored at `pos`. Truncates logically with "…" if wider than `max_w`.
fn txt(p: &Painter, pos: Pos2, al: Align2, s: &str, size: f32, col: Color32, max_w: f32) -> Rect {
    let font = FontId::proportional(size);
    let mut g = p.layout_no_wrap(a(s), font.clone(), col);
    if g.size().x > max_w {
        let mut chars: Vec<char> = s.chars().collect();
        while g.size().x > max_w && chars.len() > 1 {
            chars.pop();
            let cand: String = chars.iter().collect::<String>() + "…";
            g = p.layout_no_wrap(a(&cand), font.clone(), col);
        }
    }
    let rect = al.anchor_size(pos, g.size());
    p.galley(rect.min, g, col);
    rect
}

thread_local! {
    static WRAP_CACHE: RefCell<HashMap<(u64, u32, u32, bool), Vec<String>>> = RefCell::new(HashMap::new());
}

fn hash_str_fast(s: &str) -> u64 {
    let mut h: u64 = 14695981039346656037;
    for b in s.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(1099511628211);
    }
    h
}

/// Wraps text into lines that fit within `max_w` (cached per width bucket so 60 FPS scrolling has zero lag).
fn wrap_lines(p: &Painter, text: &str, size: f32, max_w: f32, shape_ar: bool) -> Vec<String> {
    let w_bucket = ((max_w / 16.0).round() as u32) * 16;
    let key = (hash_str_fast(text), w_bucket, (size * 10.0) as u32, shape_ar);
    if let Some(cached) = WRAP_CACHE.with(|c| c.borrow().get(&key).cloned()) {
        return cached;
    }
    let font = FontId::proportional(size);
    let mut lines = Vec::new();
    let mut cur = String::new();
    for word in text.split_whitespace() {
        let cand = if cur.is_empty() {
            word.to_string()
        } else {
            format!("{} {}", cur, word)
        };
        let shaped = if shape_ar { a(&cand) } else { cand.clone() };
        let w = p.layout_no_wrap(shaped, font.clone(), TEXT).size().x;
        if w > max_w && !cur.is_empty() {
            lines.push(cur);
            cur = word.to_string();
        } else {
            cur = cand;
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    WRAP_CACHE.with(|c| {
        let mut m = c.borrow_mut();
        if m.len() > 2500 {
            m.clear();
        }
        m.insert(key, lines.clone());
    });
    lines
}

fn mix(x: Color32, y: Color32, t: f32) -> Color32 {
    x.lerp_to_gamma(y, t.clamp(0.0, 1.0))
}

fn fmt_time(s: u64) -> String {
    format!("{}:{:02}", s / 60, s % 60)
}

// ───────────────────────────── Interaction helpers ─────────────────────────────
fn click(ui: &egui::Ui, rect: Rect, key: impl std::hash::Hash) -> egui::Response {
    ui.interact(rect, ui.id().with(key), Sense::click()).on_hover_cursor(CursorIcon::PointingHand)
}

fn text_link(ui: &egui::Ui, rect: Rect, key: impl std::hash::Hash, hint: &str) -> bool {
    let response = click(ui, rect.expand2(vec2(3.0, 1.0)), key).on_hover_text(a(hint));
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, hint));
    if response.hovered() || response.has_focus() {
        ui.painter().line_segment([rect.left_bottom(), rect.right_bottom()], Stroke::new(1.0_f32, MUTED));
    }
    response.clicked()
}

/// Smooth 0→1 hover animation.
fn hov(ui: &egui::Ui, r: &egui::Response) -> f32 {
    ui.ctx().animate_bool_with_time(r.id.with("hov"), r.hovered(), 0.14)
}

// ───────────────────────────── Drawing primitives ─────────────────────────────
fn rr_points(rect: Rect, r: f32) -> Vec<Pos2> {
    let r = r.min(rect.width() / 2.0).min(rect.height() / 2.0);
    let seg = 8;
    let corners = [
        (rect.right() - r, rect.top() + r, -90.0_f32),
        (rect.right() - r, rect.bottom() - r, 0.0),
        (rect.left() + r, rect.bottom() - r, 90.0),
        (rect.left() + r, rect.top() + r, 180.0),
    ];
    let mut v = Vec::with_capacity(4 * (seg + 1));
    for (cx, cy, start) in corners {
        for i in 0..=seg {
            let ang = (start + 90.0 * i as f32 / seg as f32).to_radians();
            v.push(pos2(cx + r * ang.cos(), cy + r * ang.sin()));
        }
    }
    v
}

/// Rounded rectangle filled with a *linear* gradient (colour is computed per vertex).
fn rounded_grad(p: &Painter, rect: Rect, r: f32, f: impl Fn(Pos2) -> Color32) {
    let pts = rr_points(rect, r);
    let mut m = Mesh::default();
    m.colored_vertex(rect.center(), f(rect.center()));
    for q in &pts {
        m.colored_vertex(*q, f(*q));
    }
    let n = pts.len() as u32;
    for i in 0..n {
        m.add_triangle(0, 1 + i, 1 + (i + 1) % n);
    }
    p.add(Shape::mesh(m));
}

fn fan(p: &Painter, c: Pos2, pts: &[Pos2], col: Color32) {
    let mut m = Mesh::default();
    m.colored_vertex(c, col);
    for q in pts {
        m.colored_vertex(*q, col);
    }
    let n = pts.len() as u32;
    for i in 0..n {
        m.add_triangle(0, 1 + i, 1 + (i + 1) % n);
    }
    p.add(Shape::mesh(m));
}

fn star8(p: &Painter, c: Pos2, s: f32, stroke: Stroke) {
    p.rect_stroke(Rect::from_center_size(c, Vec2::splat(s * 2.0)), Rounding::ZERO, stroke);
    let d = s * 1.414;
    p.add(Shape::closed_line(
        vec![pos2(c.x, c.y - d), pos2(c.x + d, c.y), pos2(c.x, c.y + d), pos2(c.x - d, c.y)],
        stroke,
    ));
}

fn paint_geometric_pattern(painter: &Painter, area: Rect, texture: egui::TextureId) {
    let height = area.height().min(440.0);
    let mut mesh = Mesh::with_texture(texture);
    for (row, alpha) in [5, 3, 2, 1, 0].into_iter().enumerate() {
        let offset = height * row as f32 / 4.0;
        let color = Color32::from_rgba_premultiplied(alpha, alpha, alpha, alpha);
        let y = area.top() + offset;
        let v = offset / 146.0;
        mesh.vertices.extend([
            egui::epaint::Vertex {
                pos: pos2(area.left(), y),
                uv: pos2(-area.width() / 252.0, v),
                color,
            },
            egui::epaint::Vertex { pos: pos2(area.right(), y), uv: pos2(0.0, v), color },
        ]);
        if row > 0 {
            let i = (row as u32 - 1) * 2;
            mesh.add_triangle(i, i + 1, i + 2);
            mesh.add_triangle(i + 1, i + 3, i + 2);
        }
    }
    painter.add(Shape::mesh(mesh));
}

fn arc(p: &Painter, c: Pos2, rad: f32, a0: f32, a1: f32, st: Stroke) {
    let pts: Vec<Pos2> = (0..=14)
        .map(|i| {
            let ang = (a0 + (a1 - a0) * i as f32 / 14.0).to_radians();
            pos2(c.x + rad * ang.cos(), c.y + rad * ang.sin())
        })
        .collect();
    p.add(Shape::line(pts, st));
}

// ───────────────────────────── Icons (all vector, no icon font needed) ─────────────────────────────
fn ic_play(p: &Painter, c: Pos2, s: f32, col: Color32) {
    let pts = vec![pos2(c.x - 0.30 * s, c.y - 0.46 * s), pos2(c.x - 0.30 * s, c.y + 0.46 * s), pos2(c.x + 0.50 * s, c.y)];
    p.add(Shape::convex_polygon(pts, col, Stroke::new(s * 0.12, col)));
}

fn ic_pause(p: &Painter, c: Pos2, s: f32, col: Color32) {
    for dx in [-0.22_f32, 0.22] {
        p.rect_filled(Rect::from_center_size(pos2(c.x + dx * s, c.y), vec2(0.24 * s, 0.9 * s)), s * 0.06, col);
    }
}

fn ic_skip(p: &Painter, c: Pos2, s: f32, col: Color32, next: bool) {
    let d = if next { 1.0 } else { -1.0 };
    let tri = vec![
        pos2(c.x - d * 0.42 * s, c.y - 0.42 * s),
        pos2(c.x - d * 0.42 * s, c.y + 0.42 * s),
        pos2(c.x + d * 0.34 * s, c.y),
    ];
    p.add(Shape::convex_polygon(tri, col, Stroke::new(s * 0.1, col)));
    p.rect_filled(
        Rect::from_center_size(pos2(c.x + d * 0.46 * s, c.y), vec2(0.12 * s, 0.84 * s)),
        s * 0.04,
        col,
    );
}

fn ic_repeat(p: &Painter, c: Pos2, s: f32, col: Color32) {
    let w = s * 0.46;
    let h = s * 0.28;
    let st = Stroke::new(s * 0.09 + 0.4, col);
    let ah = s * 0.15;
    p.add(Shape::line(vec![pos2(c.x - w, c.y), pos2(c.x - w, c.y - h), pos2(c.x + w - ah, c.y - h)], st));
    p.add(Shape::convex_polygon(
        vec![pos2(c.x + w, c.y - h), pos2(c.x + w - ah * 1.6, c.y - h - ah), pos2(c.x + w - ah * 1.6, c.y - h + ah)],
        col,
        Stroke::NONE,
    ));
    p.add(Shape::line(vec![pos2(c.x + w, c.y), pos2(c.x + w, c.y + h), pos2(c.x - w + ah, c.y + h)], st));
    p.add(Shape::convex_polygon(
        vec![pos2(c.x - w, c.y + h), pos2(c.x - w + ah * 1.6, c.y + h - ah), pos2(c.x - w + ah * 1.6, c.y + h + ah)],
        col,
        Stroke::NONE,
    ));
}

fn ic_heart(p: &Painter, c: Pos2, s: f32, col: Color32, filled: bool) {
    let curves = [
        [(0.0, -0.23), (-0.21, -0.53), (-0.49, -0.38), (-0.49, -0.12)],
        [(-0.49, -0.12), (-0.49, 0.09), (-0.23, 0.26), (0.0, 0.43)],
        [(0.0, 0.43), (0.23, 0.26), (0.49, 0.09), (0.49, -0.12)],
        [(0.49, -0.12), (0.49, -0.38), (0.21, -0.53), (0.0, -0.23)],
    ];
    let mut outline = Vec::with_capacity(32);
    for curve in curves {
        let points = curve.map(|(x, y)| c + vec2(x, y) * s);
        let curve = egui::epaint::CubicBezierShape::from_points_stroke(
            points, false, Color32::TRANSPARENT, Stroke::NONE,
        );
        let mut segment = curve.flatten(Some(0.15));
        segment.pop();
        outline.extend(segment);
    }
    if filled {
        fan(p, c, &outline, col);
    }
    let width = if filled { 0.65 } else { (s * 0.085).max(1.4) };
    p.add(Shape::closed_line(outline, Stroke::new(width, col)));
}

fn ic_sparkle(p: &Painter, c: Pos2, s: f32, col: Color32, filled: bool) {
    let pts: Vec<Pos2> = (0..8)
        .map(|i| {
            let r = if i % 2 == 0 { s * 0.5 } else { s * 0.14 };
            let ang = (i as f32 * 45.0 - 90.0).to_radians();
            pos2(c.x + r * ang.cos(), c.y + r * ang.sin())
        })
        .collect();
    if filled {
        fan(p, c, &pts, col);
    }
    p.add(Shape::closed_line(pts, Stroke::new(1.4_f32, col)));
}

fn ic_lyrics(p: &Painter, c: Pos2, s: f32, col: Color32) {
    let stroke = Stroke::new((s * 0.085).max(1.4), col);
    p.rect_stroke(Rect::from_center_size(c, vec2(0.78, 0.94) * s), s * 0.12, stroke);
    for (y, left) in [(-0.20, -0.20), (0.0, -0.20), (0.20, -0.05)] {
        p.line_segment([c + vec2(left, y) * s, c + vec2(0.20, y) * s], stroke);
    }
}

fn ic_volume(p: &Painter, c: Pos2, s: f32, col: Color32, vol: f32, muted: bool) {
    p.rect_filled(
        Rect::from_min_max(pos2(c.x - 0.5 * s, c.y - 0.17 * s), pos2(c.x - 0.24 * s, c.y + 0.17 * s)),
        1.5,
        col,
    );
    p.add(Shape::convex_polygon(
        vec![pos2(c.x - 0.26 * s, c.y - 0.17 * s), pos2(c.x, c.y - 0.42 * s), pos2(c.x, c.y + 0.42 * s), pos2(c.x - 0.26 * s, c.y + 0.17 * s)],
        col,
        Stroke::NONE,
    ));
    let st = Stroke::new(s * 0.075 + 0.5, col);
    if muted || vol <= 0.0 {
        p.line_segment([pos2(c.x + 0.14 * s, c.y - 0.2 * s), pos2(c.x + 0.46 * s, c.y + 0.2 * s)], st);
        p.line_segment([pos2(c.x + 0.14 * s, c.y + 0.2 * s), pos2(c.x + 0.46 * s, c.y - 0.2 * s)], st);
    } else {
        let ctr = pos2(c.x + 0.02 * s, c.y);
        arc(p, ctr, 0.24 * s, -48.0, 48.0, st);
        if vol > 0.35 {
            arc(p, ctr, 0.44 * s, -48.0, 48.0, st);
        }
    }
}

fn ic_home(p: &Painter, c: Pos2, s: f32, col: Color32) {
    let point = |x, y| c + vec2(x, y) * s;
    let stroke = Stroke::new((s * 0.085).max(1.4), col);
    p.add(Shape::line(vec![point(-0.46, -0.06), point(0.0, -0.44), point(0.46, -0.06)], stroke));
    p.add(Shape::line(vec![
        point(-0.34, -0.15), point(-0.34, 0.37), point(-0.11, 0.37),
        point(-0.11, 0.09), point(0.11, 0.09), point(0.11, 0.37),
        point(0.34, 0.37), point(0.34, -0.15),
    ], stroke));
}

fn ic_search(p: &Painter, c: Pos2, s: f32, col: Color32) {
    let stroke = Stroke::new((s * 0.085).max(1.4), col);
    p.circle_stroke(c + vec2(-0.10, -0.10) * s, 0.30 * s, stroke);
    p.line_segment([c + vec2(0.12, 0.12) * s, c + vec2(0.40, 0.40) * s], stroke);
}

fn ic_eq(p: &Painter, c: Pos2, time: f64, col: Color32) {
    for i in 0..3 {
        let h = 6.0 + 11.0 * (0.5 + 0.5 * ((time * 5.5) as f32 + i as f32 * 1.9).sin());
        let x = c.x + (i as f32 - 1.0) * 6.0;
        p.rect_filled(Rect::from_min_max(pos2(x - 1.7, c.y + 8.0 - h), pos2(x + 1.7, c.y + 8.0)), 1.5, col);
    }
}

// ───────────────────────────── Widgets ─────────────────────────────
fn icon_btn(ui: &mut egui::Ui, center: Pos2, size: f32, key: &str, f: impl FnOnce(&Painter, Pos2, f32)) -> egui::Response {
    let rect = Rect::from_center_size(center, Vec2::splat(size));
    let r = click(ui, rect, key);
    let t = hov(ui, &r);
    f(ui.painter(), center, t);
    r
}

/// Filled pill button placed absolutely, right edge at `right`. Returns (response, left edge).
fn pill_abs(ui: &mut egui::Ui, right: f32, cy: f32, label: &str, filled: bool, play: bool) -> (egui::Response, f32) {
    let p = ui.painter().clone();
    let fg = if filled { INK } else { TEXT };
    let g = p.layout_no_wrap(a(label), FontId::proportional(15.0), fg);
    let gs = g.size();
    let iw = if play { 26.0 } else { 0.0 };
    let (w, h) = (gs.x + 44.0 + iw, 44.0);
    let rect = Rect::from_min_size(pos2(right - w, cy - h / 2.0), vec2(w, h));
    let resp = click(ui, rect, ("pill", label));
    let t = hov(ui, &resp);
    let rv = rect.expand(1.5 * t);
    if filled {
        p.add(Shadow { offset: vec2(0.0, 6.0), blur: 18.0, spread: 0.0, color: GOLD.gamma_multiply(0.30 * t) }.as_shape(rv, Rounding::same(h / 2.0)));
        p.rect_filled(rv, h / 2.0, mix(GOLD, GOLD_HI, t));
    } else {
        p.rect_filled(rv, h / 2.0, Color32::from_white_alpha((14.0 + 18.0 * t) as u8));
        p.rect_stroke(rv, h / 2.0, Stroke::new(1.0_f32, Color32::from_white_alpha(46)));
    }
    let mut xr = rect.right() - 22.0;
    if play {
        ic_play(&p, pos2(xr - 7.0, cy), 14.0, fg);
        xr -= 26.0;
    }
    p.galley(pos2(xr - gs.x, cy - gs.y / 2.0), g, fg);
    (resp, rect.left())
}

fn nav_item(ui: &egui::Ui, rect: Rect, label: &str, active: bool) -> egui::Response {
    let resp = click(ui, rect, ("nav", label));
    resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, active, label));
    let hover = hov(ui, &resp).max(if resp.has_focus() { 1.0 } else { 0.0 });
    let selected = ui.ctx().animate_bool_with_time(resp.id.with("selected"), active, 0.16);
    let hover_fill = Color32::from_rgb(42, 36, 42).gamma_multiply(hover);
    let selected_fill = mix(Color32::from_rgb(79, 31, 42), Color32::from_rgb(96, 37, 49), hover);
    let fill = mix(hover_fill, selected_fill, selected);
    let col = mix(mix(Color32::from_rgb(193, 186, 192), TEXT, hover), Color32::from_rgb(255, 221, 225), selected);
    ui.painter().rect_filled(rect, rect.height() * 0.5, fill);
    txt(ui.painter(), rect.center(), Align2::CENTER_CENTER, label, 15.0, col, rect.width());
    resp
}

fn app_menu_row(
    ui: &mut egui::Ui,
    label: &str,
    enabled: Option<bool>,
    icon: impl FnOnce(&Painter, Pos2, Color32),
) -> bool {
    let (rect, _) = ui.allocate_exact_size(vec2(248.0, 38.0), Sense::hover());
    let resp = click(ui, rect, ("app_menu_row", label));
    resp.widget_info(|| match enabled {
        Some(on) => egui::WidgetInfo::selected(egui::WidgetType::Checkbox, true, on, label),
        None => egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label),
    });
    let hover = hov(ui, &resp).max(if resp.has_focus() { 1.0 } else { 0.0 });
    let p = ui.painter();
    p.rect_filled(rect, 10.0, Color32::from_rgb(55, 44, 52).gamma_multiply(hover));
    let cy = rect.center().y;
    let icon_pos = pos2(rect.right() - 20.0, cy);
    icon(p, icon_pos, mix(MUTED, TEXT, hover));
    txt(p, pos2(rect.right() - 39.0, cy), Align2::RIGHT_CENTER, label, 15.0, TEXT, 162.0);

    if let Some(on) = enabled {
        let track = Rect::from_center_size(pos2(rect.left() + 26.0, cy), vec2(30.0, 17.0));
        let t = ui.ctx().animate_bool_with_time(resp.id.with("on"), on, 0.14);
        p.rect_filled(track, 8.5, mix(Color32::from_rgb(71, 61, 69), WINE, t));
        p.circle_filled(pos2(track.right() - 8.5 - 13.0 * t, cy), 5.5, mix(MUTED, GOLD_HI, t));
    }
    resp.clicked()
}

/// Chip used for filters.
fn chip(ui: &mut egui::Ui, label: &str, active: bool) -> egui::Response {
    let p = ui.painter().clone();
    let g = p.layout_no_wrap(a(label), FontId::proportional(14.0), TEXT);
    let sz = g.size() + vec2(32.0, 16.0);
    let (rect, _) = ui.allocate_exact_size(sz, Sense::hover());
    let r = click(ui, rect, ("chip", label));
    let t = hov(ui, &r);
    let (bg, fg) = if active { (TEXT, Color32::from_rgb(16, 16, 18)) } else { (mix(CARD, CARD_HI, t), mix(MUTED, TEXT, t + 0.4)) };
    p.rect_filled(rect, rect.height() / 2.0, bg);
    txt(&p, rect.center(), Align2::CENTER_CENTER, label, 14.0, fg, sz.x);
    r
}

struct BarOut {
    live: Option<f32>,
    released: bool,
}

/// LTR slider: fill grows from the left edge (standard media player direction).
fn bar(ui: &mut egui::Ui, rect: Rect, key: &str, frac: f32) -> BarOut {
    let id = ui.id().with(key);
    let resp = ui.interact(rect, id, Sense::click_and_drag()).on_hover_cursor(CursorIcon::PointingHand);
    let active = resp.hovered() || resp.dragged();
    let t = ui.ctx().animate_bool_with_time(id.with("h"), active, 0.12);
    let p = ui.painter();
    let h = 4.0 + 2.0 * t;
    let track = Rect::from_center_size(rect.center(), vec2(rect.width(), h));
    p.rect_filled(track, h / 2.0, Color32::from_white_alpha(34));
    let fx = track.left() + track.width() * frac.clamp(0.0, 1.0);
    let fill = Rect::from_min_max(track.left_top(), pos2(fx, track.bottom()));
    p.rect_filled(fill, h / 2.0, mix(TEXT, GOLD, t));
    if t > 0.01 {
        p.circle_filled(pos2(fx, track.center().y), 6.5 * t, TEXT);
    }
    let mut out = BarOut { live: None, released: false };
    if resp.dragged() || resp.clicked() {
        if let Some(pos) = resp.interact_pointer_pos() {
            out.live = Some(((pos.x - track.left()) / track.width()).clamp(0.0, 1.0));
        }
    }
    out.released = resp.drag_stopped() || resp.clicked();
    out
}

fn toggle_row(ui: &mut egui::Ui, title: &str, desc: &str, val: &mut bool) -> bool {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 82.0), Sense::hover());
    let resp = click(ui, rect, ("toggle", title));
    let t = hov(ui, &resp);
    let p = ui.painter().clone();
    p.rect_filled(rect, 18.0, mix(CARD, CARD_HI, t * 0.7));
    txt(&p, pos2(rect.right() - 24.0, rect.center().y - 12.0), Align2::RIGHT_CENTER, title, 16.5, TEXT, rect.width() - 140.0);
    txt(&p, pos2(rect.right() - 24.0, rect.center().y + 13.0), Align2::RIGHT_CENTER, desc, 13.0, MUTED, rect.width() - 140.0);
    let on = ui.ctx().animate_bool_with_time(resp.id.with("on"), *val, 0.18);
    let sw = Rect::from_center_size(pos2(rect.left() + 24.0 + 24.0, rect.center().y), vec2(48.0, 28.0));
    p.rect_filled(sw, 14.0, mix(Color32::from_rgb(58, 58, 66), GOLD, on));
    let kx = sw.right() - 14.0 + (sw.left() + 14.0 - (sw.right() - 14.0)) * on;
    p.circle_filled(pos2(kx, sw.center().y), 10.0, if on > 0.5 { INK } else { TEXT });
    if resp.clicked() {
        *val = !*val;
        return true;
    }
    false
}

fn cols_for(avail: f32, min_w: f32, gap: f32, max_cols: usize) -> usize {
    (((avail + gap) / (min_w + gap)).floor() as usize).clamp(1, max_cols)
}

/// Lay out `count` cells right-to-left. Returns one rect per cell.
fn grid_rects(ui: &mut egui::Ui, count: usize, min_w: f32, gap: f32, max_cols: usize, hf: impl Fn(f32) -> f32) -> Vec<Rect> {
    if count == 0 {
        return vec![];
    }
    let avail = ui.available_width();
    let cols = cols_for(avail, min_w, gap, max_cols);
    let cw = (avail - gap * (cols as f32 - 1.0)) / cols as f32;
    let ch = hf(cw);
    let rows = (count + cols - 1) / cols;
    let total = rows as f32 * ch + (rows as f32 - 1.0) * gap;
    let (full, _) = ui.allocate_exact_size(vec2(avail, total), Sense::hover());
    (0..count)
        .map(|i| {
            let (row, col) = (i / cols, i % cols);
            Rect::from_min_size(
                pos2(full.right() - (col as f32 + 1.0) * cw - col as f32 * gap, full.top() + row as f32 * (ch + gap)),
                vec2(cw, ch),
            )
        })
        .collect()
}

// ───────────────────────────── App ─────────────────────────────
#[derive(Clone, PartialEq)]
enum View {
    Home,
    Reciters,
    Reciter(usize),
    Podcasts,
    Podcast(usize),
    Liked,
    Lyrics,
    Azkar,
    Prayer,
    Settings,
    Privacy,
    Search,
}

#[derive(Clone, Copy, PartialEq)]
enum LyricsMode {
    Tafsir,
    English,
    Both,
    AyahOnly,
}

#[derive(Clone)]
enum Track {
    Surah { rec_idx: usize, num: usize },
    PodcastEp { pod_idx: usize, ep_idx: usize, title: String, url: String },
}

impl Track {
    fn restore(settings: &AppSettings, progress: &HashMap<String, f32>) -> Option<Self> {
        if let Some(last) = &settings.last_playback {
            return match &last.track {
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
            };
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

    fn saved(&self) -> SavedTrack {
        match self {
            Self::Surah { rec_idx, num } => SavedTrack::Surah { rec_id: RECITERS[*rec_idx].id, num: *num },
            Self::PodcastEp { pod_idx, ep_idx, title, url } => SavedTrack::Podcast {
                pod_id: PODCASTS[*pod_idx].id.into(), ep_idx: *ep_idx, title: title.clone(), url: url.clone(),
            },
        }
    }

    fn progress_key(&self) -> String {
        match self {
            Self::Surah { rec_idx, num } => format!("surah:{}:{num}", RECITERS[*rec_idx].id),
            Self::PodcastEp { url, .. } => format!("ep:{url}"),
        }
    }

    fn resume_at(&self, progress: &HashMap<String, f32>) -> f32 {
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

enum Art<'a> {
    Surah(usize, usize),
    Photo(&'a str, &'a str, bool),
    Heart,
}

enum CardArt<'a> {
    Surah(usize, Color32),
    Photo(&'a str, &'a str),
    Circle(&'a str, &'a str),
}

enum CardAction {
    Open,
    Play,
    Reciter,
}

struct AdQuranApp {
    view: View,
    search: String,
    active_rec: usize,
    selected_reciter_surah: Option<usize>,
    track: Option<Track>,
    repeat: bool,
    scrub: Option<f32>,
    settings: AppSettings,
    liked: Vec<LikedItem>,
    liked_eps: Vec<LikedEpisode>,
    progress: HashMap<String, f32>,
    last_prog_save: std::time::Instant,
    lyrics_mode: LyricsMode,
    ayah_cache: Arc<Mutex<HashMap<usize, Vec<AyahItem>>>>,
    ayah_loading: Arc<Mutex<HashMap<usize, bool>>>,
    timing_cache: Arc<Mutex<HashMap<(u32, usize), Vec<AyahTiming>>>>,
    timing_loading: Arc<Mutex<HashMap<(u32, usize), bool>>>,
    last_active_ayah: usize,
    backup_msg: Option<(String, bool)>,
    mushaf: mushaf::MushafRenderer,
    images: ImageStore,
    logo_tex: Option<egui::TextureHandle>,
    pattern_tex: Option<egui::TextureHandle>,
    now_panel_override: Option<bool>,
    audio: AudioEngine,
    discord: discord::DiscordRpc,
    updater: updater::Updater,
    show_update_notes: bool,
    sleep_until: Option<std::time::Instant>,
    azkar: azkar::Azkar,
    pod_eps: Arc<Mutex<HashMap<String, Vec<Episode>>>>,
    pod_loading: Arc<Mutex<HashMap<String, bool>>>,
    prayer: prayer::PrayerManager,
    #[cfg(windows)]
    taskbar_prayer: Option<prayer_taskbar::PrayerTaskbar>,
    #[cfg(windows)]
    tray: Option<tray::Tray>,
    force_exit: bool,
    prayer_city_buf: String,
    prayer_country_buf: String,
    prayer_location_request: Option<location::LocationRequest>,
    prayer_location_error: Option<&'static str>,
    prayer_location_expanded: bool,
    adhan_banner: Option<(String, std::time::Instant)>,
}

impl AdQuranApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut fonts = FontDefinitions::default();
        fonts.font_data.insert("ad_arabic".to_owned(), FontData::from_static(FONT_BYTES));
        fonts.families.entry(FontFamily::Proportional).or_default().insert(0, "ad_arabic".to_owned());
        fonts.families.entry(FontFamily::Monospace).or_default().insert(0, "ad_arabic".to_owned());
        cc.egui_ctx.set_fonts(fonts);

        let mut style = (*cc.egui_ctx.style()).clone();
        let mut v = egui::Visuals::dark();
        v.panel_fill = BG;
        v.window_fill = SURFACE;
        v.extreme_bg_color = CARD;
        v.faint_bg_color = CARD;
        v.selection.bg_fill = GOLD.gamma_multiply(0.35);
        v.selection.stroke = Stroke::new(1.0_f32, GOLD);
        v.window_rounding = Rounding::same(16.0);
        v.menu_rounding = Rounding::same(12.0);
        v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT);
        for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active] {
            w.rounding = Rounding::same(12.0);
            w.bg_stroke = Stroke::NONE;
        }
        v.widgets.inactive.weak_bg_fill = CARD;
        v.widgets.hovered.weak_bg_fill = CARD_HI;
        v.widgets.active.weak_bg_fill = CARD_HI;
        v.popup_shadow = Shadow { offset: vec2(0.0, 8.0), blur: 24.0, spread: 0.0, color: Color32::from_black_alpha(160) };
        style.visuals = v;
        style.spacing.scroll = egui::style::ScrollStyle::floating();
        style.interaction.selectable_labels = false;
        cc.egui_ctx.set_style(style);

        let logo_tex = resvg::usvg::Tree::from_data(LOGO_SVG, &resvg::usvg::Options::default()).ok().and_then(|tree| {
            let sz = tree.size();
            let scale = 128.0 / sz.width().max(sz.height()).max(1.0);
            let w = (sz.width() * scale).round().max(1.0) as u32;
            let h = (sz.height() * scale).round().max(1.0) as u32;
            let mut pixmap = resvg::tiny_skia::Pixmap::new(w, h)?;
            let ts = resvg::tiny_skia::Transform::from_scale(scale, scale);
            resvg::render(&tree, ts, &mut pixmap.as_mut());
            Some(cc.egui_ctx.load_texture("ad_logo", egui::ColorImage::from_rgba_premultiplied([w as usize, h as usize], pixmap.data()), egui::TextureOptions::LINEAR))
        });
        let pattern_tex = image::load_from_memory(GEOMETRIC_PATTERN).ok().map(|image| {
            let rgba = image.into_rgba8();
            let size = [rgba.width() as usize, rgba.height() as usize];
            cc.egui_ctx.load_texture(
                "geometric_pattern",
                egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw()),
                egui::TextureOptions::LINEAR_REPEAT,
            )
        });
        let settings = load_settings();
        let prayer_city_buf = settings.prayer_city.clone();
        let prayer_country_buf = settings.prayer_country.clone();
        let audio = AudioEngine::new(settings.enhance, settings.mono, settings.eq_enabled, settings.eq_gains);
        let active_rec = settings.last_rec_idx.min(RECITERS.len().saturating_sub(1));
        let progress = load_progress();
        let track = Track::restore(&settings, &progress);
        Self {
            view: View::Home,
            search: String::new(),
            active_rec,
            selected_reciter_surah: None,
            track,
            repeat: false,
            scrub: None,
            settings,
            liked: load_liked(),
            liked_eps: load_liked_episodes(),
            progress,
            last_prog_save: std::time::Instant::now(),
            lyrics_mode: LyricsMode::AyahOnly,
            ayah_cache: Arc::new(Mutex::new(HashMap::new())),
            ayah_loading: Arc::new(Mutex::new(HashMap::new())),
            timing_cache: Arc::new(Mutex::new(HashMap::new())),
            timing_loading: Arc::new(Mutex::new(HashMap::new())),
            last_active_ayah: 0,
            backup_msg: None,
            mushaf: mushaf::MushafRenderer::new(),
            images: ImageStore::new(),
            logo_tex,
            pattern_tex,
            now_panel_override: None,
            audio,
            discord: discord::DiscordRpc::new("1576038189687246965"),
            updater: updater::Updater::check_in_background(),
            show_update_notes: false,
            sleep_until: None,
            azkar: azkar::Azkar::default(),
            pod_eps: Arc::new(Mutex::new(HashMap::new())),
            pod_loading: Arc::new(Mutex::new(HashMap::new())),
            prayer: prayer::PrayerManager::new(),
            #[cfg(windows)]
            taskbar_prayer: None,
            #[cfg(windows)]
            tray: None,
            force_exit: false,
            prayer_city_buf,
            prayer_country_buf,
            prayer_location_request: None,
            prayer_location_error: None,
            prayer_location_expanded: false,
            adhan_banner: None,
        }
    }

    // ── playback ──
    fn sync_discord(&self) {
        if !self.settings.discord_rpc || (!self.audio.has_sink() && !self.audio.is_loading()) {
            self.discord.clear();
            return;
        }
        let resolve_rpc_img = |src: &str, fallback: &str| -> String {
            if let Some(key) = src.strip_prefix("builtin:") {
                format!("https://raw.githubusercontent.com/AboElsid/AD-Quran/main/src/ui/portraits/{}.jpg", key)
            } else if !src.is_empty() {
                src.to_string()
            } else {
                fallback.to_string()
            }
        };
        match &self.track {
            Some(Track::Surah { rec_idx, num }) => {
                let rec = &RECITERS[*rec_idx];
                let img = resolve_rpc_img(rec.image, surah_cover(*num));
                self.discord.update(format!("سورة {}", SURAHS[*num - 1]), rec.name.to_string(), img);
            }
            Some(Track::PodcastEp { pod_idx, title, .. }) => {
                let p = &PODCASTS[*pod_idx];
                let img = resolve_rpc_img(p.cover, surah_cover(1));
                self.discord.update(title.clone(), format!("{} · {}", p.speaker, p.title), img);
            }
            None => self.discord.clear(),
        }
    }

    fn track_progress_key(&self) -> Option<String> {
        self.track.as_ref().map(Track::progress_key)
    }

    fn save_current_progress(&mut self, force: bool) {
        if !force && self.last_prog_save.elapsed() < std::time::Duration::from_secs(3) {
            return;
        }
        let Some(key) = self.track_progress_key() else { return };
        if self.audio.is_loading() || !self.audio.has_sink() {
            return;
        }
        self.last_prog_save = std::time::Instant::now();
        let elapsed = if self.audio.is_finished() { 0.0 } else { self.audio.elapsed_f32() };
        self.store_progress(key, elapsed);
        let duration = self.audio.total_secs();
        if let Some(last) = &mut self.settings.last_playback {
            if duration > 0 && last.duration_secs != duration {
                last.duration_secs = duration;
                save_settings(&self.settings);
            }
        }
    }

    fn store_progress(&mut self, key: String, elapsed: f32) {
        let changed = if elapsed.is_finite() && elapsed > 0.0 {
            self.progress.insert(key, elapsed) != Some(elapsed)
        } else {
            self.progress.remove(&key).is_some()
        };
        if changed {
            save_progress(&self.progress);
        }
    }

    fn start_track(&mut self, track: Track) {
        self.save_current_progress(true);
        let url = match &track {
            Track::Surah { rec_idx, num } => {
                self.active_rec = *rec_idx;
                self.settings.last_rec_idx = *rec_idx;
                self.settings.last_surah = *num;
                RECITERS[*rec_idx].surah_url(*num)
            }
            Track::PodcastEp { url, .. } => url.clone(),
        };
        let saved = track.saved();
        if self.settings.last_playback.as_ref().is_none_or(|last| last.track != saved) {
            self.settings.last_playback = Some(LastPlayback { track: saved, duration_secs: 0 });
        }
        let resume = track.resume_at(&self.progress);
        self.track = Some(track);
        self.scrub = None;
        self.last_active_ayah = 0;
        self.audio.play_url_at(url, resume);
        save_settings(&self.settings);
        self.sync_discord();
    }

    fn toggle_playback(&mut self) {
        if self.audio.is_loading() {
            return;
        }
        if let Some(track) = self.track.clone() {
            if !self.audio.has_sink() || self.audio.is_finished() {
                self.start_track(track);
            } else {
                self.audio.toggle_pause();
                self.save_current_progress(true);
            }
        } else {
            self.play_surah(self.active_rec, self.settings.last_surah.clamp(1, SURAHS.len()));
        }
    }

    fn playback_position(&self) -> (f32, u64) {
        let elapsed = if self.audio.has_sink() {
            self.audio.elapsed_f32()
        } else {
            self.track.as_ref().map_or(0.0, |track| track.resume_at(&self.progress))
        };
        let duration = self.audio.total_secs();
        let duration = if duration > 0 || self.track.is_none() { duration } else {
            self.settings.last_playback.as_ref().map_or(0, |last| last.duration_secs)
        };
        (elapsed, duration)
    }

    fn seek_playback(&mut self, elapsed: f32) {
        if self.audio.has_sink() {
            self.audio.seek_secs(elapsed);
        } else if !self.audio.is_loading() {
            if let Some(key) = self.track_progress_key() {
                self.store_progress(key, elapsed);
            }
        }
    }

    fn play_surah(&mut self, rec_idx: usize, num: usize) {
        self.start_track(Track::Surah { rec_idx, num });
    }

    fn play_episode(&mut self, pod_idx: usize, ep_idx: usize) {
        let id = PODCASTS[pod_idx].id;
        let ep_opt = self.pod_eps.lock().ok().and_then(|m| m.get(id).and_then(|v| v.get(ep_idx).cloned()));
        if let Some(ep) = ep_opt {
            self.start_track(Track::PodcastEp { pod_idx, ep_idx, title: ep.name, url: ep.url });
        }
    }

    fn play_liked_episode(&mut self, item: &LikedEpisode) {
        let pod_idx = PODCASTS.iter().position(|p| p.id == item.pod_id).unwrap_or(0);
        let ep_idx = self
            .pod_eps
            .lock()
            .ok()
            .and_then(|m| m.get(PODCASTS[pod_idx].id).and_then(|v| v.iter().position(|e| e.url == item.url)))
            .unwrap_or(0);
        self.start_track(Track::PodcastEp {
            pod_idx,
            ep_idx,
            title: item.ep_name.clone(),
            url: item.url.clone(),
        });
    }

    fn ensure_surah_lyrics_loaded(&self, ctx: &egui::Context, rec_id: u32, num: usize) {
        // 1) Surah text + Tafsir + English
        let need_ayahs = !self.ayah_cache.lock().map(|m| m.contains_key(&num)).unwrap_or(false)
            && !self.ayah_loading.lock().map(|m| *m.get(&num).unwrap_or(&false)).unwrap_or(false);
        if need_ayahs {
            if let Ok(mut l) = self.ayah_loading.lock() {
                l.insert(num, true);
            }
            let cache = self.ayah_cache.clone();
            let loading = self.ayah_loading.clone();
            let ctx_c = ctx.clone();
            std::thread::spawn(move || {
                let items = fetch_surah_ayahs(num);
                if let Ok(mut m) = cache.lock() {
                    m.insert(num, items);
                }
                if let Ok(mut l) = loading.lock() {
                    l.insert(num, false);
                }
                ctx_c.request_repaint();
            });
        }
        // 2) Reciter millisecond timings
        let tkey = (rec_id, num);
        let need_timing = !self.timing_cache.lock().map(|m| m.contains_key(&tkey)).unwrap_or(false)
            && !self.timing_loading.lock().map(|m| *m.get(&tkey).unwrap_or(&false)).unwrap_or(false);
        if need_timing {
            if let Ok(mut l) = self.timing_loading.lock() {
                l.insert(tkey, true);
            }
            let cache = self.timing_cache.clone();
            let loading = self.timing_loading.clone();
            let ctx_c = ctx.clone();
            std::thread::spawn(move || {
                let items = fetch_ayat_timing(rec_id, num);
                if let Ok(mut m) = cache.lock() {
                    m.insert(tkey, items);
                }
                if let Ok(mut l) = loading.lock() {
                    l.insert(tkey, false);
                }
                ctx_c.request_repaint();
            });
        }
    }

    fn ensure_podcast_loaded(&self, ctx: &egui::Context, pod_idx: usize) {
        let id = PODCASTS[pod_idx].id.to_string();
        if self.pod_eps.lock().map(|m| m.contains_key(&id)).unwrap_or(false) {
            return;
        }
        if self.pod_loading.lock().map(|m| *m.get(&id).unwrap_or(&false)).unwrap_or(false) {
            return;
        }
        if let Ok(mut l) = self.pod_loading.lock() {
            l.insert(id.clone(), true);
        }
        let eps_arc = self.pod_eps.clone();
        let load_arc = self.pod_loading.clone();
        let ctx_c = ctx.clone();
        std::thread::spawn(move || {
            let eps = fetch_podcast_episodes(&id);
            if let Ok(mut m) = eps_arc.lock() {
                m.insert(id.clone(), eps);
            }
            if let Ok(mut l) = load_arc.lock() {
                l.insert(id, false);
            }
            ctx_c.request_repaint();
        });
    }

    fn is_liked(&self, rec_id: u32, num: usize) -> bool {
        self.liked.iter().any(|x| x.rec_id == rec_id && x.num == num)
    }

    fn toggle_like(&mut self, rec_idx: usize, num: usize) {
        let rec = &RECITERS[rec_idx];
        let url = rec.surah_url(num);
        if let Some(pos) = self.liked.iter().position(|x| x.rec_id == rec.id && x.num == num) {
            self.liked.remove(pos);
            audio::remove_offline(&url);
        } else {
            self.liked.insert(0, LikedItem { rec_id: rec.id, rec_name: rec.name.to_string(), server: rec.server.to_string(), num });
            audio::download_offline(url);
        }
        save_liked(&self.liked);
    }

    fn is_liked_ep(&self, url: &str) -> bool {
        self.liked_eps.iter().any(|x| x.url == url)
    }

    fn toggle_like_ep(&mut self, pod_idx: usize, ep_name: String, url: String) {
        if let Some(pos) = self.liked_eps.iter().position(|x| x.url == url) {
            self.liked_eps.remove(pos);
            audio::remove_offline(&url);
        } else {
            let pd = &PODCASTS[pod_idx];
            self.liked_eps.insert(
                0,
                LikedEpisode {
                    pod_id: pd.id.to_string(),
                    pod_title: pd.title.to_string(),
                    speaker: pd.speaker.to_string(),
                    cover: pd.cover.to_string(),
                    ep_name,
                    url: url.clone(),
                },
            );
            audio::download_offline(url);
        }
        save_liked_episodes(&self.liked_eps);
    }

    fn play_next(&mut self) {
        let Some(t) = self.track.clone() else { return };
        match t {
            Track::Surah { rec_idx, num } => self.play_surah(rec_idx, (num % 114) + 1),
            Track::PodcastEp { pod_idx, ep_idx, url, .. } => {
                if let Some((index, count)) = self.podcast_episode_position(pod_idx, ep_idx, &url) {
                    self.play_episode(pod_idx, (index + 1) % count);
                }
            }
        }
    }

    fn play_prev(&mut self) {
        let Some(t) = self.track.clone() else { return };
        match t {
            Track::Surah { rec_idx, num } => self.play_surah(rec_idx, if num > 1 { num - 1 } else { 114 }),
            Track::PodcastEp { pod_idx, ep_idx, url, .. } => {
                if let Some((index, count)) = self.podcast_episode_position(pod_idx, ep_idx, &url) {
                    self.play_episode(pod_idx, if index > 0 { index - 1 } else { count - 1 });
                }
            }
        }
    }

    fn podcast_episode_position(&self, pod_idx: usize, saved_index: usize, url: &str) -> Option<(usize, usize)> {
        let feeds = self.pod_eps.lock().ok()?;
        let episodes = feeds.get(PODCASTS[pod_idx].id)?;
        let last_index = episodes.len().checked_sub(1)?;
        let index = episodes.iter().position(|episode| episode.url == url).unwrap_or(saved_index.min(last_index));
        Some((index, episodes.len()))
    }

    fn is_playing_surah(&self, rec: usize, n: usize) -> bool {
        matches!(self.track, Some(Track::Surah { rec_idx, num }) if rec_idx == rec && num == n)
            && (self.audio.has_sink() || self.audio.is_loading())
    }

    fn is_playing_ep(&self, pod: usize, ep: usize) -> bool {
        matches!(self.track, Some(Track::PodcastEp { pod_idx, ep_idx, .. }) if pod_idx == pod && ep_idx == ep)
            && (self.audio.has_sink() || self.audio.is_loading())
    }

    fn is_playing_ep_url(&self, url: &str) -> bool {
        matches!(&self.track, Some(Track::PodcastEp { url: u, .. }) if u == url)
            && (self.audio.has_sink() || self.audio.is_loading())
    }

    fn view_key(&self) -> String {
        match &self.view {
            View::Home => "home".into(),
            View::Reciters => "reciters".into(),
            View::Reciter(i) => format!("rec{i}"),
            View::Podcasts => "pods".into(),
            View::Podcast(i) => format!("pod{i}"),
            View::Liked => "liked".into(),
            View::Lyrics => "lyrics".into(),
            View::Settings => "settings".into(),
            View::Privacy => "privacy".into(),
            View::Search => "search".into(),
            View::Azkar => "azkar".into(),
            View::Prayer => "prayer".into(),
        }
    }

    fn open_reciter(&mut self, idx: usize, selected_surah: Option<usize>) {
        self.active_rec = idx;
        self.selected_reciter_surah = selected_surah;
        self.search.clear();
        self.view = View::Reciter(idx);
        self.now_panel_override = Some(false);
    }

    // ── art ──
    /// Image (cover-cropped, fades in when loaded) with a calm placeholder.
    fn image_box(&mut self, ui: &egui::Ui, rect: Rect, url: &str, r: f32, letter: &str) {
        let ctx = ui.ctx().clone();
        let p = ui.painter().clone();
        p.rect_filled(rect, Rounding::same(r), mix(WINE, CARD_HI, 0.4));
        let tex = self.images.get(&ctx, url).map(|t| (t.id(), t.size_vec2()));
        let t = if url.is_empty() {
            0.0
        } else if url.starts_with("builtin:") && tex.is_some() {
            1.0
        } else {
            ctx.animate_bool_with_time(Id::new(("imgfade", url)), tex.is_some(), 0.45)
        };
        if let Some((tid, size)) = tex {
            let ta = rect.width() / rect.height();
            let ia = size.x / size.y;
            let uv = if ia > ta {
                let u = (1.0 - ta / ia) / 2.0;
                Rect::from_min_max(pos2(u, 0.0), pos2(1.0 - u, 1.0))
            } else {
                let h_frac = ia / ta;
                let v_top = (1.0 - h_frac) * 0.14;
                Rect::from_min_max(pos2(0.0, v_top), pos2(1.0, v_top + h_frac))
            };
            egui::Image::new((tid, size))
                .uv(uv)
                .rounding(Rounding::same(r))
                .tint(Color32::from_white_alpha((t * 255.0) as u8))
                .paint_at(ui, rect);
        }
        if t < 1.0 {
            let first: String = letter.chars().next().map(|c| c.to_string()).unwrap_or_default();
            txt(&p, rect.center(), Align2::CENTER_CENTER, &first, (rect.width() * 0.4).max(12.0), GOLD.gamma_multiply(1.0 - t), 1e6);
        }
    }

    fn cover_art(&mut self, ui: &egui::Ui, rect: Rect, num: usize, r: f32, tint: Option<Color32>) {
        let title = SURAHS[num - 1];
        let ctx = ui.ctx().clone();
        let painter = ui.painter().clone();
        painter.rect_filled(rect, Rounding::same(r), mix(WINE, CARD_HI, 0.4));

        // Deterministic per-surah crop/zoom/flip so the single Haram cover feels unique on every card.
        const VARIATIONS: [(f32, f32, f32, bool); 8] = [
            (1.06, 0.00, 0.00, false),
            (1.22, -0.07, -0.02, true),
            (1.18, 0.06, 0.04, false),
            (1.26, -0.05, 0.05, false),
            (1.15, 0.07, -0.03, true),
            (1.24, 0.00, 0.06, true),
            (1.20, -0.06, 0.02, false),
            (1.14, 0.05, -0.01, true),
        ];
        let (zoom, pan_x, pan_y, flip_x) = VARIATIONS[num % VARIATIONS.len()];

        if let Some((tid, size)) = self.images.get(&ctx, data::SURAH_COVER).map(|t| (t.id(), t.size_vec2())) {
            let ta = rect.width() / rect.height();
            let ia = size.x / size.y;
            let (mut u0, mut u1, mut v0, mut v1) = if ia > ta {
                let u = (1.0 - ta / ia) / 2.0;
                (u, 1.0 - u, 0.0, 1.0)
            } else {
                let h_frac = ia / ta;
                let v_top = (1.0 - h_frac) * 0.14;
                (0.0, 1.0, v_top, v_top + h_frac)
            };
            let uw = (u1 - u0) / zoom;
            let vh = (v1 - v0) / zoom;
            let uc = ((u0 + u1) * 0.5 + pan_x).clamp(uw * 0.5, 1.0 - uw * 0.5);
            let vc = ((v0 + v1) * 0.5 + pan_y).clamp(vh * 0.5, 1.0 - vh * 0.5);
            u0 = uc - uw * 0.5;
            u1 = uc + uw * 0.5;
            v0 = vc - vh * 0.5;
            v1 = vc + vh * 0.5;
            let uv = if flip_x {
                Rect::from_min_max(pos2(u1, v0), pos2(u0, v1))
            } else {
                Rect::from_min_max(pos2(u0, v0), pos2(u1, v1))
            };
            let img_tint = tint
                .map(|c| mix(Color32::WHITE, c, 0.24))
                .unwrap_or(Color32::WHITE);
            egui::Image::new((tid, size))
                .uv(uv)
                .rounding(Rounding::same(r))
                .tint(img_tint)
                .paint_at(ui, rect);
        }

        if let Some(tint) = tint {
            rounded_grad(&painter, rect, r, |point| {
                let fy = ((point.y - rect.top()) / rect.height()).clamp(0.0, 1.0);
                let fx = ((point.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
                let diag = if flip_x { (1.0 - fy) * 0.7 + fx * 0.3 } else { (1.0 - fy) * 0.7 + (1.0 - fx) * 0.3 };
                tint.gamma_multiply(0.08 + diag * 0.30)
            });
        }
        let width = rect.width();
        let center_x = rect.center().x;
        let title_color = Color32::from_rgb(250, 244, 234);
        let mut title_font = FontId::proportional((width * 0.15).clamp(14.0, 38.0));
        let shaped_title = a(title);
        let title_width = painter.layout_no_wrap(shaped_title.clone(), title_font.clone(), title_color).size().x;
        title_font.size *= (width * 0.86 / title_width).min(1.0);

        if width >= 72.0 {
            txt(
                &painter,
                pos2(center_x, rect.top() + rect.height() * 0.14),
                Align2::CENTER_CENTER,
                &format!("سورة {num}"),
                (width * 0.08).clamp(9.0, 16.0),
                Color32::from_rgb(220, 204, 181),
                width * 0.86,
            );
            painter.text(
                pos2(center_x, rect.top() + rect.height() * 0.28),
                Align2::CENTER_CENTER,
                shaped_title,
                title_font,
                title_color,
            );
        }
    }

    // ── composite components ──
    /// A hero banner (home / reciter / podcast / liked). Returns the index of the clicked action.
    #[allow(clippy::too_many_arguments)]
    fn banner(&mut self, ui: &mut egui::Ui, h: f32, art: Art, kicker: &str, title: &str, sub: &str, actions: &[(&str, bool, bool)]) -> Option<usize> {
        let w = ui.available_width();
        let (rect, _) = ui.allocate_exact_size(vec2(w, h), Sense::hover());
        let p = ui.painter().clone();
        let r = 24.0;
        if matches!(self.view, View::Reciter(_)) {
            rounded_grad(&p, rect, r, |point| {
                let t = ((point.x - rect.left()) / rect.width()).clamp(0.0, 1.0);
                mix(CARD, Color32::from_rgb(43, 36, 39), 0.8 * t)
            });
        } else {
            p.rect_filled(rect, Rounding::same(r), CARD);
        }
        p.rect_stroke(rect, Rounding::same(r), Stroke::new(1.0_f32, Color32::from_white_alpha(18)));

        // Cinematic Ayah quote card on the left side of Surah Al-Kahf hero
        if matches!(art, Art::Surah(18, _)) && rect.width() > 940.0 {
            let qrect = Rect::from_min_size(pos2(rect.left() + 28.0, rect.center().y - 46.0), vec2(320.0, 92.0));
            p.rect_filled(qrect, 14.0, Color32::from_rgba_unmultiplied(0, 0, 0, 95));
            p.rect_stroke(qrect, 14.0, Stroke::new(1.0_f32, Color32::from_white_alpha(18)));
            p.rect_filled(Rect::from_min_size(pos2(qrect.right() - 4.0, qrect.top() + 18.0), vec2(3.0, qrect.height() - 36.0)), 2.0, GOLD);
            txt(&p, pos2(qrect.right() - 18.0, qrect.center().y - 14.0), Align2::RIGHT_CENTER, "إِنَّهُمْ فِتْيَةٌ آمَنُوا بِرَبِّهِمْ وَزِدْنَاهُمْ هُدًى", 14.5, TEXT, 285.0);
            txt(&p, pos2(qrect.right() - 18.0, qrect.center().y + 18.0), Align2::RIGHT_CENTER, "سورة الكهف · مكية · 110 آيات", 12.0, GOLD_HI, 285.0);
        }

        // art
        let sz = h - 56.0;
        let art_rect = Rect::from_min_size(pos2(rect.right() - 28.0 - sz, rect.top() + 28.0), Vec2::splat(sz));
        let circle = matches!(art, Art::Photo(_, _, true));
        let ar_r = if circle { sz / 2.0 } else { 16.0 };
        p.add(Shadow { offset: vec2(0.0, 14.0), blur: 34.0, spread: 0.0, color: Color32::from_black_alpha(150) }.as_shape(art_rect, Rounding::same(ar_r)));
        match art {
            Art::Surah(n, _) => self.cover_art(ui, art_rect, n, ar_r, None),
            Art::Photo(url, letter, _) => self.image_box(ui, art_rect, url, ar_r, letter),
            Art::Heart => {
                rounded_grad(&p, art_rect, ar_r, |q| mix(ROSE, WINE, ((q.y - art_rect.top()) / art_rect.height()).clamp(0.0, 1.0)));
                ic_heart(&p, art_rect.center(), sz * 0.42, Color32::WHITE, true);
            }
        }

        // text block
        let xr = art_rect.left() - 32.0;
        let max_w = (xr - rect.left() - 28.0).max(120.0);
        let block_h = 20.0 + 52.0 + if sub.is_empty() { 0.0 } else { 28.0 } + if actions.is_empty() { 0.0 } else { 70.0 };
        let mut y = rect.center().y - block_h / 2.0;
        let kicker_rect = txt(&p, pos2(xr, y + 10.0), Align2::RIGHT_CENTER, kicker, 13.5, GOLD, max_w);
        y += 20.0;
        let tsize = if matches!(self.view, View::Reciter(_)) && max_w >= 420.0 {
            42.0
        } else if title.chars().count() > 24 { 26.0 } else { 36.0 };
        let title_rect = txt(&p, pos2(xr, y + 26.0), Align2::RIGHT_CENTER, title, tsize, TEXT, max_w);
        y += 52.0;
        if !sub.is_empty() {
            txt(&p, pos2(xr, y + 14.0), Align2::RIGHT_CENTER, sub, 14.0, MUTED, max_w);
            y += 28.0;
        }
        let mut clicked = None;
        if !actions.is_empty() {
            let cy = y + 22.0 + 22.0;
            let mut right = xr;
            for (i, (label, filled, play)) in actions.iter().enumerate() {
                let (resp, left) = pill_abs(ui, right, cy, label, *filled, *play);
                if resp.clicked() {
                    clicked = Some(i);
                }
                right = left - 12.0;
            }
        }
        if let Art::Surah(num, rec_idx) = art {
            let cover = click(ui, art_rect, "hero_recitation_cover")
                .on_hover_text(a("فتح سور المصحف"));
            let open = text_link(ui, title_rect, "hero_recitation_title", "فتح سور المصحف");
            if cover.clicked() || open {
                self.open_reciter(rec_idx, Some(num));
            }
            if text_link(ui, kicker_rect, "hero_reciter_name", "فتح صفحة القارئ") {
                self.open_reciter(rec_idx, None);
            }
        }
        clicked
    }

    fn section(&mut self, ui: &mut egui::Ui, title: &str, more: Option<View>) {
        ui.add_space(28.0);
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::hover());
        let p = ui.painter().clone();
        txt(&p, rect.right_center(), Align2::RIGHT_CENTER, title, 22.0, TEXT, rect.width() * 0.7);
        if let Some(v) = more {
            let r = Rect::from_min_size(rect.left_top(), vec2(100.0, rect.height()));
            let resp = click(ui, r, ("more", title));
            let t = hov(ui, &resp);
            txt(&p, r.left_center(), Align2::LEFT_CENTER, "عرض الكل", 13.5, mix(MUTED, GOLD, t), 100.0);
            if resp.clicked() {
                self.view = v;
            }
        }
        ui.add_space(12.0);
    }

    fn media_card(&mut self, ui: &mut egui::Ui, rect: Rect, key: (&str, usize), art: CardArt, title: &str, sub: &str, sub_col: Color32) -> Option<CardAction> {
        let resp = click(ui, rect, key);
        let t = ui.ctx().animate_bool_with_time(resp.id.with("hov"), resp.contains_pointer() || resp.has_focus(), 0.14);
        let p = ui.painter().clone();
        let vis = rect.translate(vec2(0.0, -4.0 * t));
        if t > 0.01 {
            p.add(Shadow { offset: vec2(0.0, 12.0), blur: 26.0, spread: 0.0, color: Color32::from_black_alpha((130.0 * t) as u8) }.as_shape(vis, Rounding::same(18.0)));
        }
        p.rect_filled(vis, 18.0, mix(CARD, CARD_HI, t));
        let side = vis.width() - 24.0;
        let art_rect = Rect::from_min_size(vis.min + vec2(12.0, 12.0), Vec2::splat(side));
        let centered = matches!(art, CardArt::Circle(_, _));
        let is_surah = matches!(art, CardArt::Surah(_, _));
        match art {
            CardArt::Surah(n, tint) => self.cover_art(ui, art_rect, n, 13.0, Some(tint)),
            CardArt::Photo(url, letter) => self.image_box(ui, art_rect, url, 13.0, letter),
            CardArt::Circle(url, letter) => {
                self.image_box(ui, art_rect, url, side / 2.0, letter);
                p.circle_stroke(art_rect.center(), side / 2.0 + 3.0, Stroke::new(2.0_f32, GOLD.gamma_multiply(t)));
            }
        }
        let mut play = false;
        if !centered {
            let c = pos2(art_rect.left() + 12.0 + 21.0, art_rect.bottom() - 12.0 - 21.0 + (1.0 - t) * 10.0);
            let mut play_opacity = t;
            if is_surah {
                let play_rect = Rect::from_center_size(c, Vec2::splat(42.0));
                let control = click(ui, play_rect, (key, "play")).on_hover_text(a("تشغيل السورة"));
                control.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, "تشغيل السورة"));
                play = control.clicked();
                if control.has_focus() {
                    play_opacity = 1.0;
                }
            }
            p.add(Shadow { offset: vec2(0.0, 4.0), blur: 12.0, spread: 0.0, color: Color32::from_black_alpha((110.0 * play_opacity) as u8) }.as_shape(Rect::from_center_size(c, Vec2::splat(42.0)), Rounding::same(21.0)));
            p.circle_filled(c, 21.0, GOLD.gamma_multiply(play_opacity));
            ic_play(&p, c, 17.0, INK.gamma_multiply(play_opacity));
        }
        let (x, al) = if centered { (vis.center().x, Align2::CENTER_CENTER) } else { (vis.right() - 14.0, Align2::RIGHT_CENTER) };
        let tw = vis.width() - 28.0;
        txt(&p, pos2(x, art_rect.bottom() + 22.0), al, title, 15.0, TEXT, tw);
        let sub_rect = txt(&p, pos2(x, art_rect.bottom() + 43.0), al, sub, 12.5, sub_col, tw);
        if is_surah && text_link(ui, sub_rect, (key, "reciter"), "فتح صفحة القارئ") {
            Some(CardAction::Reciter)
        } else if play {
            Some(CardAction::Play)
        } else if resp.clicked() {
            Some(CardAction::Open)
        } else {
            None
        }
    }

    /// Track row for lists. Returns (row_clicked, heart_clicked).
    #[allow(clippy::too_many_arguments)]
    fn list_row(&mut self, ui: &mut egui::Ui, key: (&str, usize), num: Option<usize>, title: &str, sub: &str, playing: bool, heart: Option<bool>) -> (bool, bool) {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 62.0), Sense::hover());
        let row = click(ui, rect, key);
        let t = hov(ui, &row);
        let cy = rect.center().y;
        let mut heart_clicked = false;
        let hrect = Rect::from_center_size(pos2(rect.left() + 36.0, cy), Vec2::splat(42.0));
        let hr = if heart.is_some() { Some(click(ui, hrect, (key.0, key.1 + 100_000))) } else { None };
        if ui.is_rect_visible(rect) {
            let p = ui.painter().clone();
            let bg = if playing { GOLD.gamma_multiply(0.10) } else { Color32::from_white_alpha((12.0 * t) as u8) };
            p.rect_filled(rect, 14.0, bg);
            let nx = rect.right() - 36.0;
            if playing {
                ic_eq(&p, pos2(nx, cy - 4.0), ui.input(|i| i.time), GOLD);
            } else if let Some(n) = num {
                txt(&p, pos2(nx, cy), Align2::CENTER_CENTER, &n.to_string(), 15.0, MUTED.gamma_multiply(1.0 - t), 40.0);
                ic_play(&p, pos2(nx, cy), 14.0, TEXT.gamma_multiply(t));
            }
            let tx = rect.right() - 72.0;
            let tc = if playing { GOLD } else { TEXT };
            let maxw = rect.width() - 160.0;
            if sub.is_empty() {
                txt(&p, pos2(tx, cy), Align2::RIGHT_CENTER, title, 16.5, tc, maxw);
            } else {
                txt(&p, pos2(tx, cy - 10.0), Align2::RIGHT_CENTER, title, 16.5, tc, maxw);
                txt(&p, pos2(tx, cy + 12.0), Align2::RIGHT_CENTER, sub, 12.5, MUTED, maxw);
            }
            if let (Some(liked), Some(hr)) = (heart, hr.as_ref()) {
                let th = hov(ui, hr);
                let s = 19.0 * (1.0 + 0.15 * th);
                if liked {
                    ic_heart(&p, hrect.center(), s, ROSE, true);
                } else {
                    ic_heart(&p, hrect.center(), s, MUTED.gamma_multiply(0.45 + 0.55 * t.max(th)), false);
                }
            }
        }
        if let Some(hr) = hr {
            heart_clicked = hr.clicked();
        }
        (row.clicked() && !heart_clicked, heart_clicked)
    }

    /// Small info/next card used in the Now-Playing panel.
    fn info_card(&self, ui: &mut egui::Ui, key: &str, label: &str, value: &str, play: bool) -> egui::Response {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 72.0), Sense::hover());
        let resp = if play { click(ui, rect, key) } else { ui.interact(rect, ui.id().with(key), Sense::hover()) };
        let t = if play { hov(ui, &resp) } else { 0.0 };
        let p = ui.painter().clone();
        p.rect_filled(rect, 16.0, mix(CARD, CARD_HI, t));
        txt(&p, pos2(rect.right() - 18.0, rect.center().y - 12.0), Align2::RIGHT_CENTER, label, 12.5, GOLD, rect.width() - 90.0);
        txt(&p, pos2(rect.right() - 18.0, rect.center().y + 12.0), Align2::RIGHT_CENTER, value, 15.5, TEXT, rect.width() - 90.0);
        if play {
            let c = pos2(rect.left() + 34.0, rect.center().y);
            p.circle_filled(c, 18.0, mix(Color32::from_white_alpha(20), GOLD, t));
            ic_play(&p, c, 14.0, mix(TEXT, INK, t));
        }
        resp
    }
}

// ───────────────────────────── Frame ─────────────────────────────
impl eframe::App for AdQuranApp {
    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.save_current_progress(true);
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if let Some(Track::PodcastEp { pod_idx, .. }) = &self.track {
            self.ensure_podcast_loaded(ctx, *pod_idx);
        }
        if ctx.input(|i| i.modifiers.ctrl && i.key_pressed(egui::Key::Q)) {
            self.force_exit = true;
            self.save_current_progress(true);
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        if ctx.input(|input| input.viewport().close_requested()) {
            #[cfg(windows)]
            if self.settings.close_to_tray
                && !self.force_exit
                && !self.tray.as_ref().is_some_and(tray::Tray::is_exiting)
            {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                if self.tray.is_none() {
                    self.tray = tray::Tray::attach(_frame);
                }
                if !self.tray.as_ref().is_some_and(tray::Tray::hide) {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                }
            }
            self.save_current_progress(true);
        }

        // Apply saved UI zoom factor & Ctrl +/-/0 zoom shortcuts
        let desired_zoom = self.settings.zoom.clamp(0.85, 1.25);
        if (ctx.zoom_factor() - desired_zoom).abs() > 0.005 {
            ctx.set_zoom_factor(desired_zoom);
        }
        let (ctrl_plus, ctrl_minus, ctrl_zero) = ctx.input(|i| {
            let c = i.modifiers.ctrl;
            (
                c && (i.key_pressed(egui::Key::Plus) || i.key_pressed(egui::Key::Equals)),
                c && i.key_pressed(egui::Key::Minus),
                c && i.key_pressed(egui::Key::Num0),
            )
        });
        if ctrl_plus || ctrl_minus || ctrl_zero {
            self.settings.zoom = if ctrl_zero {
                1.0
            } else if ctrl_plus {
                (self.settings.zoom + 0.05).clamp(0.85, 1.25)
            } else {
                (self.settings.zoom - 0.05).clamp(0.85, 1.25)
            };
            ctx.set_zoom_factor(self.settings.zoom);
            save_settings(&self.settings);
        }

        // Sleep timer check
        if let Some(until) = self.sleep_until {
            if std::time::Instant::now() >= until {
                self.sleep_until = None;
                if !self.audio.is_paused() {
                    self.audio.toggle_pause();
                    self.discord.clear();
                }
            } else {
                ctx.request_repaint_after(std::time::Duration::from_secs(1));
            }
        }

        // Keyboard shortcuts (when not typing in search box)
        if !ctx.wants_keyboard_input() {
            let (sp, left, right, up, down, mute) = ctx.input(|i| (
                i.key_pressed(egui::Key::Space),
                i.key_pressed(egui::Key::ArrowLeft),
                i.key_pressed(egui::Key::ArrowRight),
                i.key_pressed(egui::Key::ArrowUp),
                i.key_pressed(egui::Key::ArrowDown),
                i.key_pressed(egui::Key::M),
            ));
            if sp {
                self.toggle_playback();
            }
            if left || right {
                let (elapsed, duration) = self.playback_position();
                if duration > 0 {
                    let target = (elapsed + if right { 5.0 } else { -5.0 })
                        .clamp(0.0, (duration as f32 - 0.5).max(0.0));
                    self.seek_playback(target);
                }
            }
            if up { self.audio.set_volume(self.audio.volume + 0.05); }
            if down { self.audio.set_volume(self.audio.volume - 0.05); }
            if mute { self.audio.toggle_mute(); }
        }

        // Prayer times background sync & Adhan trigger
        self.poll_prayer_location();
        self.prayer.sync(&self.settings, false);
        if let Some(prayer_name) = self.prayer.check_adhan_trigger() {
            if self.settings.prayer_adhan_alert {
                self.adhan_banner = Some((prayer_name, std::time::Instant::now()));
            }
            if self.settings.prayer_adhan_audio {
                if !self.audio.is_paused() {
                    self.audio.toggle_pause();
                }
                self.prayer.play_adhan();
            }
        }
        if let Some((_, at)) = &self.adhan_banner {
            if at.elapsed() > std::time::Duration::from_secs(180) && !self.prayer.is_adhan_playing() {
                self.adhan_banner = None;
            }
        }

        let busy = self.track.is_some() && (self.audio.is_loading() || !self.audio.is_paused());
        if !busy {
            let delay = if self.prayer_location_request.is_some() || self.prayer.loading() {
                200
            } else if self.settings.prayer_taskbar
                || matches!(self.view, View::Prayer | View::Home) || self.adhan_banner.is_some()
            {
                500
            } else {
                1000
            };
            ctx.request_repaint_after(std::time::Duration::from_millis(delay));
        }
        if busy {
            self.save_current_progress(false);
            ctx.request_repaint_after(std::time::Duration::from_millis(120));
            if self.audio.is_finished() {
                self.save_current_progress(true);
                if self.repeat {
                    if let Some(t) = self.track.clone() {
                        self.start_track(t);
                    }
                } else if self.settings.autoplay {
                    self.play_next();
                }
            }
        }

        self.top_bar(ctx);
        self.player_bar(ctx);
        self.rail(ctx);
        self.now_panel(ctx);

        // Main content
        let is_lyrics_view = self.view == View::Lyrics;
        let panel_bg = if is_lyrics_view { Color32::from_rgb(44, 22, 34) } else { SURFACE };
        egui::CentralPanel::default().frame(egui::Frame::none().fill(panel_bg).inner_margin(Margin { left: 30.0, right: 30.0, top: 10.0, bottom: 0.0 })).show(ctx, |ui| {
            let full = ctx.available_rect();
            let p = ui.painter();
            if is_lyrics_view {
                // Modern immersive full-canvas atmospheric gradient
                let (c0, c1) = (Color32::from_rgb(66, 30, 46), Color32::from_rgb(26, 13, 21));
                let mut m = Mesh::default();
                m.colored_vertex(full.left_top(), c0);
                m.colored_vertex(full.right_top(), c0);
                m.colored_vertex(full.left_bottom(), c1);
                m.colored_vertex(full.right_bottom(), c1);
                m.add_triangle(0, 1, 2);
                m.add_triangle(1, 3, 2);
                p.add(Shape::mesh(m));
            } else if let Some(pattern) = &self.pattern_tex {
                paint_geometric_pattern(p, full, pattern.id());
            }

            let key = self.view_key();
            // Adhan live notification banner
            if let Some((pname, _)) = self.adhan_banner.clone() {
                let adhan_on = self.prayer.is_adhan_playing();
                let (arect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 50.0), Sense::hover());
                let ap = ui.painter().clone();
                ap.rect_filled(arect, 14.0, WINE.gamma_multiply(0.32));
                ap.rect_stroke(arect, 14.0, Stroke::new(1.2_f32, GOLD.gamma_multiply(0.75)));
                let msg = format!("حان الآن موعد أذان صلاة {} — {}", pname, self.prayer_location_label());
                txt(&ap, pos2(arect.right() - 18.0, arect.center().y), Align2::RIGHT_CENTER, &msg, 14.5, TEXT, (arect.width() - 220.0).max(120.0));
                let mut bx = arect.left() + 18.0;
                if adhan_on {
                    let (sbtn, _) = pill_abs(ui, bx + 110.0, arect.center().y, "إيقاف الأذان", true, false);
                    if sbtn.clicked() {
                        self.prayer.stop_adhan();
                    }
                    bx += 126.0;
                }
                let (cbtn, _) = pill_abs(ui, bx + 72.0, arect.center().y, "إغلاق", false, false);
                if cbtn.clicked() {
                    self.prayer.stop_adhan();
                    self.adhan_banner = None;
                }
                ui.add_space(8.0);
            }
            ui.push_id(key, |ui| {
                egui::ScrollArea::vertical().scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).auto_shrink([false, false]).show_viewport(ui, |ui, viewport| {
                    let prayer_view = matches!(self.view, View::Prayer);
                    if !prayer_view {
                        ui.add_space(6.0);
                    }
                    match self.view.clone() {
                        View::Home => self.ui_home(ui),
                        View::Reciters => self.ui_reciters(ui),
                        View::Reciter(idx) => self.ui_reciter(ui, idx),
                        View::Podcasts => self.ui_podcasts(ui),
                        View::Podcast(idx) => self.ui_podcast_detail(ui, ctx, idx),
                        View::Liked => self.ui_liked(ui),
                        View::Lyrics => self.ui_lyrics(ui, ctx),
                        View::Azkar => self.azkar.show(ui, &mut self.mushaf),
                        View::Prayer => self.ui_prayer(ui, viewport.height()),
                        View::Settings => self.ui_settings(ui),
                        View::Privacy => self.ui_privacy(ui),
                        View::Search => self.ui_search(ui),
                    }
                    if !prayer_view {
                        ui.add_space(36.0);
                    }
                });
            });
        });

        #[cfg(windows)]
        {
            if self.settings.prayer_taskbar {
                let offset = self.settings.prayer_taskbar_offset;
                if let Some(widget) = &self.taskbar_prayer {
                    widget.set_offset(offset);
                } else {
                    self.taskbar_prayer = prayer_taskbar::PrayerTaskbar::new(self.prayer.display(), offset).ok();
                }
            } else {
                self.taskbar_prayer = None;
            }
        }
    }
}

// ───────────────────────────── Panels ─────────────────────────────
impl AdQuranApp {
    fn top_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::top("topbar")
            .exact_height(58.0)
            .show_separator_line(false)
            .frame(egui::Frame::none().fill(BG).inner_margin(Margin::symmetric(26.0, 0.0)))
            .show(ctx, |ui| {
                let row = ui.max_rect();
                let cy = row.center().y;
                let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                let drag_resp = ui.interact(row, ui.id().with("tb_drag"), Sense::click_and_drag());
                if drag_resp.double_clicked() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
                } else if drag_resp.drag_started_by(egui::PointerButton::Primary) {
                    ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                }

                self.top_window_controls(ui, pos2(row.left(), cy), maximized);
                let emblem_r = Rect::from_center_size(pos2(row.right() - 18.0, cy), Vec2::splat(36.0));
                if let Some(tex) = &self.logo_tex {
                    egui::Image::new((tex.id(), tex.size_vec2()))
                        .fit_to_exact_size(emblem_r.size())
                        .rounding(Rounding::same(10.0))
                        .paint_at(ui, emblem_r);
                }
                let brand = txt(ui.painter(), pos2(emblem_r.left() - 9.0, cy), Align2::RIGHT_CENTER,
                    "القرآن", 19.0, TEXT, 100.0);
                let menu_center = pos2(brand.left() - 29.0, cy);
                let sections = self.header_sections();
                let widths = sections.each_ref().map(|(label, _, _)| {
                    ui.painter().layout_no_wrap(a(label), FontId::proportional(15.0), TEXT).size().x + 20.0
                });
                let nav_gap = 4.0;
                let nav_width = widths.iter().sum::<f32>() + nav_gap * (sections.len() - 1) as f32;
                let nav_right = menu_center.x - 29.0;
                let search_start = row.left() + 118.0;
                let compact = nav_right - nav_width - 14.0 < search_start + 172.0;
                let search_end = if compact { nav_right } else { nav_right - nav_width - 14.0 };
                let search_width = (search_end - search_start).clamp(0.0, 420.0);
                if search_width >= 64.0 {
                    let half = search_width * 0.5;
                    let left = (row.center().x - half).min(search_end - search_width).max(search_start);
                    let cx = left + half;
                    self.top_search(ui, Rect::from_center_size(pos2(cx, cy), vec2(search_width, 38.0)));
                }
                if !compact {
                    let mut right = nav_right;
                    for ((label, view, active), width) in sections.into_iter().zip(widths) {
                        let rect = Rect::from_min_size(pos2(right - width, cy - 16.0), vec2(width, 32.0));
                        if nav_item(ui, rect, label, active).clicked() {
                            self.search.clear();
                            self.view = view;
                        }
                        right = rect.left() - nav_gap;
                    }
                }
                self.top_app_menu(ui, menu_center, compact);
            });
    }

    fn top_app_menu(&mut self, ui: &egui::Ui, center: Pos2, compact: bool) {
        let popup_id = ui.id().with("app_menu");
        let updates = self.updater.status();
        let has_update = matches!(&updates, updater::UpdateStatus::Available(_));
        let tooltip = if has_update {
            "قائمة البرنامج · يوجد تحديث جديد!"
        } else {
            "قائمة البرنامج"
        };
        let rect = Rect::from_center_size(center, Vec2::splat(34.0));
        let trigger = click(ui, rect, "app_menu_trigger").on_hover_text(a(tooltip));
        if trigger.clicked() {
            ui.memory_mut(|m| m.toggle_popup(popup_id));
        }
        let open = ui.memory(|m| m.is_popup_open(popup_id));
        trigger.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, open, tooltip));
        let hover = hov(ui, &trigger).max(if trigger.has_focus() || open { 1.0 } else { 0.0 });
        let p = ui.painter();
        let fill = if open { Color32::from_rgb(55, 30, 39) } else { CARD_HI };
        p.rect_filled(rect, 11.0, fill.gamma_multiply(hover));
        for offset in [-5.0, 0.0, 5.0] {
            p.circle_filled(center + vec2(offset, 0.0), 1.45, mix(MUTED, TEXT, hover));
        }
        if has_update {
            // Soft breathing notification lamp on the corner of the menu button
            let pulse = ((ui.input(|i| i.time) * 2.8).sin() as f32 * 0.5 + 0.5).clamp(0.0, 1.0);
            let lamp = center + vec2(11.0, -10.0);
            p.circle_filled(lamp, 6.2 + 2.4 * pulse, GOLD_HI.gamma_multiply(0.14 + 0.22 * pulse));
            p.circle_filled(lamp, 4.5, BG);
            p.circle_filled(lamp, 3.2, Color32::from_rgb(255, 76, 86));
            p.circle_filled(lamp + vec2(-0.8, -0.8), 1.0, Color32::from_white_alpha(190));
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(80));
        }
        if !open {
            return;
        }

        let anchor = rect.right_bottom() + vec2(0.0, 12.0);
        let max_height = (ui.ctx().screen_rect().bottom() - anchor.y - 26.0).max(80.0);
        let popup = egui::Area::new(popup_id)
            .kind(egui::UiKind::Popup)
            .order(egui::Order::Foreground)
            .pivot(Align2::RIGHT_TOP)
            .fixed_pos(anchor)
            .default_width(264.0)
            .show(ui.ctx(), |ui| {
                egui::Frame::none()
                    .fill(Color32::from_rgb(27, 23, 27))
                    .stroke(Stroke::new(1.0_f32, Color32::from_white_alpha(16)))
                    .rounding(Rounding::same(14.0))
                    .inner_margin(Margin::same(8.0))
                    .shadow(Shadow { offset: vec2(0.0, 10.0), blur: 28.0, spread: 0.0,
                        color: Color32::from_black_alpha(130) })
                    .show(ui, |ui| {
                        egui::ScrollArea::vertical().max_height(max_height).auto_shrink([true, true])
                            .show(ui, |ui| self.app_menu_content(ui, compact, updates)).inner
                    }).inner
            });

        if let Some(view) = popup.inner {
            self.search.clear();
            self.view = view;
            ui.memory_mut(|m| m.close_popup());
        } else if ui.input(|i| i.key_pressed(egui::Key::Escape))
            || (trigger.clicked_elsewhere() && popup.response.clicked_elsewhere())
        {
            ui.memory_mut(|m| m.close_popup());
        }
    }

    fn app_menu_content(&mut self, ui: &mut egui::Ui, compact: bool, updates: updater::UpdateStatus) -> Option<View> {
        ui.spacing_mut().item_spacing.y = 2.0;
        let enhance = self.settings.enhance;
        if app_menu_row(ui, "تنقية الصوت", Some(enhance), |p, c, col| {
            ic_sparkle(p, c, 17.0, if enhance { GOLD_HI } else { col }, enhance);
        }) {
            self.set_audio_enhancement(!enhance);
        }
        ui.add_space(4.0);

        let mut destination = None;
        if app_menu_row(ui, "المفضلة", None, |p, c, col| ic_heart(p, c, 16.0, col, false)) {
            destination = Some(View::Liked);
        }
        if app_menu_row(ui, "الإعدادات", None, |p, c, col| {
            for (y, x) in [(-4.0, -2.0), (0.0, 3.0), (4.0, -1.0)] {
                p.line_segment([c + vec2(-6.0, y), c + vec2(6.0, y)], Stroke::new(1.25_f32, col));
                p.circle_filled(c + vec2(x, y), 1.7, col);
            }
        }) {
            destination = Some(View::Settings);
        }
        if app_menu_row(ui, "الخصوصية والأمان", None, |p, c, col| {
            let stroke = Stroke::new(1.25_f32, col);
            let body = Rect::from_center_size(c + vec2(0.0, 2.5), vec2(12.0, 8.0));
            p.rect_stroke(body, 2.0, stroke);
            arc(p, c - vec2(0.0, 1.5), 3.6, 180.0, 360.0, stroke);
        }) {
            destination = Some(View::Privacy);
        }

        ui.add_space(5.0);
        let (sep_exit, _) = ui.allocate_exact_size(vec2(248.0, 1.0), Sense::hover());
        ui.painter().rect_filled(sep_exit, 0.0, Color32::from_white_alpha(20));
        ui.add_space(5.0);

        if app_menu_row(ui, "خروج نهائي", None, |p, c, col| {
            let stroke = Stroke::new(1.3_f32, col);
            // Door frame (open on left for RTL exit arrow)
            p.add(Shape::line(
                vec![
                    c + vec2(-1.0, -6.0),
                    c + vec2(5.5, -6.0),
                    c + vec2(5.5, 6.0),
                    c + vec2(-1.0, 6.0),
                ],
                stroke,
            ));
            // Arrow pointing left (exit)
            p.line_segment([c + vec2(2.0, 0.0), c + vec2(-6.0, 0.0)], stroke);
            p.add(Shape::line(
                vec![c + vec2(-3.0, -3.0), c + vec2(-6.0, 0.0), c + vec2(-3.0, 3.0)],
                stroke,
            ));
        }) {
            self.force_exit = true;
            self.save_current_progress(true);
            ui.memory_mut(|m| m.close_popup());
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }

        ui.add_space(5.0);
        let (sep, _) = ui.allocate_exact_size(vec2(248.0, 1.0), Sense::hover());
        ui.painter().rect_filled(sep, 0.0, Color32::from_white_alpha(20));
        ui.add_space(6.0);
        self.app_menu_updates(ui, updates);
        if compact {
            ui.add_space(6.0);
            let (sep2, _) = ui.allocate_exact_size(vec2(248.0, 1.0), Sense::hover());
            ui.painter().rect_filled(sep2, 0.0, Color32::from_white_alpha(20));
            ui.add_space(6.0);
            let (title, _) = ui.allocate_exact_size(vec2(248.0, 24.0), Sense::hover());
            txt(ui.painter(), title.right_center() - vec2(13.0, 0.0), Align2::RIGHT_CENTER,
                "الأقسام", 14.0, MUTED, title.width() - 26.0);
            for (label, view, _) in self.header_sections() {
                if app_menu_row(ui, label, None, |p, c, col| {
                    p.add(Shape::line(vec![c + vec2(2.0, -4.0), c + vec2(-2.0, 0.0), c + vec2(2.0, 4.0)],
                        Stroke::new(1.4_f32, col)));
                }) {
                    destination = Some(view);
                }
            }
        }
        destination
    }

    fn app_menu_updates(&mut self, ui: &mut egui::Ui, updates: updater::UpdateStatus) {
        use updater::UpdateStatus;

        let downloading = self.updater.downloading.load(Ordering::Relaxed);
        let width = 248.0;

        // Section heading (Spotify "Your Updates" style, RTL)
        let (hdr, _) = ui.allocate_exact_size(vec2(width, 28.0), Sense::hover());
        txt(
            ui.painter(),
            pos2(hdr.right() - 12.0, hdr.center().y),
            Align2::RIGHT_CENTER,
            "تحديثات البرنامج",
            15.5,
            TEXT,
            width - 80.0,
        );
        if matches!(&updates, UpdateStatus::Available(_)) {
            let badge = Rect::from_center_size(pos2(hdr.left() + 30.0, hdr.center().y), vec2(40.0, 19.0));
            ui.painter().rect_filled(badge, 9.5, GOLD.gamma_multiply(0.24));
            ui.painter().rect_stroke(badge, 9.5, Stroke::new(1.0_f32, GOLD_HI.gamma_multiply(0.7)));
            txt(ui.painter(), badge.center(), Align2::CENTER_CENTER, "جديد", 11.5, GOLD_HI, 36.0);
        }

        let (headline, subtitle) = match &updates {
            UpdateStatus::Checking => (
                "جارٍ التحقق من التحديثات…".to_string(),
                format!("الإصدار الحالي {} — يتم الفحص الآن.", env!("CARGO_PKG_VERSION")),
            ),
            UpdateStatus::Current => (
                "أنت على آخر إصدار".to_string(),
                format!(
                    "الإصدار {} — ستظهر هنا إشعارات التحديثات الجديدة فور توفرها.",
                    env!("CARGO_PKG_VERSION")
                ),
            ),
            UpdateStatus::Available(info) if downloading => (
                format!("جارٍ تحميل الإصدار {}", info.version),
                "سيتم التثبيت تلقائياً فور اكتمال التحميل.".to_string(),
            ),
            UpdateStatus::Available(info) => (
                format!("الإصدار {} متاح الآن", info.version),
                info.notes
                    .first()
                    .cloned()
                    .unwrap_or_else(|| "يتوفر إصدار جديد من AD Quran جاهز للتثبيت.".to_string()),
            ),
            UpdateStatus::Unavailable => (
                "تعذّر التحقق من التحديثات".to_string(),
                "تحقق من اتصال الإنترنت ثم أعد المحاولة.".to_string(),
            ),
        };

        let sub_lines = wrap_lines(ui.painter(), &subtitle, 12.5, width - 36.0, true);
        let sub_count = sub_lines.len().min(3);
        let body_h = 68.0 + sub_count as f32 * 18.0 + 10.0;
        let (rect, _) = ui.allocate_exact_size(vec2(width, body_h), Sense::hover());
        let p = ui.painter();
        let cx = rect.center().x;

        // Centered status icon
        let icon_c = pos2(cx, rect.top() + 24.0);
        match &updates {
            UpdateStatus::Current => {
                p.add(Shape::line(
                    vec![
                        icon_c + vec2(-10.0, 0.5),
                        icon_c + vec2(-2.5, 8.0),
                        icon_c + vec2(11.0, -7.0),
                    ],
                    Stroke::new(2.2_f32, TEXT),
                ));
            }
            UpdateStatus::Available(_) if downloading => {
                let phase = (ui.input(|i| i.time) * 4.0) as f32;
                for (idx, dx) in [-10.0_f32, 0.0, 10.0].into_iter().enumerate() {
                    let pulse = 0.35 + 0.65 * ((phase - idx as f32 * 0.9).sin() * 0.5 + 0.5);
                    p.circle_filled(icon_c + vec2(dx, 0.0), 3.2, GOLD_HI.gamma_multiply(pulse));
                }
            }
            UpdateStatus::Available(_) => {
                p.circle_filled(icon_c, 16.0, GOLD.gamma_multiply(0.18));
                let stroke = Stroke::new(2.0_f32, GOLD_HI);
                p.line_segment([icon_c - vec2(0.0, 8.0), icon_c + vec2(0.0, 4.0)], stroke);
                p.add(Shape::line(
                    vec![
                        icon_c + vec2(-5.5, -1.0),
                        icon_c + vec2(0.0, 4.5),
                        icon_c + vec2(5.5, -1.0),
                    ],
                    stroke,
                ));
                p.line_segment([icon_c + vec2(-7.5, 8.5), icon_c + vec2(7.5, 8.5)], stroke);
            }
            UpdateStatus::Checking => {
                let phase = (ui.input(|i| i.time) * 3.5) as f32;
                for (idx, dx) in [-9.0_f32, 0.0, 9.0].into_iter().enumerate() {
                    let pulse = 0.45 + 0.55 * ((phase - idx as f32 * 0.9).sin() * 0.5 + 0.5);
                    p.circle_filled(icon_c + vec2(dx, 0.0), 2.8, MUTED.gamma_multiply(pulse));
                }
            }
            UpdateStatus::Unavailable => {
                p.circle_stroke(icon_c, 9.5, Stroke::new(1.7_f32, MUTED));
                p.line_segment([icon_c - vec2(0.0, 4.5), icon_c + vec2(0.0, 1.0)], Stroke::new(1.8_f32, MUTED));
                p.circle_filled(icon_c + vec2(0.0, 4.8), 1.3, MUTED);
            }
        }

        // Centered headline
        txt(p, pos2(cx, rect.top() + 52.0), Align2::CENTER_CENTER, &headline, 15.0, TEXT, width - 24.0);

        // Centered wrapped subtitle
        for (i, line) in sub_lines.iter().take(sub_count).enumerate() {
            let y = rect.top() + 74.0 + i as f32 * 18.0;
            txt(p, pos2(cx, y), Align2::CENTER_CENTER, line, 12.5, MUTED, width - 28.0);
        }

        match updates {
            UpdateStatus::Available(info) if !downloading => {
                // Primary full-width update CTA button
                let (btn_slot, _) = ui.allocate_exact_size(vec2(width, 38.0), Sense::hover());
                let btn_rect = btn_slot.shrink2(vec2(10.0, 2.0));
                let btn_resp = click(ui, btn_rect, "app_menu_update_now");
                let bt = hov(ui, &btn_resp);
                let bp = ui.painter();
                bp.rect_filled(btn_rect, 11.0, mix(GOLD, GOLD_HI, bt));
                txt(bp, btn_rect.center(), Align2::CENTER_CENTER, "تحديث الآن", 14.5, Color32::WHITE, btn_rect.width() - 16.0);
                if btn_resp.clicked() {
                    self.updater.start_silent_update(info.download_url);
                }

                // Expandable release notes inside the menu
                if !info.notes.is_empty() {
                    ui.add_space(4.0);
                    let toggle_lbl = if self.show_update_notes { "إخفاء ما الجديد" } else { "ما الجديد في هذا الإصدار؟" };
                    let (t_slot, _) = ui.allocate_exact_size(vec2(width, 28.0), Sense::hover());
                    let t_rect = t_slot.shrink2(vec2(10.0, 0.0));
                    let t_resp = click(ui, t_rect, "app_menu_update_notes");
                    let tt = hov(ui, &t_resp);
                    ui.painter().rect_filled(t_rect, 9.0, Color32::from_white_alpha((12.0 * tt) as u8));
                    txt(ui.painter(), t_rect.center(), Align2::CENTER_CENTER, toggle_lbl, 12.5, mix(MUTED, TEXT, tt), t_rect.width() - 12.0);
                    if t_resp.clicked() {
                        self.show_update_notes = !self.show_update_notes;
                    }

                    if self.show_update_notes {
                        ui.add_space(4.0);
                        let mut wrapped_items: Vec<Vec<String>> = Vec::new();
                        let mut total_lines = 0usize;
                        for note in info.notes.iter().take(5) {
                            let lines = wrap_lines(ui.painter(), note, 12.0, width - 48.0, true);
                            total_lines += lines.len().max(1);
                            wrapped_items.push(lines);
                        }
                        let card_h = 16.0 + total_lines as f32 * 17.5 + (wrapped_items.len().saturating_sub(1)) as f32 * 5.0;
                        let (n_slot, _) = ui.allocate_exact_size(vec2(width, card_h), Sense::hover());
                        let n_rect = n_slot.shrink2(vec2(10.0, 0.0));
                        let np = ui.painter();
                        np.rect_filled(n_rect, 10.0, Color32::from_rgb(20, 17, 21));
                        np.rect_stroke(n_rect, 10.0, Stroke::new(1.0_f32, Color32::from_white_alpha(12)));
                        let mut y = n_rect.top() + 14.0;
                        for lines in wrapped_items {
                            np.circle_filled(pos2(n_rect.right() - 12.0, y), 2.5, GOLD_HI);
                            for line in lines {
                                txt(np, pos2(n_rect.right() - 22.0, y), Align2::RIGHT_CENTER, &line, 12.0, TEXT, n_rect.width() - 32.0);
                                y += 17.5;
                            }
                            y += 5.0;
                        }
                    }
                }
                ui.add_space(4.0);
            }
            UpdateStatus::Unavailable => {
                if app_menu_row(ui, "إعادة التحقق", None, |p, c, col| ic_search(p, c, 15.0, col)) {
                    self.updater.check_for_updates();
                }
            }
            UpdateStatus::Checking | UpdateStatus::Available(_) => {
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(120));
            }
            UpdateStatus::Current => {}
        }
    }

    fn set_audio_enhancement(&mut self, enabled: bool) {
        self.settings.enhance = enabled;
        self.audio.enhance.store(enabled, Ordering::SeqCst);
        save_settings(&self.settings);
    }

    fn top_window_controls(&self, ui: &egui::Ui, left: Pos2, maximized: bool) {
        let p = ui.painter();
        let close_label = if cfg!(windows) && self.settings.close_to_tray {
            "إخفاء البرنامج بجوار ساعة ويندوز"
        } else {
            "إغلاق النافذة"
        };
        let maximize_label = if maximized { "استعادة حجم النافذة" } else { "تكبير النافذة" };
        for (index, (label, command)) in [
            (close_label, egui::ViewportCommand::Close),
            (maximize_label, egui::ViewportCommand::Maximized(!maximized)),
            ("تصغير النافذة", egui::ViewportCommand::Minimized(true)),
        ].into_iter().enumerate() {
            let c = left + vec2(19.0 + index as f32 * 34.0, 0.0);
            let rect = Rect::from_center_size(c, vec2(32.0, 28.0));
            let resp = click(ui, rect, ("wb", index)).on_hover_text(a(label));
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
            let hover = hov(ui, &resp).max(if resp.has_focus() { 1.0 } else { 0.0 });
            let highlight = if index == 0 { Color32::from_rgb(103, 28, 37) } else { CARD_HI };
            p.rect_filled(rect, 8.0, highlight.gamma_multiply(hover));
            let stroke = Stroke::new(1.4_f32, mix(MUTED, TEXT, hover));
            match index {
                0 => {
                    p.line_segment([c - vec2(4.0, 4.0), c + vec2(4.0, 4.0)], stroke);
                    p.line_segment([c + vec2(-4.0, 4.0), c + vec2(4.0, -4.0)], stroke);
                }
                1 if maximized => {
                    p.add(Shape::line(vec![c + vec2(-2.0, -4.5), c + vec2(4.5, -4.5), c + vec2(4.5, 2.0)], stroke));
                    p.rect_stroke(Rect::from_center_size(c + vec2(-1.5, 1.5), Vec2::splat(7.0)), 1.0, stroke);
                }
                1 => { p.rect_stroke(Rect::from_center_size(c, Vec2::splat(9.0)), 1.5, stroke); }
                _ => { p.line_segment([c - vec2(5.0, 0.0), c + vec2(5.0, 0.0)], stroke); }
            }
            if resp.clicked() {
                ui.ctx().send_viewport_cmd(command);
            }
        }
    }

    fn top_search(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let focus_id = ui.id().with("search_box");
        let focused = ui.memory(|m| m.has_focus(focus_id));
        let focus = ui.ctx().animate_bool_with_time(focus_id.with("focus"), focused, 0.14);
        let hover = ui.ctx().animate_bool_with_time(
            focus_id.with("hover"), ui.rect_contains_pointer(rect), 0.14,
        );
        let surface = mix(Color32::from_rgb(25, 24, 28), CARD_HI, hover);
        let surface = mix(surface, Color32::from_rgb(38, 28, 33), focus);
        ui.painter().rect_filled(rect, 15.0, surface);
        let icon = pos2(rect.right() - 22.0, rect.center().y);
        ic_search(ui.painter(), icon, 18.0, mix(MUTED, GOLD_HI, focus));

        let icon_rect = Rect::from_center_size(icon, vec2(34.0, rect.height()));
        if click(ui, icon_rect, "focus_top_search").clicked() {
            ui.memory_mut(|m| m.request_focus(focus_id));
        }
        let inner = Rect::from_min_max(rect.min + vec2(15.0, 4.0), rect.max - vec2(42.0, 4.0));
        let resp = ui.put(inner, egui::TextEdit::singleline(&mut self.search)
            .id(focus_id)
            .frame(false)
            .font(FontId::proportional(15.0))
            .text_color(Color32::TRANSPARENT)
            .horizontal_align(Align::Max)
            .vertical_align(Align::Center)
            .hint_text(egui::RichText::new(a("ابحث عن قارئ أو سورة...")).color(MUTED))
            .desired_width(inner.width()));
        if !self.search.is_empty() {
            txt(ui.painter(), inner.right_center(), Align2::RIGHT_CENTER, &self.search, 15.0, TEXT, inner.width());
        }
        if resp.changed() {
            self.view = if self.search.trim().is_empty() { View::Home } else { View::Search };
        }
    }

    fn header_sections(&self) -> [(&'static str, View, bool); 5] {
        [
            ("الرئيسية", View::Home, matches!(self.view, View::Home)),
            ("القراء", View::Reciters, matches!(self.view, View::Reciters | View::Reciter(_))),
            ("مواقيت الصلاة", View::Prayer, matches!(self.view, View::Prayer)),
            ("بودكاست وقصص", View::Podcasts, matches!(self.view, View::Podcasts | View::Podcast(_))),
            ("أذكار", View::Azkar, matches!(self.view, View::Azkar)),
        ]
    }

    fn rail(&mut self, ctx: &egui::Context) {
        egui::SidePanel::right("rail")
            .exact_width(86.0)
            .show_separator_line(false)
            .frame(egui::Frame::none().fill(BG).inner_margin(Margin::symmetric(15.0, 8.0)))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).auto_shrink([false, false]).show(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        // Home + Favorites tiles
                        for (label, view, active) in [
                            ("الرئيسية", View::Home, matches!(self.view, View::Home)),
                            ("المفضلة", View::Liked, matches!(self.view, View::Liked)),
                        ] {
                            let (rect, resp) = ui.allocate_exact_size(Vec2::splat(52.0), Sense::click());
                            let resp = resp.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(a(label));
                            resp.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::Button, true, active, label));
                            let t = hov(ui, &resp);
                            let p = ui.painter();
                            let bg = if active { GOLD.gamma_multiply(0.18) } else { mix(CARD, CARD_HI, t) };
                            p.rect_filled(rect, 17.0, bg);
                            if active || resp.has_focus() {
                                p.rect_stroke(rect.shrink(0.5), 17.0, Stroke::new(1.0_f32, GOLD.gamma_multiply(0.45)));
                            }
                            let col = if active { GOLD_HI } else { mix(MUTED, TEXT, t) };
                            if matches!(view, View::Home) {
                                ic_home(p, rect.center(), 24.0, col);
                            } else {
                                ic_heart(p, rect.center(), 24.0, col, active);
                            }
                            if resp.clicked() {
                                self.search.clear();
                                self.view = view;
                            }
                            ui.add_space(6.0);
                        }
                        ui.add_space(6.0);
                        let (line, _) = ui.allocate_exact_size(vec2(30.0, 1.0), Sense::hover());
                        ui.painter().rect_filled(line, 0.0, Color32::from_white_alpha(20));
                        ui.add_space(12.0);

                        for idx in 0..RECITERS.len() {
                            let (name, img) = (RECITERS[idx].name, RECITERS[idx].image);
                            if img.is_empty() {
                                continue;
                            }
                            let (slot, resp) = ui.allocate_exact_size(Vec2::splat(54.0), Sense::click());
                            let resp = resp.on_hover_cursor(CursorIcon::PointingHand).on_hover_text(a(name));
                            let t = hov(ui, &resp);
                            let active = self.view == View::Reciter(idx);
                            let rect = Rect::from_center_size(slot.center(), Vec2::splat(46.0 * (1.0 + 0.09 * t)));
                            self.image_box(ui, rect, img, rect.width() / 2.0, name);
                            if active {
                                ui.painter().circle_stroke(rect.center(), rect.width() / 2.0 + 3.0, Stroke::new(2.0_f32, GOLD));
                            }
                            if resp.clicked() {
                                self.open_reciter(idx, None);
                            }
                            ui.add_space(6.0);
                        }
                    });
                });
            });
    }

    fn now_panel(&mut self, ctx: &egui::Context) {
        let Some(track) = self.track.clone() else { return };
        if !self.now_panel_visible(ctx) {
            return;
        }
        egui::SidePanel::left("now_panel")
            .exact_width(330.0)
            .show_separator_line(false)
            .frame(egui::Frame::none().fill(BG).inner_margin(Margin::symmetric(22.0, 10.0)))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let w = ui.available_width();
                        let (hr, _) = ui.allocate_exact_size(vec2(w, 30.0), Sense::hover());
                        txt(&ui.painter().clone(), hr.right_center(), Align2::RIGHT_CENTER, "يُشغَّل الآن", 14.0, MUTED, w);
                        let hide = txt(ui.painter(), hr.left_center(), Align2::LEFT_CENTER, "إخفاء", 13.0, MUTED, w);
                        if text_link(ui, hide, "now_hide", "إخفاء لوحة التشغيل") {
                            self.now_panel_override = Some(false);
                            ctx.request_repaint();
                            return;
                        }
                        ui.add_space(8.0);
                        let (art_rect, _) = ui.allocate_exact_size(Vec2::splat(w), Sense::hover());
                        ui.painter().add(Shadow { offset: vec2(0.0, 16.0), blur: 36.0, spread: 0.0, color: Color32::from_black_alpha(160) }.as_shape(art_rect, Rounding::same(22.0)));
                        match &track {
                            Track::Surah { num, .. } => self.cover_art(ui, art_rect, *num, 22.0, None),
                            Track::PodcastEp { pod_idx, .. } => self.image_box(ui, art_rect, PODCASTS[*pod_idx].cover, 22.0, PODCASTS[*pod_idx].title),
                        }
                        ui.add_space(18.0);
                        let (title, sub) = match &track {
                            Track::Surah { rec_idx, num } => (format!("سورة {}", SURAHS[*num - 1]), RECITERS[*rec_idx].name.to_string()),
                            Track::PodcastEp { pod_idx, title, .. } => (title.clone(), PODCASTS[*pod_idx].speaker.to_string()),
                        };
                        let (r1, _) = ui.allocate_exact_size(vec2(w, 34.0), Sense::hover());
                        let title_rect = txt(ui.painter(), r1.right_center(), Align2::RIGHT_CENTER, &title, 24.0, TEXT, w);
                        let (r2, _) = ui.allocate_exact_size(vec2(w, 24.0), Sense::hover());
                        let name_rect = txt(ui.painter(), r2.right_center(), Align2::RIGHT_CENTER, &sub, 14.0, MUTED, w);
                        ui.add_space(14.0);

                        match track {
                            Track::Surah { rec_idx, num } => {
                                let cover = click(ui, art_rect, "now_recitation_cover")
                                    .on_hover_text(a("فتح سور المصحف"));
                                let open = text_link(ui, title_rect, "now_recitation_title", "فتح سور المصحف");
                                if cover.clicked() || open {
                                    self.open_reciter(rec_idx, Some(num));
                                    ctx.request_repaint();
                                    return;
                                }
                                if text_link(ui, name_rect, "now_reciter_name", "فتح صفحة القارئ") {
                                    self.open_reciter(rec_idx, None);
                                    ctx.request_repaint();
                                    return;
                                }
                                // Modern Live Mini Synced Ayahs Card
                                self.mini_lyrics_card(ui, ctx, rec_idx, num, w);
                                ui.add_space(12.0);
                                self.info_card(ui, "np_info", "بيانات التلاوة", RECITERS[rec_idx].riwayah, false);
                                ui.add_space(10.0);
                                let next = (num % 114) + 1;
                                if self.info_card(ui, "np_next", "التالي في القائمة", &format!("سورة {}", SURAHS[next - 1]), true).clicked() {
                                    self.play_surah(rec_idx, next);
                                }
                            }
                            Track::PodcastEp { pod_idx, ep_idx, url, .. } => {
                                self.info_card(ui, "np_info", "السلسلة", PODCASTS[pod_idx].title, false);
                                ui.add_space(10.0);
                                let next = self.podcast_episode_position(pod_idx, ep_idx, &url)
                                    .map(|(index, count)| (index + 1) % count);
                                let next_ep_title = next.and_then(|next| self
                                    .pod_eps
                                    .lock()
                                    .ok()
                                    .and_then(|m| m.get(PODCASTS[pod_idx].id)?.get(next).map(|ep| ep.name.clone())))
                                    .unwrap_or_else(|| "تشغيل الحلقة التالية".to_string());
                                if self.info_card(ui, "np_next", "الحلقة التالية", &next_ep_title, true).clicked() {
                                    self.play_next();
                                }
                            }
                        }
                        ui.add_space(12.0);
                    });
            });
    }

    fn now_panel_visible(&self, ctx: &egui::Context) -> bool {
        self.track.is_some()
            && self.view != View::Lyrics
            && ctx.screen_rect().width() >= 1100.0
            && self.now_panel_override.unwrap_or_else(|| {
                self.settings.show_now_panel && (self.audio.has_sink() || self.audio.is_loading())
            })
    }

    /// Compact Modern live synced Ayahs card inside the Now-Playing sidebar.
    fn mini_lyrics_card(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, rec_idx: usize, num: usize, w: f32) {
        let rec = &RECITERS[rec_idx];
        self.ensure_surah_lyrics_loaded(ctx, rec.id, num);
        let ayahs = self.ayah_cache.lock().ok().and_then(|m| m.get(&num).cloned());
        let timings = self.timing_cache.lock().ok().and_then(|m| m.get(&(rec.id, num)).cloned());

        let card_h = 264.0;
        let (rect, _) = ui.allocate_exact_size(vec2(w, card_h), Sense::hover());
        let p = ui.painter().clone();
        rounded_grad(&p, rect, 18.0, |q| {
            let t = ((q.y - rect.top()) / rect.height()).clamp(0.0, 1.0);
            mix(Color32::from_rgb(66, 30, 44), Color32::from_rgb(38, 18, 28), t)
        });
        p.rect_stroke(rect, 18.0, Stroke::new(1.0_f32, Color32::from_white_alpha(20)));

        // Header: "الآيات" + expand pill
        txt(&p, pos2(rect.right() - 16.0, rect.top() + 22.0), Align2::RIGHT_CENTER, "الآيات", 13.5, Color32::from_white_alpha(220), 120.0);
        let exp_r = Rect::from_min_size(pos2(rect.left() + 12.0, rect.top() + 10.0), vec2(74.0, 26.0));
        let exp_resp = click(ui, exp_r, "mini_lyr_exp");
        let et = hov(ui, &exp_resp);
        p.rect_filled(exp_r, 13.0, Color32::from_white_alpha((220.0 + 35.0 * et) as u8));
        txt(&p, exp_r.center(), Align2::CENTER_CENTER, "توسيع", 12.0, Color32::from_rgb(18, 14, 18), 70.0);
        if exp_resp.clicked() {
            self.view = View::Lyrics;
        }

        let Some(list) = ayahs.filter(|v| !v.is_empty()) else {
            txt(&p, rect.center(), Align2::CENTER_CENTER, "جاري تحميل الآيات...", 13.0, Color32::from_white_alpha(160), w - 32.0);
            return;
        };

        let elapsed_ms = (self.audio.elapsed_f32() * 1000.0) as u64;
        let active_idx = timings
            .as_ref()
            .and_then(|ts| {
                ts.iter()
                    .find(|t| elapsed_ms >= t.start_ms && elapsed_ms < t.end_ms)
                    .or_else(|| ts.iter().rev().find(|t| elapsed_ms >= t.start_ms))
                    .map(|t| t.ayah.saturating_sub(1))
            })
            .unwrap_or(0)
            .min(list.len().saturating_sub(1));

        let start = active_idx.saturating_sub(1);
        let end = (start + 3).min(list.len());
        let text_w = w - 28.0;
        let mut y = rect.top() + 44.0;
        let bottom_limit = rect.bottom() - 10.0;

        for idx in start..end {
            if y + 26.0 > bottom_limit {
                break;
            }
            let item = &list[idx];
            let is_active = idx == active_idx;
            let is_past = idx < active_idx;
            let mkey = format!("mini_{}_{}", num, item.number);
            if let Some((tid, msz)) = self.mushaf.render_block(ctx, &mkey, &item.text, 16.0, text_w, false) {
                let avail_h = (bottom_limit - y).max(0.0);
                let draw_h = msz.y.min(avail_h);
                if draw_h < 18.0 {
                    break;
                }
                let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, (draw_h / msz.y).clamp(0.0, 1.0)));
                let row_r = Rect::from_min_size(pos2(rect.right() - 14.0 - msz.x, y), vec2(msz.x, draw_h));
                let rresp = click(ui, row_r, ("m_ayah", num, item.number));
                let rt = hov(ui, &rresp);

                let base_col = if is_active {
                    Color32::WHITE
                } else if is_past {
                    Color32::from_rgba_unmultiplied(255, 255, 255, 130)
                } else {
                    Color32::from_rgba_unmultiplied(245, 215, 224, 110)
                };
                let col = mix(base_col, Color32::WHITE, rt * 0.7);
                egui::Image::new((tid, msz)).uv(uv).tint(col).paint_at(ui, row_r);

                if rresp.clicked() {
                    if let Some(ts) = timings.as_ref() {
                        if let Some(tm) = ts.iter().find(|x| x.ayah == item.number) {
                            self.audio.seek_secs(tm.start_ms as f32 / 1000.0);
                            self.last_active_ayah = item.number;
                        }
                    }
                }
                y += draw_h + 6.0;
            }
        }
    }

    fn player_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("player")
            .exact_height(98.0)
            .frame(egui::Frame::none().fill(BG).inner_margin(Margin::symmetric(24.0, 0.0)))
            .show(ctx, |ui| {
                let rect = ui.max_rect();
                let p = ui.painter().clone();
                p.line_segment(
                    [pos2(rect.left() - 24.0, rect.top()), pos2(rect.right() + 24.0, rect.top())],
                    Stroke::new(1.0_f32, Color32::from_white_alpha(12)),
                );
                let cy = rect.center().y;

                // ── right: track info ──
                enum PlayerLike {
                    Surah(usize, usize),
                    Podcast(usize, String, String),
                }
                let (title, sub, art_url, like_key) = match &self.track {
                    Some(Track::Surah { rec_idx, num }) => (
                        format!("سورة {}", SURAHS[*num - 1]),
                        RECITERS[*rec_idx].name.to_string(),
                        RECITERS[*rec_idx].image,
                        Some(PlayerLike::Surah(*rec_idx, *num)),
                    ),
                    Some(Track::PodcastEp { pod_idx, title, url, .. }) => (
                        title.clone(),
                        PODCASTS[*pod_idx].speaker.to_string(),
                        PODCASTS[*pod_idx].cover,
                        Some(PlayerLike::Podcast(*pod_idx, title.clone(), url.clone())),
                    ),
                    None => ("اختر سورة للاستماع".to_string(), "ابدأ بأي قارئ من القائمة".to_string(), RECITERS[0].image, None),
                };
                let art = Rect::from_center_size(pos2(rect.right() - 30.0, cy), Vec2::splat(62.0));
                self.image_box(ui, art, art_url, 14.0, &sub);
                let xr = art.left() - 16.0;
                let tr = txt(&p, pos2(xr, cy - 11.0), Align2::RIGHT_CENTER, &title, 15.5, TEXT, 200.0);
                let name_rect = txt(&p, pos2(xr, cy + 11.0), Align2::RIGHT_CENTER, &sub, 12.5, MUTED, 200.0);
                if let Some(PlayerLike::Surah(rec_idx, num)) = &like_key {
                    let avatar = click(ui, art, "player_reciter_photo").on_hover_text(a("فتح صفحة القارئ"));
                    let name = text_link(ui, name_rect, "player_reciter_name", "فتح صفحة القارئ");
                    if avatar.clicked() || name {
                        self.open_reciter(*rec_idx, None);
                    }
                    if text_link(ui, tr, "player_recitation_title", "فتح سور المصحف") {
                        self.open_reciter(*rec_idx, Some(*num));
                    }
                }
                if let Some(lk) = like_key {
                    let liked = match &lk {
                        PlayerLike::Surah(ri, n) => self.is_liked(RECITERS[*ri].id, *n),
                        PlayerLike::Podcast(_, _, u) => self.is_liked_ep(u),
                    };
                    let r = icon_btn(ui, pos2(tr.left() - 22.0, cy - 11.0), 34.0, "pl_heart", |p, c, t| {
                        if liked {
                            ic_heart(p, c, 18.0 * (1.0 + 0.12 * t), ROSE, true);
                        } else {
                            ic_heart(p, c, 18.0 * (1.0 + 0.12 * t), mix(MUTED, TEXT, t), false);
                        }
                    });
                    if r.clicked() {
                        match lk {
                            PlayerLike::Surah(ri, n) => self.toggle_like(ri, n),
                            PlayerLike::Podcast(pi, ep_name, u) => self.toggle_like_ep(pi, ep_name, u),
                        }
                    }
                }

                // ── center: controls + progress ──
                let cw = (rect.width() - 600.0).clamp(300.0, 560.0);
                let cx = rect.center().x;
                let cy1 = rect.top() + 33.0;
                let playing = self.track.is_some() && !self.audio.is_paused() && !self.audio.is_finished();
                let loading = self.audio.is_loading();

                let r = icon_btn(ui, pos2(cx - 112.0, cy1), 36.0, "pl_rep", |p, c, t| {
                    let col = if self.repeat { GOLD } else { mix(MUTED, TEXT, t) };
                    ic_repeat(p, c, 20.0, col);
                });
                if r.clicked() {
                    self.repeat = !self.repeat;
                }
                let r = icon_btn(ui, pos2(cx - 58.0, cy1), 38.0, "pl_prev", |p, c, t| ic_skip(p, c, 18.0, mix(Color32::from_rgb(200, 200, 205), Color32::WHITE, t), false));
                if r.clicked() {
                    self.play_prev();
                }

                // play button
                let prect = Rect::from_center_size(pos2(cx, cy1), Vec2::splat(46.0));
                let presp = click(ui, prect, "pl_play");
                let pt = hov(ui, &presp);
                p.add(Shadow { offset: vec2(0.0, 4.0), blur: 14.0, spread: 0.0, color: GOLD.gamma_multiply(0.25 * pt) }.as_shape(prect, Rounding::same(23.0)));
                p.circle_filled(pos2(cx, cy1), 23.0 * (1.0 + 0.05 * pt), mix(TEXT, GOLD_HI, pt));
                if loading {
                    let t0 = ui.input(|i| i.time) as f32 * 5.0;
                    let dark = Color32::from_rgb(16, 16, 18);
                    arc(&p, pos2(cx, cy1), 9.0, t0.to_degrees(), t0.to_degrees() + 250.0, Stroke::new(2.6_f32, dark));
                } else if playing {
                    ic_pause(&p, pos2(cx, cy1), 18.0, Color32::from_rgb(16, 16, 18));
                } else {
                    ic_play(&p, pos2(cx + 1.0, cy1), 18.0, Color32::from_rgb(16, 16, 18));
                }
                if presp.clicked() {
                    self.toggle_playback();
                }

                let r = icon_btn(ui, pos2(cx + 58.0, cy1), 38.0, "pl_next", |p, c, t| ic_skip(p, c, 18.0, mix(Color32::from_rgb(200, 200, 205), Color32::WHITE, t), true));
                if r.clicked() {
                    self.play_next();
                }
                let enh = self.settings.enhance;
                let r = icon_btn(ui, pos2(cx + 112.0, cy1), 36.0, "pl_enh", |p, c, t| {
                    ic_sparkle(p, c, 19.0, if enh { GOLD } else { mix(MUTED, TEXT, t) }, enh);
                });
                let r = r.on_hover_text(a(if enh { "تنقية الصوت: مفعّلة" } else { "تنقية الصوت: متوقفة" }));
                if r.clicked() {
                    self.set_audio_enhancement(!enh);
                }
                let lyrics_on = self.view == View::Lyrics;
                let r = icon_btn(ui, pos2(cx + 158.0, cy1), 36.0, "pl_lyrics", |p, c, t| {
                    ic_lyrics(p, c, 18.0, if lyrics_on { GOLD } else { mix(MUTED, TEXT, t) });
                });
                let r = r.on_hover_text(a("الآيات والتفسير المتزامن"));
                if r.clicked() {
                    if lyrics_on {
                        self.view = View::Home;
                    } else {
                        if !matches!(self.track, Some(Track::Surah { .. })) {
                            let s = self.settings.last_surah.clamp(1, 114);
                            self.play_surah(self.active_rec, s);
                        }
                        self.view = View::Lyrics;
                    }
                }

                // progress
                let cy2 = rect.bottom() - 24.0;
                let (el, total) = self.playback_position();
                let real = if total > 0 { (el / total as f32).clamp(0.0, 1.0) } else { 0.0 };
                let shown = self.scrub.unwrap_or(real);
                let shown_secs = if total > 0 { (shown * total as f32) as u64 } else { el as u64 };
                txt(&p, pos2(cx - cw / 2.0, cy2), Align2::LEFT_CENTER, &fmt_time(shown_secs), 12.0, MUTED, 50.0);
                txt(&p, pos2(cx + cw / 2.0, cy2), Align2::RIGHT_CENTER, &if total > 0 { fmt_time(total) } else { "--:--".into() }, 12.0, MUTED, 50.0);
                let brect = Rect::from_min_max(pos2(cx - cw / 2.0 + 50.0, cy2 - 9.0), pos2(cx + cw / 2.0 - 50.0, cy2 + 9.0));
                let out = bar(ui, brect, "prog", shown);
                if let Some(f) = out.live.filter(|_| total > 0) {
                    self.scrub = Some(f);
                }
                if out.released {
                    if let Some(f) = self.scrub.take() {
                        self.seek_playback((total as f32 * f).min((total as f32 - 0.5).max(0.0)));
                    }
                }

                // ── left: volume ──
                let vol_w = 112.0;
                let vrect = Rect::from_min_size(pos2(rect.left() + 4.0, cy - 9.0), vec2(vol_w, 18.0));
                let vfrac = if self.audio.muted { 0.0 } else { self.audio.volume };
                let vout = bar(ui, vrect, "vol", vfrac);
                if let Some(f) = vout.live {
                    self.audio.muted = false;
                    self.audio.set_volume(f);
                }
                let (muted, vol) = (self.audio.muted, self.audio.volume);
                let r = icon_btn(ui, pos2(vrect.right() + 24.0, cy), 34.0, "pl_mute", |p, c, t| ic_volume(p, c, 20.0, mix(MUTED, TEXT, t), vol, muted));
                if r.clicked() {
                    self.audio.toggle_mute();
                }
                if self.track.is_some() && self.view != View::Lyrics && ctx.screen_rect().width() >= 1100.0 {
                    let shown = self.now_panel_visible(ctx);
                    let toggle = icon_btn(ui, pos2(vrect.right() + 64.0, cy), 34.0, "pl_now_panel", |p, c, t| {
                        let color = if shown { GOLD_HI } else { mix(MUTED, TEXT, t) };
                        let stroke = Stroke::new(1.5_f32, color);
                        p.rect_stroke(Rect::from_center_size(c, vec2(19.0, 15.0)), 3.0, stroke);
                        p.line_segment([c + vec2(-3.0, -7.0), c + vec2(-3.0, 7.0)], stroke);
                    }).on_hover_text(a(if shown { "إخفاء لوحة التشغيل" } else { "إظهار لوحة التشغيل" }));
                    if toggle.clicked() {
                        self.now_panel_override = Some(!shown);
                    }
                }
            });
    }
}

// ───────────────────────────── Pages ─────────────────────────────
impl AdQuranApp {
    fn ui_home(&mut self, ui: &mut egui::Ui) {
        prayer_view::rtl_row(ui, |ui| self.home_prayer_summary(ui));
        ui.add_space(16.0);

        // Hero
        let rec0 = &RECITERS[0];
        let kicker = format!("تلاوة مختارة · {}", rec0.name);
        if let Some(i) = self.banner(ui, 244.0, Art::Surah(18, 0), &kicker, "سورة الكهف", "تلاوة خاشعة هادئة", &[("تشغيل", true, true), ("صفحة القارئ", false, false)]) {
            if i == 0 {
                self.play_surah(0, 18);
            } else {
                self.open_reciter(0, None);
            }
        }

        // Quick access
        ui.add_space(18.0);
        let rects = grid_rects(ui, 8, 230.0, 12.0, 4, |_| 66.0);
        for (i, rect) in rects.iter().enumerate() {
            let resp = click(ui, *rect, ("qt", i));
            let t = hov(ui, &resp);
            let p = ui.painter().clone();
            p.rect_filled(*rect, 16.0, mix(CARD, CARD_HI, t));
            let art = Rect::from_min_size(pos2(rect.right() - rect.height() + 7.0, rect.top() + 7.0), Vec2::splat(rect.height() - 14.0));
            let title;
            if i == 0 {
                rounded_grad(&p, art, 11.0, |q| mix(ROSE, WINE, ((q.y - art.top()) / art.height()).clamp(0.0, 1.0)));
                ic_heart(&p, art.center(), 22.0, Color32::WHITE, true);
                title = "السور المفضلة";
            } else {
                let r = &RECITERS[i - 1];
                self.image_box(ui, art, r.image, 11.0, r.name);
                title = r.name;
            }
            txt(&p, pos2(art.left() - 14.0, rect.center().y), Align2::RIGHT_CENTER, title, 15.0, TEXT, rect.width() - 130.0);
            let c = pos2(rect.left() + 30.0, rect.center().y);
            p.circle_filled(c, 17.0, GOLD.gamma_multiply(t));
            ic_play(&p, c, 14.0, INK.gamma_multiply(t));
            if resp.clicked() {
                if i == 0 {
                    self.view = View::Liked;
                } else {
                    self.open_reciter(i - 1, None);
                }
            }
        }

        // Picks
        self.section(ui, "مختارات لك", None);
        let picks = [
            (2, 0, Color32::from_rgb(47, 73, 127)),
            (36, 1, Color32::from_rgb(42, 104, 75)),
            (67, 2, Color32::from_rgb(118, 54, 76)),
            (55, 3, Color32::from_rgb(132, 102, 57)),
            (19, 4, Color32::from_rgb(87, 66, 125)),
            (56, 5, Color32::from_rgb(131, 76, 56)),
            (18, 0, Color32::from_rgb(42, 99, 113)),
            (1, 2, Color32::from_rgb(100, 107, 67)),
        ];
        let n = cols_for(ui.available_width(), 172.0, 16.0, 8).min(picks.len());
        let rects = grid_rects(ui, n, 172.0, 16.0, 8, |cw| cw + 56.0);
        for (i, rect) in rects.iter().enumerate() {
            let (s_num, r_idx, tint) = picks[i];
            match self.media_card(ui, *rect, ("pick", i), CardArt::Surah(s_num, tint), &format!("سورة {}", SURAHS[s_num - 1]), RECITERS[r_idx].name, MUTED) {
                Some(CardAction::Open) => self.open_reciter(r_idx, Some(s_num)),
                Some(CardAction::Play) => self.play_surah(r_idx, s_num),
                Some(CardAction::Reciter) => self.open_reciter(r_idx, None),
                None => {}
            }
        }

        // Reciters
        self.section(ui, "أشهر القراء", Some(View::Reciters));
        let n = cols_for(ui.available_width(), 172.0, 16.0, 8).min(RECITERS.len());
        let rects = grid_rects(ui, n, 172.0, 16.0, 8, |cw| cw + 56.0);
        for (i, rect) in rects.iter().enumerate() {
            let r = &RECITERS[i];
            if self.media_card(ui, *rect, ("rc", i), CardArt::Circle(r.image, r.name), r.name, "قارئ", MUTED).is_some() {
                self.open_reciter(i, None);
            }
        }

        // Podcasts
        self.section(ui, "بودكاست وقصص الصحابة والسيرة", Some(View::Podcasts));
        let n = cols_for(ui.available_width(), 172.0, 16.0, 8).min(PODCASTS.len());
        let rects = grid_rects(ui, n, 172.0, 16.0, 8, |cw| cw + 56.0);
        for (i, rect) in rects.iter().enumerate() {
            let pd = &PODCASTS[i];
            if self.media_card(ui, *rect, ("pd", i), CardArt::Photo(pd.cover, pd.title), pd.title, &ar_count(pd.count, "حلقة واحدة", "حلقتان", "حلقات", "حلقة"), GOLD).is_some() {
                self.view = View::Podcast(i);
            }
        }
    }

    fn ui_reciters(&mut self, ui: &mut egui::Ui) {
        self.title_row(ui, "القراء", &ar_count(RECITERS.len(), "قارئ واحد", "قارئان", "قراء", "قارئاً"));
        let rects = grid_rects(ui, RECITERS.len(), 172.0, 16.0, 8, |cw| cw + 56.0);
        for (i, rect) in rects.iter().enumerate() {
            let r = &RECITERS[i];
            if self.media_card(ui, *rect, ("rcs", i), CardArt::Circle(r.image, r.name), r.name, r.riwayah, MUTED).is_some() {
                self.open_reciter(i, None);
            }
        }
    }

    fn title_row(&mut self, ui: &mut egui::Ui, title: &str, sub: &str) {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 56.0), Sense::hover());
        let p = ui.painter().clone();
        txt(&p, pos2(rect.right(), rect.center().y - 8.0), Align2::RIGHT_CENTER, title, 30.0, TEXT, rect.width());
        txt(&p, pos2(rect.right(), rect.center().y + 20.0), Align2::RIGHT_CENTER, sub, 13.5, MUTED, rect.width());
        ui.add_space(16.0);
    }

    fn ui_reciter(&mut self, ui: &mut egui::Ui, idx: usize) {
        let r = &RECITERS[idx];
        let kicker = format!("{} · 114 سورة", r.riwayah);
        let img = if r.image.is_empty() { surah_cover(1) } else { r.image };
        if self.banner(ui, 232.0, Art::Photo(img, r.name, true), &kicker, r.name, "", &[("تشغيل من الفاتحة", true, true)]).is_some() {
            self.play_surah(idx, 1);
        }
        self.section(ui, "سور المصحف", None);
        for (i, name) in SURAHS.iter().enumerate() {
            let num = i + 1;
            let liked = self.is_liked(r.id, num);
            let playing = self.is_playing_surah(idx, num);
            let sub = if self.selected_reciter_surah == Some(num) && !playing { "السورة المختارة" } else { "" };
            let (go, heart) = self.list_row(ui, ("sr", num), Some(num), &format!("سورة {}", name), sub, playing, Some(liked));
            if go {
                self.play_surah(idx, num);
            }
            if heart {
                self.toggle_like(idx, num);
            }
        }
    }

    fn ui_podcasts(&mut self, ui: &mut egui::Ui) {
        self.title_row(ui, "بودكاست وقصص", "دروس دينية وقصص الصحابة والسيرة النبوية");
        let rects = grid_rects(ui, PODCASTS.len(), 190.0, 16.0, 6, |cw| cw + 56.0);
        for (i, rect) in rects.iter().enumerate() {
            let pd = &PODCASTS[i];
            if self.media_card(ui, *rect, ("pds", i), CardArt::Photo(pd.cover, pd.title), pd.title, pd.speaker, MUTED).is_some() {
                self.view = View::Podcast(i);
            }
        }
    }

    fn ui_podcast_detail(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, idx: usize) {
        self.ensure_podcast_loaded(ctx, idx);
        let pd = &PODCASTS[idx];
        let kicker = format!("سلسلة صوتية · {}", pd.speaker);
        let eps = self.pod_eps.lock().ok().and_then(|m| m.get(pd.id).cloned());
        let has = eps.as_ref().map(|l| !l.is_empty()).unwrap_or(false);
        let acts: &[(&str, bool, bool)] = if has { &[("تشغيل الحلقة الأولى", true, true)] } else { &[] };
        if self.banner(ui, 232.0, Art::Photo(pd.cover, pd.title, false), &kicker, pd.title, &ar_count(pd.count, "حلقة واحدة", "حلقتان", "حلقات", "حلقة"), acts).is_some() {
            self.play_episode(idx, 0);
        }
        ui.add_space(22.0);
        match eps {
            None => {
                let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 80.0), Sense::hover());
                txt(&ui.painter().clone(), rect.center(), Align2::CENTER_CENTER, "جاري تحميل الحلقات...", 15.0, MUTED, rect.width());
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(300));
            }
            Some(list) if list.is_empty() => {
                let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 80.0), Sense::hover());
                txt(&ui.painter().clone(), rect.center(), Align2::CENTER_CENTER, "تعذر تحميل الحلقات، تأكد من الإنترنت.", 15.0, MUTED, rect.width());
            }
            Some(list) => {
                for (i, ep) in list.iter().enumerate() {
                    let playing = self.is_playing_ep(idx, i) || self.is_playing_ep_url(&ep.url);
                    let liked = self.is_liked_ep(&ep.url);
                    let (go, heart) = self.list_row(ui, ("ep", i), Some(i + 1), &ep.name, "", playing, Some(liked));
                    if go {
                        self.play_episode(idx, i);
                    }
                    if heart {
                        self.toggle_like_ep(idx, ep.name.clone(), ep.url.clone());
                    }
                }
            }
        }
    }

    fn ui_liked(&mut self, ui: &mut egui::Ui) {
        let count = match (self.liked.len(), self.liked_eps.len()) {
            (0, 0) => "لا توجد عناصر محفوظة".to_string(),
            (s, 0) => ar_count(s, "سورة واحدة", "سورتان", "سور", "سورة"),
            (0, e) => ar_count(e, "حلقة واحدة", "حلقتان", "حلقات", "حلقة"),
            (s, e) => format!(
                "{} · {}",
                ar_count(s, "سورة واحدة", "سورتان", "سور", "سورة"),
                ar_count(e, "حلقة واحدة", "حلقتان", "حلقات", "حلقة"),
            ),
        };
        let first_surah = self.liked.first().map(|x| (RECITERS.iter().position(|r| r.id == x.rec_id).unwrap_or(0), x.num));
        let first_ep = self.liked_eps.first().cloned();
        let has_any = first_surah.is_some() || first_ep.is_some();

        // Spotify-style lush gradient header
        let w = ui.available_width();
        let header_h = 224.0;
        let (hrect, _) = ui.allocate_exact_size(vec2(w, header_h), Sense::hover());
        let hp = ui.painter().clone();
        rounded_grad(&hp, hrect, 18.0, |q| {
            let fy = ((q.y - hrect.top()) / hrect.height()).clamp(0.0, 1.0);
            mix(Color32::from_rgb(108, 22, 46), Color32::from_rgb(34, 14, 22), fy)
        });
        let art_sz = 164.0;
        let art_rect = Rect::from_min_size(
            pos2(hrect.right() - art_sz - 28.0, hrect.center().y - art_sz * 0.5),
            Vec2::splat(art_sz),
        );
        hp.rect_filled(art_rect.translate(vec2(0.0, 8.0)), 14.0, Color32::from_black_alpha(90));
        rounded_grad(&hp, art_rect, 14.0, |q| {
            let fx = ((q.x - art_rect.left()) / art_rect.width()).clamp(0.0, 1.0);
            let fy = ((q.y - art_rect.top()) / art_rect.height()).clamp(0.0, 1.0);
            mix(GOLD_HI, Color32::from_rgb(66, 12, 30), (fx * 0.35 + fy * 0.65).clamp(0.0, 1.0))
        });
        ic_heart(&hp, art_rect.center(), 64.0, Color32::WHITE, true);

        let tx = art_rect.left() - 26.0;
        let max_tw = (tx - hrect.left() - 24.0).max(120.0);
        txt(&hp, pos2(tx, art_rect.top() + 26.0), Align2::RIGHT_CENTER, "قائمة تشغيل · مكتبتك الخاصة", 13.5, Color32::from_white_alpha(210), max_tw);
        txt(&hp, pos2(tx, art_rect.center().y - 4.0), Align2::RIGHT_CENTER, "المفضلة", 46.0, TEXT, max_tw);
        txt(&hp, pos2(tx, art_rect.bottom() - 22.0), Align2::RIGHT_CENTER, &format!("AD Quran · {count}"), 14.5, Color32::from_white_alpha(215), max_tw);

        // Action bar (Play + Shuffle, Spotify style)
        if has_any {
            ui.add_space(14.0);
            let (arow, _) = ui.allocate_exact_size(vec2(w, 56.0), Sense::hover());
            let play_c = pos2(arow.right() - 30.0, arow.center().y);
            let play_r = Rect::from_center_size(play_c, Vec2::splat(52.0));
            let play_resp = click(ui, play_r, "liked_play_all").on_hover_text(a("تشغيل الكل"));
            let pt = hov(ui, &play_resp);
            ui.painter().circle_filled(play_c, 26.0 + 1.5 * pt, mix(GOLD, GOLD_HI, pt));
            ic_play(ui.painter(), play_c + vec2(1.5, 0.0), 20.0, Color32::WHITE);
            if play_resp.clicked() {
                if let Some((ri, n)) = first_surah {
                    self.play_surah(ri, n);
                } else if let Some(ep) = first_ep.clone() {
                    self.play_liked_episode(&ep);
                }
            }

            // Shuffle / random liked item button
            let shuf_c = pos2(play_c.x - 62.0, arow.center().y);
            let shuf_r = Rect::from_center_size(shuf_c, Vec2::splat(40.0));
            let shuf_resp = click(ui, shuf_r, "liked_shuffle").on_hover_text(a("تشغيل عشوائي من المفضلة"));
            let st = hov(ui, &shuf_resp);
            ui.painter().circle_filled(shuf_c, 20.0, CARD_HI.gamma_multiply(st));
            let sc = mix(MUTED, TEXT, st);
            let stroke = Stroke::new(1.7_f32, sc);
            ui.painter().add(Shape::line(vec![shuf_c + vec2(-8.0, -5.0), shuf_c + vec2(-2.0, -5.0), shuf_c + vec2(3.0, 5.0), shuf_c + vec2(8.0, 5.0)], stroke));
            ui.painter().add(Shape::line(vec![shuf_c + vec2(-8.0, 5.0), shuf_c + vec2(-2.0, 5.0), shuf_c + vec2(3.0, -5.0), shuf_c + vec2(8.0, -5.0)], stroke));
            if shuf_resp.clicked() {
                let total = self.liked.len() + self.liked_eps.len();
                if total > 0 {
                    let pick = (ui.input(|i| (i.time * 1000.0) as usize)) % total;
                    if pick < self.liked.len() {
                        let item = &self.liked[pick];
                        let ri = RECITERS.iter().position(|r| r.id == item.rec_id).unwrap_or(0);
                        let num = item.num;
                        self.play_surah(ri, num);
                    } else if let Some(ep) = self.liked_eps.get(pick - self.liked.len()).cloned() {
                        self.play_liked_episode(&ep);
                    }
                }
            }
        }

        ui.add_space(12.0);
        if self.liked.is_empty() && self.liked_eps.is_empty() {
            let (rect, _) = ui.allocate_exact_size(vec2(w, 120.0), Sense::hover());
            let p = ui.painter().clone();
            ic_heart(&p, pos2(rect.center().x, rect.center().y - 22.0), 30.0, MUTED.gamma_multiply(0.5), false);
            txt(&p, pos2(rect.center().x, rect.center().y + 20.0), Align2::CENTER_CENTER, "لم تضف أي سورة أو حلقة بعد — اضغط على القلب بجانب أي سورة أو حلقة بودكاست", 14.5, MUTED, rect.width());
            return;
        }

        // Spotify-style table header
        let (th, _) = ui.allocate_exact_size(vec2(w, 30.0), Sense::hover());
        let tp = ui.painter();
        txt(tp, pos2(th.right() - 24.0, th.center().y), Align2::CENTER_CENTER, "#", 13.0, MUTED, 30.0);
        txt(tp, pos2(th.right() - 62.0, th.center().y), Align2::RIGHT_CENTER, "العنوان", 13.0, MUTED, 200.0);
        if w > 640.0 {
            txt(tp, pos2(th.center().x + 40.0, th.center().y), Align2::RIGHT_CENTER, "القارئ / المصدر", 13.0, MUTED, 220.0);
        }
        tp.line_segment([pos2(th.left() + 8.0, th.bottom()), pos2(th.right() - 8.0, th.bottom())], Stroke::new(1.0_f32, Color32::from_white_alpha(18)));
        ui.add_space(6.0);

        let tints = [
            Color32::from_rgb(47, 73, 127),
            Color32::from_rgb(42, 104, 75),
            Color32::from_rgb(118, 54, 76),
            Color32::from_rgb(132, 102, 57),
            Color32::from_rgb(87, 66, 125),
            Color32::from_rgb(131, 76, 56),
            Color32::from_rgb(42, 99, 113),
            Color32::from_rgb(100, 107, 67),
        ];

        let mut row_num = 1usize;
        if !self.liked.is_empty() {
            let snapshot = self.liked.clone();
            for (i, item) in snapshot.iter().enumerate() {
                let rec_idx = RECITERS.iter().position(|r| r.id == item.rec_id).unwrap_or(0);
                let playing = self.is_playing_surah(rec_idx, item.num);
                let (rect, _) = ui.allocate_exact_size(vec2(w, 58.0), Sense::hover());
                let resp = click(ui, rect, ("lk_row", i));
                let t = hov(ui, &resp);
                let bg = if playing { GOLD.gamma_multiply(0.11) } else { Color32::from_white_alpha((13.0 * t) as u8) };
                ui.painter().rect_filled(rect, 10.0, bg);

                let num_c = pos2(rect.right() - 24.0, rect.center().y);
                if playing || t > 0.35 {
                    ic_play(ui.painter(), num_c, 13.0, if playing { GOLD_HI } else { TEXT });
                } else {
                    txt(ui.painter(), num_c, Align2::CENTER_CENTER, &row_num.to_string(), 14.0, MUTED, 28.0);
                }

                let thumb = Rect::from_center_size(pos2(rect.right() - 72.0, rect.center().y), Vec2::splat(40.0));
                self.cover_art(ui, thumb, item.num, 7.0, Some(tints[item.num % tints.len()]));

                let tx = thumb.left() - 14.0;
                let title_col = if playing { GOLD_HI } else { TEXT };
                let title_w = if w > 640.0 { (tx - (rect.center().x + 56.0)).max(120.0) } else { (tx - rect.left() - 60.0).max(120.0) };
                txt(ui.painter(), pos2(tx, rect.center().y - 9.0), Align2::RIGHT_CENTER, &format!("سورة {}", SURAHS[item.num - 1]), 15.0, title_col, title_w);
                txt(ui.painter(), pos2(tx, rect.center().y + 11.0), Align2::RIGHT_CENTER, &item.rec_name, 12.5, MUTED, title_w);
                if w > 640.0 {
                    txt(ui.painter(), pos2(rect.center().x + 40.0, rect.center().y), Align2::RIGHT_CENTER, "تلاوة قرآنية", 13.0, MUTED, 200.0);
                }

                let hc = pos2(rect.left() + 26.0, rect.center().y);
                let hresp = click(ui, Rect::from_center_size(hc, Vec2::splat(32.0)), ("lk_heart", i));
                ic_heart(ui.painter(), hc, 17.0, GOLD_HI, true);
                if hresp.clicked() {
                    self.toggle_like(rec_idx, item.num);
                } else if resp.clicked() {
                    self.play_surah(rec_idx, item.num);
                }
                row_num += 1;
            }
        }
        if !self.liked_eps.is_empty() {
            if !self.liked.is_empty() {
                ui.add_space(10.0);
                self.section(ui, "حلقات البودكاست المفضلة", None);
            }
            let ep_snap = self.liked_eps.clone();
            for (i, item) in ep_snap.iter().enumerate() {
                let playing = self.is_playing_ep_url(&item.url);
                let pod_idx = PODCASTS.iter().position(|p| p.id == item.pod_id).unwrap_or(0);
                let cover = PODCASTS.get(pod_idx).map(|p| p.cover).unwrap_or("");
                let (rect, _) = ui.allocate_exact_size(vec2(w, 58.0), Sense::hover());
                let resp = click(ui, rect, ("lkep_row", i));
                let t = hov(ui, &resp);
                let bg = if playing { GOLD.gamma_multiply(0.11) } else { Color32::from_white_alpha((13.0 * t) as u8) };
                ui.painter().rect_filled(rect, 10.0, bg);

                let num_c = pos2(rect.right() - 24.0, rect.center().y);
                if playing || t > 0.35 {
                    ic_play(ui.painter(), num_c, 13.0, if playing { GOLD_HI } else { TEXT });
                } else {
                    txt(ui.painter(), num_c, Align2::CENTER_CENTER, &row_num.to_string(), 14.0, MUTED, 28.0);
                }

                let thumb = Rect::from_center_size(pos2(rect.right() - 72.0, rect.center().y), Vec2::splat(40.0));
                self.image_box(ui, thumb, cover, 7.0, &item.pod_title);

                let tx = thumb.left() - 14.0;
                let title_col = if playing { GOLD_HI } else { TEXT };
                let title_w = if w > 640.0 { (tx - (rect.center().x + 56.0)).max(120.0) } else { (tx - rect.left() - 60.0).max(120.0) };
                txt(ui.painter(), pos2(tx, rect.center().y - 9.0), Align2::RIGHT_CENTER, &item.ep_name, 15.0, title_col, title_w);
                txt(ui.painter(), pos2(tx, rect.center().y + 11.0), Align2::RIGHT_CENTER, &item.speaker, 12.5, MUTED, title_w);
                if w > 640.0 {
                    txt(ui.painter(), pos2(rect.center().x + 40.0, rect.center().y), Align2::RIGHT_CENTER, &item.pod_title, 13.0, MUTED, 200.0);
                }

                let hc = pos2(rect.left() + 26.0, rect.center().y);
                let hresp = click(ui, Rect::from_center_size(hc, Vec2::splat(32.0)), ("lkep_heart", i));
                ic_heart(ui.painter(), hc, 17.0, GOLD_HI, true);
                if hresp.clicked() {
                    self.toggle_like_ep(pod_idx, item.ep_name.clone(), item.url.clone());
                } else if resp.clicked() {
                    self.play_liked_episode(item);
                }
                row_num += 1;
            }
        }
    }

    fn ui_lyrics(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let Some(Track::Surah { rec_idx, num }) = self.track.clone() else {
            self.title_row(ui, "الآيات والتفسير المتزامن", "شغّل أي سورة لعرض الآيات والتفسير والترجمة متزامنة مع التلاوة");
            return;
        };
        let rec = &RECITERS[rec_idx];
        self.ensure_surah_lyrics_loaded(ctx, rec.id, num);

        let ayahs = self.ayah_cache.lock().ok().and_then(|m| m.get(&num).cloned());
        let timings = self.timing_cache.lock().ok().and_then(|m| m.get(&(rec.id, num)).cloned());
        let has_sync = timings.as_ref().map(|t| !t.is_empty()).unwrap_or(false);

        // Minimal Modern top bar inside the immersive canvas (dynamic spacing, zero overlap)
        let avail_w = ui.available_width();
        let (hdr, _) = ui.allocate_exact_size(vec2(avail_w, 54.0), Sense::hover());
        let hp = ui.painter().clone();
        let surah_lbl = format!("سورة {}  ·  {}", SURAHS[num - 1], rec.name);
        txt(&hp, pos2(hdr.right(), hdr.center().y), Align2::RIGHT_CENTER, &surah_lbl, 16.0, Color32::from_white_alpha(220), avail_w * 0.42);

        let pill_w = |lbl: &str| hp.layout_no_wrap(a(lbl), FontId::proportional(15.0), TEXT).size().x + 44.0;
        let mut lx = hdr.left();
        let bw = pill_w("إغلاق");
        let (back_r, _) = pill_abs(ui, lx + bw, hdr.center().y, "إغلاق", false, false);
        if back_r.clicked() {
            self.view = View::Home;
        }
        lx += bw + 14.0;

        for (lbl, mode) in [
            ("الكل", LyricsMode::Both),
            ("الترجمة", LyricsMode::English),
            ("التفسير الميسر", LyricsMode::Tafsir),
            ("الآيات فقط", LyricsMode::AyahOnly),
        ] {
            let mw = pill_w(lbl);
            let active = self.lyrics_mode == mode;
            let (mr, _) = pill_abs(ui, lx + mw, hdr.center().y, lbl, active, false);
            if mr.clicked() {
                self.lyrics_mode = mode;
            }
            lx += mw + 10.0;
        }

        ui.add_space(24.0);

        let Some(list) = ayahs else {
            let (rect, _) = ui.allocate_exact_size(vec2(avail_w, 160.0), Sense::hover());
            txt(&ui.painter().clone(), rect.center(), Align2::CENTER_CENTER, "جاري تحميل الآيات...", 20.0, Color32::from_white_alpha(180), avail_w);
            ctx.request_repaint_after(std::time::Duration::from_millis(250));
            return;
        };
        if list.is_empty() {
            let (rect, _) = ui.allocate_exact_size(vec2(avail_w, 160.0), Sense::hover());
            txt(&ui.painter().clone(), rect.center(), Align2::CENTER_CENTER, "تعذر تحميل الآيات، تأكد من الاتصال بالإنترنت.", 18.0, Color32::from_white_alpha(180), avail_w);
            return;
        }

        let elapsed_ms = (self.audio.elapsed_f32() * 1000.0) as u64;
        let total_ms = self.audio.total_secs() * 1000;
        let active_ayah = if has_sync {
            timings
                .as_ref()
                .and_then(|ts| {
                    ts.iter()
                        .find(|t| elapsed_ms >= t.start_ms && elapsed_ms < t.end_ms)
                        .or_else(|| ts.iter().rev().find(|t| elapsed_ms >= t.start_ms))
                        .map(|t| t.ayah)
                })
                .unwrap_or(1)
        } else if total_ms > 0 {
            // Length-weighted proportional sync fallback for reciters without mp3quran timing
            let frac = (elapsed_ms as f64 / total_ms as f64).clamp(0.0, 0.9999);
            let total_chars: usize = list.iter().map(|a| a.text.chars().count().max(1)).sum();
            let target = (frac * total_chars as f64) as usize;
            let mut acc = 0usize;
            let mut found = list.last().map(|a| a.number).unwrap_or(1);
            for a in &list {
                acc += a.text.chars().count().max(1);
                if acc >= target {
                    found = a.number;
                    break;
                }
            }
            found
        } else {
            1
        };

        let scroll_now = active_ayah > 0 && active_ayah != self.last_active_ayah;
        if scroll_now {
            self.last_active_ayah = active_ayah;
        }

        // Focused centered reading column (borderless, pure typography fullscreen live view)
        let col_w = (avail_w - 60.0).clamp(360.0, 840.0);
        let col_pad = ((avail_w - col_w) * 0.5).max(0.0);
        let p_measure = ui.painter().clone();

        ui.add_space(24.0);

        // Standalone centered Basmalah header (HarfBuzz + Amiri Quran Uthmani)
        if num != 1 && num != 9 {
            let basmalah = "بِسْمِ ٱللَّهِ ٱلرَّحْمَٰنِ ٱلرَّحِيمِ";
            if let Some((tid, bsz)) = self.mushaf.render_block(ctx, "basmalah", basmalah, 30.0, col_w, true) {
                let (br, _) = ui.allocate_exact_size(vec2(avail_w, bsz.y), Sense::hover());
                let img_r = Rect::from_center_size(br.center(), bsz);
                egui::Image::new((tid, bsz))
                    .tint(Color32::from_rgba_unmultiplied(255, 224, 228, 235))
                    .paint_at(ui, img_r);
            }
            ui.add_space(14.0);
        } else {
            ui.add_space(16.0);
        }

        for item in &list {
            let is_active = active_ayah == item.number || (!has_sync && item.number == 1);
            let is_past = active_ayah > 0 && item.number < active_ayah;

            let ayah_size = self.settings.mushaf_size.clamp(24.0, 42.0);
            let mushaf_lines = mushaf::wrap_mushaf_lines(&item.text, ayah_size, col_w - 12.0);
            let ayah_h = ayah_size * 0.45 + mushaf_lines.len().max(1) as f32 * (ayah_size * 2.15) + ayah_size * 0.55;

            let show_tafsir = matches!(self.lyrics_mode, LyricsMode::Tafsir | LyricsMode::Both) && !item.tafsir.is_empty();
            let show_en = matches!(self.lyrics_mode, LyricsMode::English | LyricsMode::Both) && !item.en.is_empty();
            let tafsir_lines = if show_tafsir { wrap_lines(&p_measure, &item.tafsir, 15.5, col_w, true) } else { vec![] };
            let en_lines = if show_en { wrap_lines(&p_measure, &item.en, 14.5, col_w, false) } else { vec![] };

            let mut h = ayah_h + 4.0;
            if !tafsir_lines.is_empty() {
                h += 6.0 + tafsir_lines.len() as f32 * 25.0;
            }
            if !en_lines.is_empty() {
                h += 6.0 + en_lines.len() as f32 * 22.0;
            }

            let (full_row, _) = ui.allocate_exact_size(vec2(avail_w, h), Sense::hover());
            let col_rect = Rect::from_min_size(pos2(full_row.left() + col_pad, full_row.top()), vec2(col_w, h));
            let resp = click(ui, col_rect, ("ayah", num, item.number));
            let t = hov(ui, &resp);

            if scroll_now && is_active {
                ui.scroll_to_rect(col_rect, Some(Align::Center));
            }

            if ui.is_rect_visible(full_row) {
                // Smooth 280ms transition: 100% pure white for active Ayah, calm ~36–42% for surrounding Ayahs
                let act_t = ui.ctx().animate_bool_with_time(Id::new(("ayah_act", num, item.number)), is_active, 0.28);
                let dim_col = if is_past {
                    Color32::from_rgba_unmultiplied(245, 226, 232, 102) // ~40% opacity
                } else {
                    Color32::from_rgba_unmultiplied(238, 212, 222, 86)  // ~34% opacity
                };
                let base_col = mix(dim_col, Color32::WHITE, act_t);
                let acol = mix(base_col, Color32::WHITE, t * 0.85);
                let key = format!("a_{}_{}", num, item.number);
                if let Some((tid, msz)) = self.mushaf.render_block(ctx, &key, &item.text, ayah_size, col_w, false) {
                    let img_r = Rect::from_min_size(pos2(col_rect.right() - msz.x, col_rect.top()), msz);
                    egui::Image::new((tid, msz)).tint(acol).paint_at(ui, img_r);
                }

                let p = ui.painter().clone();
                let rx = col_rect.right();
                let mut y = col_rect.top() + ayah_h;

                if !tafsir_lines.is_empty() {
                    y += 6.0;
                    let tcol = if is_active {
                        Color32::from_rgba_unmultiplied(255, 232, 236, 205)
                    } else {
                        Color32::from_rgba_unmultiplied(235, 205, 214, 115)
                    };
                    for line in &tafsir_lines {
                        txt(&p, pos2(rx, y + 11.0), Align2::RIGHT_CENTER, line, 15.5, tcol, col_w + 12.0);
                        y += 25.0;
                    }
                }
                if !en_lines.is_empty() {
                    y += 6.0;
                    let ecol = if is_active {
                        Color32::from_rgba_unmultiplied(255, 196, 204, 215)
                    } else {
                        Color32::from_rgba_unmultiplied(220, 190, 200, 105)
                    };
                    for line in &en_lines {
                        let g = p.layout_no_wrap(line.clone(), FontId::proportional(14.5), ecol);
                        p.galley(pos2(col_rect.left(), y), g, ecol);
                        y += 22.0;
                    }
                }
            }

            if resp.clicked() {
                if let Some(ts) = timings.as_ref() {
                    if let Some(tm) = ts.iter().find(|x| x.ayah == item.number) {
                        self.audio.seek_secs(tm.start_ms as f32 / 1000.0);
                        self.last_active_ayah = item.number;
                    }
                }
            }
            ui.add_space(16.0);
        }

        ui.add_space(120.0);
    }

    fn ui_settings(&mut self, ui: &mut egui::Ui) {
        let avail_w = ui.available_width();
        let col_w = avail_w.min(760.0);
        let pad_x = ((avail_w - col_w) * 0.5).max(0.0);

        ui.horizontal(|ui| {
            if pad_x > 0.0 {
                ui.add_space(pad_x);
            }
            ui.vertical(|ui| {
                ui.set_width(col_w);

                // Page header
                let (hrect, _) = ui.allocate_exact_size(vec2(col_w, 58.0), Sense::hover());
                let hp = ui.painter().clone();
                txt(&hp, pos2(hrect.right(), hrect.center().y - 10.0), Align2::RIGHT_CENTER, "الإعدادات", 30.0, TEXT, col_w);
                txt(&hp, pos2(hrect.right(), hrect.center().y + 20.0), Align2::RIGHT_CENTER, "خصّص الصوت والعرض والتخزين لتجربة استماع مثالية", 13.5, MUTED, col_w);
                ui.add_space(10.0);

                // Local helpers for clean Modern sections & borderless rows
                let section_hdr = |ui: &mut egui::Ui, title: &str, top_div: bool| {
                    if top_div {
                        ui.add_space(10.0);
                        let (dr, _) = ui.allocate_exact_size(vec2(col_w, 1.0), Sense::hover());
                        ui.painter().rect_filled(dr, 0.0, Color32::from_white_alpha(16));
                        ui.add_space(14.0);
                    } else {
                        ui.add_space(6.0);
                    }
                    let (sr, _) = ui.allocate_exact_size(vec2(col_w, 28.0), Sense::hover());
                    txt(&ui.painter().clone(), sr.right_center(), Align2::RIGHT_CENTER, title, 16.5, TEXT, col_w);
                    ui.add_space(4.0);
                };

                let flat_toggle = |ui: &mut egui::Ui, title: &str, desc: &str, val: &mut bool| -> bool {
                    let (rect, _) = ui.allocate_exact_size(vec2(col_w, 56.0), Sense::hover());
                    let resp = click(ui, rect, ("stog", title));
                    let t = hov(ui, &resp);
                    let p = ui.painter().clone();
                    if t > 0.01 {
                        p.rect_filled(rect, 10.0, Color32::from_white_alpha((10.0 * t) as u8));
                    }
                    txt(&p, pos2(rect.right() - 6.0, rect.center().y - 10.0), Align2::RIGHT_CENTER, title, 14.5, TEXT, col_w - 90.0);
                    txt(&p, pos2(rect.right() - 6.0, rect.center().y + 11.0), Align2::RIGHT_CENTER, desc, 12.5, MUTED, col_w - 90.0);
                    let on = ui.ctx().animate_bool_with_time(resp.id.with("on"), *val, 0.16);
                    let sw = Rect::from_center_size(pos2(rect.left() + 30.0, rect.center().y), vec2(46.0, 26.0));
                    p.rect_filled(sw, 13.0, mix(Color32::from_rgb(62, 62, 70), GOLD, on));
                    let kx = sw.right() - 13.0 + (sw.left() + 13.0 - (sw.right() - 13.0)) * on;
                    p.circle_filled(pos2(kx, sw.center().y), 9.5, Color32::WHITE);
                    if resp.clicked() {
                        *val = !*val;
                        return true;
                    }
                    false
                };

                // ── 1. Playback & Audio ──
                section_hdr(ui, "التشغيل والصوت", false);
                if flat_toggle(ui, "التشغيل التلقائي", "تشغيل السورة أو الحلقة التالية تلقائياً عند انتهاء الحالية", &mut self.settings.autoplay) {
                    save_settings(&self.settings);
                }
                if flat_toggle(ui, "تنقية الصوت وإزالة الضوضاء", "تقليل الوشّ والهمهمة وإبراز تفاصيل الصوت أثناء التشغيل", &mut self.settings.enhance) {
                    self.set_audio_enhancement(self.settings.enhance);
                }
                if flat_toggle(ui, "الصوت الأحادي (Mono Audio)", "دمج القناتين اليمنى واليسرى معاً — مثالي للاستماع بسماعة واحدة", &mut self.settings.mono) {
                    self.audio.mono.store(self.settings.mono, Ordering::SeqCst);
                    save_settings(&self.settings);
                }

                let pill_w = |p: &Painter, lbl: &str| p.layout_no_wrap(a(lbl), FontId::proportional(15.0), TEXT).size().x + 44.0;

                // Playback speed row
                {
                    let (rect, _) = ui.allocate_exact_size(vec2(col_w, 54.0), Sense::hover());
                    let p = ui.painter().clone();
                    txt(&p, pos2(rect.right() - 6.0, rect.center().y - 10.0), Align2::RIGHT_CENTER, "سرعة التشغيل", 14.5, TEXT, col_w - 280.0);
                    txt(&p, pos2(rect.right() - 6.0, rect.center().y + 11.0), Align2::RIGHT_CENTER, "مفيدة لتسريع حلقات البودكاست والدروس", 12.5, MUTED, col_w - 280.0);
                    let mut lx = rect.left();
                    for sp in [1.0_f32, 1.25, 1.5] {
                        let lbl = format!("{}x", sp);
                        let w = pill_w(&p, &lbl);
                        let active = (self.audio.speed - sp).abs() < 0.05;
                        let (r, _) = pill_abs(ui, lx + w, rect.center().y, &lbl, active, false);
                        if r.clicked() {
                            self.audio.set_speed(sp);
                        }
                        lx += w + 8.0;
                    }
                }

                // 6-Band Real-Time Equalizer
                if flat_toggle(ui, "المُعادل الصوتي (Equalizer)", "ضبط ترددات الصوت لحظياً مع أوضاع جاهزة للتلاوة والبودكاست", &mut self.settings.eq_enabled) {
                    self.audio.eq_enabled.store(self.settings.eq_enabled, Ordering::SeqCst);
                    save_settings(&self.settings);
                }
                if self.settings.eq_enabled {
                    ui.add_space(6.0);
                    let (eq_card, _) = ui.allocate_exact_size(vec2(col_w, 250.0), Sense::hover());
                    let ep = ui.painter().clone();
                    ep.rect_filled(eq_card, 16.0, CARD);
                    ep.rect_stroke(eq_card, 16.0, Stroke::new(1.0_f32, Color32::from_white_alpha(14)));

                    // Preset pills row at top of EQ card
                    let presets: &[(&str, [f32; 6])] = &[
                        ("متوازن", [0.0, 0.0, 0.0, 0.0, 0.0, 0.0]),
                        ("وضوح التلاوة", [-2.0, 0.0, 1.5, 2.5, 4.0, 1.5]),
                        ("تلاوة دافئة", [3.0, 2.5, 1.0, 0.0, -1.0, -2.0]),
                        ("تخفيف الباس", [-5.0, -3.5, -1.0, 0.5, 1.5, 0.5]),
                    ];
                    let mut px = eq_card.right() - 16.0;
                    let py = eq_card.top() + 28.0;
                    for (name, vals) in presets {
                        let is_match = (0..6).all(|i| (self.settings.eq_gains[i] - vals[i]).abs() < 0.4);
                        let (pr, left) = pill_abs(ui, px, py, name, is_match, false);
                        if pr.clicked() {
                            self.settings.eq_gains = *vals;
                            self.audio.set_eq_gains(*vals);
                            save_settings(&self.settings);
                        }
                        px = left - 8.0;
                    }
                    let (rst, _) = pill_abs(ui, eq_card.left() + 112.0, py, "إعادة ضبط", false, false);
                    if rst.clicked() {
                        self.settings.eq_gains = [0.0; 6];
                        self.audio.set_eq_gains([0.0; 6]);
                        save_settings(&self.settings);
                    }

                    // Interactive 6-band EQ graph 
                    let graph = Rect::from_min_max(
                        pos2(eq_card.left() + 60.0, eq_card.top() + 68.0),
                        pos2(eq_card.right() - 32.0, eq_card.bottom() - 42.0),
                    );
                    let mid_y = graph.center().y;
                    ep.line_segment([pos2(graph.left(), mid_y), pos2(graph.right(), mid_y)], Stroke::new(1.0_f32, Color32::from_white_alpha(26)));
                    txt(&ep, pos2(eq_card.left() + 50.0, graph.top() + 4.0), Align2::RIGHT_CENTER, "+12dB", 11.0, MUTED, 46.0);
                    txt(&ep, pos2(eq_card.left() + 50.0, graph.bottom() - 4.0), Align2::RIGHT_CENTER, "-12dB", 11.0, MUTED, 46.0);

                    let labels = ["60Hz", "150Hz", "400Hz", "1kHz", "2.4kHz", "15kHz"];
                    let mut pts = [Pos2::ZERO; 6];
                    let mut changed = false;
                    for i in 0..6 {
                        let x = graph.left() + graph.width() * (i as f32 / 5.0);
                        ep.line_segment([pos2(x, graph.top()), pos2(x, graph.bottom())], Stroke::new(1.0_f32, Color32::from_white_alpha(14)));
                        txt(&ep, pos2(x, eq_card.bottom() - 18.0), Align2::CENTER_CENTER, labels[i], 11.5, MUTED, 56.0);

                        let col_r = Rect::from_min_max(pos2(x - 26.0, graph.top() - 8.0), pos2(x + 26.0, graph.bottom() + 8.0));
                        let drag = ui.interact(col_r, ui.id().with(("eq_b", i)), Sense::click_and_drag()).on_hover_cursor(CursorIcon::ResizeVertical);
                        if drag.dragged() || drag.clicked() {
                            if let Some(pos) = drag.interact_pointer_pos() {
                                let frac = ((pos.y - graph.top()) / graph.height()).clamp(0.0, 1.0);
                                let db = (1.0 - frac * 2.0) * 12.0;
                                self.settings.eq_gains[i] = (db * 2.0).round() / 2.0;
                                self.audio.set_eq_gains(self.settings.eq_gains);
                                changed = true;
                            }
                        }
                        let norm = (self.settings.eq_gains[i] / 12.0).clamp(-1.0, 1.0);
                        let y = mid_y - norm * (graph.height() * 0.5);
                        pts[i] = pos2(x, y);
                    }
                    if changed {
                        save_settings(&self.settings);
                    }

                    // Gradient fill under EQ curve
                    let mut mesh = Mesh::default();
                    for i in 0..5 {
                        let (a, b) = (pts[i], pts[i + 1]);
                        let base = mesh.vertices.len() as u32;
                        mesh.colored_vertex(a, GOLD.gamma_multiply(0.32));
                        mesh.colored_vertex(b, GOLD.gamma_multiply(0.32));
                        mesh.colored_vertex(pos2(b.x, graph.bottom()), GOLD.gamma_multiply(0.02));
                        mesh.colored_vertex(pos2(a.x, graph.bottom()), GOLD.gamma_multiply(0.02));
                        mesh.add_triangle(base, base + 1, base + 2);
                        mesh.add_triangle(base, base + 2, base + 3);
                    }
                    ep.add(Shape::mesh(mesh));
                    ep.add(Shape::line(pts.to_vec(), Stroke::new(2.5_f32, GOLD_HI)));
                    for pt in pts {
                        ep.circle_filled(pt, 5.5, Color32::WHITE);
                        ep.circle_stroke(pt, 5.5, Stroke::new(1.5_f32, GOLD));
                    }
                    ui.add_space(6.0);
                }

                // ── 2. Display & Mushaf ──
                section_hdr(ui, "العرض والمصحف", true);
                if flat_toggle(ui, "إظهار شريط «يُشغَّل الآن» الجانبي", "عرض غلاف السورة وكارت الآيات المباشر بجانب المحتوى", &mut self.settings.show_now_panel) {
                    self.now_panel_override = None;
                    save_settings(&self.settings);
                }
                #[cfg(windows)]
                if flat_toggle(ui, "الإغلاق إلى جوار الساعة", "زر × يخفي النافذة ويترك التشغيل مستمرًا. للخروج النهائي اضغط يمينًا على أيقونة البرنامج.", &mut self.settings.close_to_tray) {
                    save_settings(&self.settings);
                }

                // Mushaf font size row
                {
                    let (rect, _) = ui.allocate_exact_size(vec2(col_w, 54.0), Sense::hover());
                    let p = ui.painter().clone();
                    txt(&p, pos2(rect.right() - 6.0, rect.center().y - 10.0), Align2::RIGHT_CENTER, "حجم خط المصحف", 14.5, TEXT, col_w - 280.0);
                    txt(&p, pos2(rect.right() - 6.0, rect.center().y + 11.0), Align2::RIGHT_CENTER, "التحكم في حجم الخط العثماني في شاشة الآيات", 12.5, MUTED, col_w - 280.0);
                    let mut lx = rect.left();
                    for (lbl, sz) in [("عادي", 26.0_f32), ("متوسط", 32.0), ("كبير", 38.0)] {
                        let w = pill_w(&p, lbl);
                        let active = (self.settings.mushaf_size - sz).abs() < 1.0;
                        let (r, _) = pill_abs(ui, lx + w, rect.center().y, lbl, active, false);
                        if r.clicked() {
                            self.settings.mushaf_size = sz;
                            save_settings(&self.settings);
                        }
                        lx += w + 8.0;
                    }
                }

                // Zoom Level dot stepper
                {
                    let (rect, _) = ui.allocate_exact_size(vec2(col_w, 92.0), Sense::hover());
                    let p = ui.painter().clone();
                    txt(&p, pos2(rect.right() - 6.0, rect.top() + 14.0), Align2::RIGHT_CENTER, "مستوى تكبير الواجهة (Zoom)", 14.5, TEXT, col_w - 130.0);
                    txt(&p, pos2(rect.right() - 6.0, rect.top() + 34.0), Align2::RIGHT_CENTER, "يمكنك أيضاً التكبير والتصغير بالاختصار Ctrl + و Ctrl -", 12.0, MUTED, col_w - 130.0);
                    let rw = pill_w(&p, "إعادة ضبط");
                    let (zrst, _) = pill_abs(ui, rect.left() + rw, rect.top() + 24.0, "إعادة ضبط", false, false);
                    if zrst.clicked() {
                        self.settings.zoom = 1.0;
                        save_settings(&self.settings);
                    }
                    let stops: &[(f32, &str)] = &[(0.85, "85%"), (0.95, "95%"), (1.0, "100%"), (1.10, "110%"), (1.20, "120%")];
                    let sy = rect.bottom() - 28.0;
                    let x0 = rect.left() + 44.0;
                    let x1 = rect.right() - 44.0;
                    p.line_segment([pos2(x0, sy), pos2(x1, sy)], Stroke::new(1.5_f32, Color32::from_white_alpha(28)));
                    for (i, (zf, lbl)) in stops.iter().enumerate() {
                        let x = x0 + (x1 - x0) * (i as f32 / (stops.len() - 1) as f32);
                        let active = (self.settings.zoom - *zf).abs() < 0.03;
                        let dot_r = Rect::from_center_size(pos2(x, sy), Vec2::splat(26.0));
                        let dr = click(ui, dot_r, ("zm", i));
                        let dt = hov(ui, &dr);
                        if active {
                            p.circle_filled(pos2(x, sy), 7.0, GOLD);
                            p.circle_filled(pos2(x, sy), 3.0, Color32::WHITE);
                        } else {
                            p.circle_filled(pos2(x, sy), 5.0 + dt, SURFACE);
                            p.circle_stroke(pos2(x, sy), 5.0 + dt, Stroke::new(1.5_f32, mix(MUTED, TEXT, dt)));
                        }
                        txt(&p, pos2(x, sy + 18.0), Align2::CENTER_CENTER, lbl, 11.5, if active { TEXT } else { MUTED }, 48.0);
                        if dr.clicked() {
                            self.settings.zoom = *zf;
                            save_settings(&self.settings);
                        }
                    }
                }

                // ── 3. Sleep Timer ──
                section_hdr(ui, "مؤقت النوم", true);
                {
                    let (trect, _) = ui.allocate_exact_size(vec2(col_w, 56.0), Sense::hover());
                    let tp = ui.painter().clone();
                    let t_sub = if let Some(u) = self.sleep_until {
                        let rem = u.saturating_duration_since(std::time::Instant::now()).as_secs();
                        format!("الإيقاف التلقائي بعد {:02}:{:02}", rem / 60, rem % 60)
                    } else {
                        "إيقاف التلاوة تلقائياً بعد وقت محدد".to_string()
                    };
                    txt(&tp, pos2(trect.right() - 6.0, trect.center().y - 10.0), Align2::RIGHT_CENTER, "إيقاف مؤقت التلاوة", 14.5, TEXT, col_w - 330.0);
                    txt(&tp, pos2(trect.right() - 6.0, trect.center().y + 11.0), Align2::RIGHT_CENTER, &t_sub, 12.5, if self.sleep_until.is_some() { GOLD_HI } else { MUTED }, col_w - 330.0);
                    let mut lx = trect.left();
                    for (lbl, mins) in [("إيقاف", 0u64), ("15 د", 15), ("30 د", 30), ("60 د", 60)] {
                        let w = pill_w(&tp, lbl);
                        let (r, _) = pill_abs(ui, lx + w, trect.center().y, lbl, mins > 0 && self.sleep_until.is_some(), false);
                        if r.clicked() {
                            self.sleep_until = if mins == 0 { None } else { Some(std::time::Instant::now() + std::time::Duration::from_secs(mins * 60)) };
                        }
                        lx += w + 8.0;
                    }
                }

                // ── 4. Social / Discord ──
                section_hdr(ui, "التكامل", true);
                if flat_toggle(ui, "إظهار التلاوة على Discord", "يعرض اسم السورة والقارئ الحالي في بروفايلك على Discord", &mut self.settings.discord_rpc) {
                    save_settings(&self.settings);
                    self.sync_discord();
                }

                // ── 5. Storage & Backup ──
                section_hdr(ui, "التخزين والنسخ الاحتياطي", true);
                {
                    let dl_sz = format_size_mb(offline_audio_bytes());
                    let (r1, _) = ui.allocate_exact_size(vec2(col_w, 54.0), Sense::hover());
                    let p1 = ui.painter().clone();
                    txt(&p1, pos2(r1.right() - 6.0, r1.center().y - 10.0), Align2::RIGHT_CENTER, &format!("التحميلات الأوفلاين: {}", dl_sz), 14.5, TEXT, col_w - 190.0);
                    txt(&p1, pos2(r1.right() - 6.0, r1.center().y + 11.0), Align2::RIGHT_CENTER, "السور وحلقات البودكاست المحفوظة للاستماع بدون إنترنت", 12.5, MUTED, col_w - 190.0);
                    let dw = pill_w(&p1, "حذف التحميلات");
                    let (dbtn, _) = pill_abs(ui, r1.left() + dw, r1.center().y, "حذف التحميلات", false, false);
                    if dbtn.clicked() {
                        clear_offline_audio();
                    }

                    let c_sz = format_size_mb(temp_cache_bytes());
                    let (r2, _) = ui.allocate_exact_size(vec2(col_w, 54.0), Sense::hover());
                    let p2 = ui.painter().clone();
                    txt(&p2, pos2(r2.right() - 6.0, r2.center().y - 10.0), Align2::RIGHT_CENTER, &format!("الذاكرة المؤقتة (Cache): {}", c_sz), 14.5, TEXT, col_w - 190.0);
                    txt(&p2, pos2(r2.right() - 6.0, r2.center().y + 11.0), Align2::RIGHT_CENTER, &format!("{} محفوظة لتسريع فتح الصفحات", ar_count(self.images.cached_count(), "صورة واحدة", "صورتان", "صور", "صورة")), 12.5, MUTED, col_w - 190.0);
                    let cw = pill_w(&p2, "مسح الكاش");
                    let (cbtn, _) = pill_abs(ui, r2.left() + cw, r2.center().y, "مسح الكاش", false, false);
                    if cbtn.clicked() {
                        self.images.clear_cache();
                    }

                    let root_str = cache_root().to_string_lossy().to_string();
                    let (r3, _) = ui.allocate_exact_size(vec2(col_w, 54.0), Sense::hover());
                    let p3 = ui.painter().clone();
                    txt(&p3, pos2(r3.right() - 6.0, r3.center().y - 10.0), Align2::RIGHT_CENTER, "مجلد التخزين المحلي", 14.5, TEXT, col_w - 170.0);
                    txt(&p3, pos2(r3.right() - 6.0, r3.center().y + 11.0), Align2::RIGHT_CENTER, &root_str, 12.0, MUTED, col_w - 170.0);
                    let ow = pill_w(&p3, "فتح المجلد");
                    let (obtn, _) = pill_abs(ui, r3.left() + ow, r3.center().y, "فتح المجلد", false, false);
                    if obtn.clicked() {
                        let _ = std::process::Command::new("explorer").arg(cache_root()).spawn();
                    }

                    // JSON Backup row
                    let (brect, _) = ui.allocate_exact_size(vec2(col_w, 58.0), Sense::hover());
                    let bp = ui.painter().clone();
                    txt(&bp, pos2(brect.right() - 6.0, brect.center().y - 10.0), Align2::RIGHT_CENTER, "النسخ الاحتياطي والمزامنة (JSON)", 14.5, TEXT, col_w - 290.0);
                    let bsub = match &self.backup_msg {
                        Some((m, _)) => m.as_str(),
                        None => "تصدير أو استيراد المفضلة وتقدم الاستماع في ملف AD-Quran-Backup.json",
                    };
                    let bcol = match &self.backup_msg {
                        Some((_, true)) => GOLD_HI,
                        Some((_, false)) => ROSE,
                        None => MUTED,
                    };
                    txt(&bp, pos2(brect.right() - 6.0, brect.center().y + 11.0), Align2::RIGHT_CENTER, bsub, 12.0, bcol, col_w - 290.0);
                    let ew = pill_w(&bp, "تصدير نسخة");
                    let (ebtn, _) = pill_abs(ui, brect.left() + ew, brect.center().y, "تصدير نسخة", true, false);
                    if ebtn.clicked() {
                        self.save_current_progress(true);
                        let bundle = BackupBundle {
                            settings: self.settings.clone(),
                            liked: self.liked.clone(),
                            liked_eps: self.liked_eps.clone(),
                            progress: self.progress.clone(),
                        };
                        self.backup_msg = match export_backup(&bundle) {
                            Ok(_) => Some(("تم حفظ النسخة الاحتياطية على سطح المكتب (AD-Quran-Backup.json)".to_string(), true)),
                            Err(e) => Some((format!("فشل التصدير: {}", e), false)),
                        };
                    }
                    let iw = pill_w(&bp, "استيراد نسخة");
                    let (ibtn, _) = pill_abs(ui, brect.left() + ew + 8.0 + iw, brect.center().y, "استيراد نسخة", false, false);
                    if ibtn.clicked() {
                        self.backup_msg = match import_backup() {
                            Ok((b, _)) => {
                                self.settings = b.settings;
                                self.prayer_city_buf.clone_from(&self.settings.prayer_city);
                                self.prayer_country_buf.clone_from(&self.settings.prayer_country);
                                self.prayer_location_request = None;
                                self.prayer_location_error = None;
                                self.adhan_banner = None;
                                self.prayer.sync(&self.settings, false);
                                self.liked = b.liked;
                                self.liked_eps = b.liked_eps;
                                self.progress = b.progress;
                                if self.audio.has_sink() || self.audio.is_loading() {
                                    self.settings.last_playback = self.track.as_ref().map(|track| LastPlayback {
                                        track: track.saved(), duration_secs: self.audio.total_secs(),
                                    });
                                } else {
                                    self.track = Track::restore(&self.settings, &self.progress);
                                    self.active_rec = self.settings.last_rec_idx.min(RECITERS.len().saturating_sub(1));
                                    self.scrub = None;
                                }
                                self.audio.enhance.store(self.settings.enhance, Ordering::SeqCst);
                                self.audio.mono.store(self.settings.mono, Ordering::SeqCst);
                                self.audio.eq_enabled.store(self.settings.eq_enabled, Ordering::SeqCst);
                                self.audio.set_eq_gains(self.settings.eq_gains);
                                save_settings(&self.settings);
                                save_liked(&self.liked);
                                save_liked_episodes(&self.liked_eps);
                                save_progress(&self.progress);
                                Some(("تم استيراد المفضلة وتقدم الاستماع بنجاح!".to_string(), true))
                            }
                            Err(e) => Some((e, false)),
                        };
                    }
                }

                // ── 6. Privacy & About (in-app) ──
                section_hdr(ui, "الخصوصية والأمان وعن التطبيق", true);
                {
                    let (prect, _) = ui.allocate_exact_size(vec2(col_w, 58.0), Sense::hover());
                    let pp = ui.painter().clone();
                    txt(&pp, pos2(prect.right() - 6.0, prect.center().y - 10.0), Align2::RIGHT_CENTER, &format!("AD Quran v{} — شفافية كاملة ومفتوح المصدر", env!("CARGO_PKG_VERSION")), 14.5, TEXT, col_w - 170.0);
                    txt(&pp, pos2(prect.right() - 6.0, prect.center().y + 11.0), Align2::RIGHT_CENTER, "تفاصيل الخصوصية، أمان التحديثات، والتواصل مع المطور داخل التطبيق", 12.5, MUTED, col_w - 170.0);
                    let pw = pill_w(&pp, "عرض التفاصيل");
                    let (pbtn, _) = pill_abs(ui, prect.left() + pw, prect.center().y, "عرض التفاصيل", false, false);
                    if pbtn.clicked() {
                        self.view = View::Privacy;
                    }
                }

                ui.add_space(24.0);
            });
        });
    }

    fn ui_privacy(&mut self, ui: &mut egui::Ui) {
        let avail_w = ui.available_width();
        let col_w = avail_w.min(860.0);
        let pad_x = ((avail_w - col_w) * 0.5).max(0.0);

        ui.horizontal(|ui| {
            if pad_x > 0.0 {
                ui.add_space(pad_x);
            }
            ui.vertical(|ui| {
                ui.set_width(col_w);

                // Top back button
                let (brect, _) = ui.allocate_exact_size(vec2(col_w, 42.0), Sense::hover());
                let (back_btn, _) = pill_abs(ui, brect.right(), brect.center().y, "رجوع للإعدادات", false, false);
                if back_btn.clicked() {
                    self.view = View::Settings;
                }
                ui.add_space(12.0);

                // ── 1. Hero Trust Center Banner ──
                let hero_h = 196.0;
                let (hrect, _) = ui.allocate_exact_size(vec2(col_w, hero_h), Sense::hover());
                let hp = ui.painter().clone();
                rounded_grad(&hp, hrect, 22.0, |q| {
                    let t = ((q.y - hrect.top()) / hrect.height()).clamp(0.0, 1.0);
                    mix(Color32::from_rgb(56, 16, 26), CARD, t)
                });
                hp.rect_stroke(hrect, 22.0, Stroke::new(1.0_f32, GOLD.gamma_multiply(0.35)));

                // App emblem + vector shield accent on the right
                let em_r = Rect::from_center_size(pos2(hrect.right() - 52.0, hrect.top() + 56.0), Vec2::splat(56.0));
                if let Some(tex) = &self.logo_tex {
                    egui::Image::new((tex.id(), tex.size_vec2()))
                        .fit_to_exact_size(em_r.size())
                        .rounding(Rounding::same(14.0))
                        .paint_at(ui, em_r);
                }
                txt(&hp, pos2(em_r.left() - 18.0, hrect.top() + 42.0), Align2::RIGHT_CENTER, "مركز الخصوصية والأمان", 26.0, TEXT, col_w - 130.0);
                txt(&hp, pos2(em_r.left() - 18.0, hrect.top() + 72.0), Align2::RIGHT_CENTER, "مبني بلغة Rust الأصلية · مفتوح المصدر بالكامل · بدون أي تتبع أو إعلانات", 13.5, Color32::from_white_alpha(190), col_w - 130.0);

                // 4 Live Trust Badges row inside the hero
                let badges: &[(&str, &str)] = &[
                    ("0%", "تتبع وتحليلات"),
                    ("HTTPS", "اتصالات مشفّرة"),
                    ("100%", "مفتوح المصدر"),
                    ("Local", "تخزين محلي فقط"),
                ];
                let bgap = 12.0;
                let bw = (col_w - 48.0 - bgap * 3.0) / 4.0;
                let by = hrect.bottom() - 78.0;
                for (i, (val, lbl)) in badges.iter().enumerate() {
                    let bx = hrect.right() - 24.0 - (i as f32 + 1.0) * bw - i as f32 * bgap;
                    let br = Rect::from_min_size(pos2(bx, by), vec2(bw, 58.0));
                    hp.rect_filled(br, 14.0, Color32::from_rgba_unmultiplied(10, 10, 14, 150));
                    hp.rect_stroke(br, 14.0, Stroke::new(1.0_f32, Color32::from_white_alpha(18)));
                    txt(&hp, pos2(br.center().x, br.center().y - 10.0), Align2::CENTER_CENTER, val, 17.5, GOLD_HI, bw - 12.0);
                    txt(&hp, pos2(br.center().x, br.center().y + 13.0), Align2::CENTER_CENTER, lbl, 11.5, MUTED, bw - 12.0);
                }

                ui.add_space(20.0);

                // ── 2. Two-Column Security & Transparency Grid ──
                let cards: &[(&str, &str, &str)] = &[
                    (
                        "01",
                        "لا تتبع ولا تحليلات",
                        "إذا اخترت استخدام موقعك، تُحفظ إحداثياته التقريبية محلياً وتُرسل إلى خدمة المواقيت عند تحديث الجدول.",
                    ),
                    (
                        "02",
                        "كود مفتوح المصدر بالكامل",
                        "مبني بلغة Rust الأصلية بدون إعلانات أو متصفح خفي، والكود المصدري متاح بالكامل للمراجعة العامة على GitHub.",
                    ),
                    (
                        "03",
                        "تحديثات بشفافية كاملة",
                        "يتحقق من صفحة Releases الرسمية على GitHub فقط، ولا يحمّل أو يثبّت أي تحديث إلا بعد موافقتك وضغطك على زر التحديث.",
                    ),
                    (
                        "04",
                        "تخزين محلي على جهازك",
                        "تُحفظ إعداداتك والمفضلة وتقدم الاستماع محلياً داخل مجلد التطبيق على جهازك مع إمكانية التصدير والحذف في أي وقت.",
                    ),
                    (
                        "05",
                        "تكامل اختياري مع Discord",
                        "ميزة عرض السورة الحالية على بروفايلك في Discord اختيارية بالكامل ويمكن إيقافها أو تشغيلها في أي لحظة من الإعدادات.",
                    ),
                    (
                        "06",
                        "ترخيص مجاني وغير تجاري",
                        "AD Quran تطبيق مجاني بالكامل مخصص للاستماع للقرآن الكريم والبودكاست الإسلامي بصدق وبدون أي أغراض تجارية.",
                    ),
                ];

                let gap = 14.0;
                let cw = (col_w - gap) * 0.5;
                let p_measure = ui.painter().clone();
                for pair in cards.chunks(2) {
                    let row_h = 124.0;
                    let (rfull, _) = ui.allocate_exact_size(vec2(col_w, row_h), Sense::hover());
                    let p = ui.painter().clone();
                    for (ci, (num, title, desc)) in pair.iter().enumerate() {
                        let x = if ci == 0 { rfull.right() - cw } else { rfull.left() };
                        let cr = Rect::from_min_size(pos2(x, rfull.top()), vec2(cw, row_h));
                        p.rect_filled(cr, 18.0, CARD);
                        p.rect_stroke(cr, 18.0, Stroke::new(1.0_f32, Color32::from_white_alpha(14)));
                        // Subtle numbered badge top-right
                        let bc = pos2(cr.right() - 28.0, cr.top() + 28.0);
                        p.circle_filled(bc, 14.0, GOLD.gamma_multiply(0.18));
                        p.circle_stroke(bc, 14.0, Stroke::new(1.0_f32, GOLD.gamma_multiply(0.55)));
                        txt(&p, bc, Align2::CENTER_CENTER, num, 11.5, GOLD_HI, 26.0);
                        txt(&p, pos2(cr.right() - 52.0, cr.top() + 28.0), Align2::RIGHT_CENTER, title, 15.0, TEXT, cw - 70.0);
                        let lines = wrap_lines(&p_measure, desc, 12.5, cw - 36.0, true);
                        let mut dy = cr.top() + 56.0;
                        for line in lines.iter().take(3) {
                            txt(&p, pos2(cr.right() - 18.0, dy), Align2::RIGHT_CENTER, line, 12.5, MUTED, cw - 36.0);
                            dy += 20.0;
                        }
                    }
                    ui.add_space(gap);
                }

                ui.add_space(6.0);

                // ── 3. Network Transparency Table ──
                let endpoints: &[(&str, &str)] = &[
                    ("cdn.mp3quran.net  ·  mp3quran.net", "بث التلاوات الصوتية وجلب توقيتات الآيات"),
                    ("api.alquran.cloud", "نص المصحف العثماني والتفسير الميسر والترجمة المعتمدة"),
                    ("api.aladhan.com  ·  cdn.aladhan.com", "جلب مواقيت الصلاة والتاريخ الهجري وصوت الأذان"),
                    ("archive.org  ·  anchor.fm", "جلب وتشغيل حلقات البودكاست والسيرة النبوية"),
                    ("api.github.com", "التحقق من وجود إصدار أحدث رسمي على GitHub فقط"),
                ];
                let th = 52.0 + endpoints.len() as f32 * 40.0 + 12.0;
                let (trect, _) = ui.allocate_exact_size(vec2(col_w, th), Sense::hover());
                let tp = ui.painter().clone();
                tp.rect_filled(trect, 18.0, CARD);
                tp.rect_stroke(trect, 18.0, Stroke::new(1.0_f32, Color32::from_white_alpha(14)));
                txt(&tp, pos2(trect.right() - 22.0, trect.top() + 26.0), Align2::RIGHT_CENTER, "شفافية الاتصالات الشبكية (HTTPS فقط)", 15.5, TEXT, col_w - 44.0);
                for (i, (host, purpose)) in endpoints.iter().enumerate() {
                    let y = trect.top() + 52.0 + i as f32 * 40.0;
                    tp.line_segment([pos2(trect.left() + 20.0, y), pos2(trect.right() - 20.0, y)], Stroke::new(1.0_f32, Color32::from_white_alpha(10)));
                    let cy = y + 20.0;
                    txt(&tp, pos2(trect.right() - 22.0, cy), Align2::RIGHT_CENTER, purpose, 13.0, TEXT, col_w * 0.56);
                    let g = tp.layout_no_wrap((*host).to_string(), FontId::proportional(12.0), GOLD_HI);
                    tp.galley(pos2(trect.left() + 22.0, cy - g.size().y * 0.5), g, GOLD_HI);
                }

                ui.add_space(18.0);

                // ── 4. Developer & Community Footer Card ──
                let (drect, _) = ui.allocate_exact_size(vec2(col_w, 152.0), Sense::hover());
                let dp = ui.painter().clone();
                rounded_grad(&dp, drect, 20.0, |q| {
                    let t = ((q.x - drect.left()) / drect.width()).clamp(0.0, 1.0);
                    mix(CARD, Color32::from_rgb(38, 16, 22), t * 0.55)
                });
                dp.rect_stroke(drect, 20.0, Stroke::new(1.0_f32, GOLD.gamma_multiply(0.35)));
                txt(&dp, pos2(drect.right() - 24.0, drect.top() + 28.0), Align2::RIGHT_CENTER, "عن المطور والتواصل", 17.0, GOLD_HI, col_w - 48.0);
                txt(
                    &dp,
                    pos2(drect.right() - 24.0, drect.top() + 56.0),
                    Align2::RIGHT_CENTER,
                    &format!("تطوير: DR.AD — AboElsid  ·  الإصدار v{}", env!("CARGO_PKG_VERSION")),
                    14.0,
                    TEXT,
                    col_w - 48.0,
                );
                txt(
                    &dp,
                    pos2(drect.right() - 24.0, drect.top() + 80.0),
                    Align2::RIGHT_CENTER,
                    "للاقتراحات أو الإبلاغ عن أي مشكلة تواصل معنا مباشرة عبر ديسكورد أو GitHub",
                    12.5,
                    MUTED,
                    col_w - 48.0,
                );

                let cy = drect.bottom() - 32.0;
                let mut bx = drect.right() - 24.0;
                for (lbl, url, filled) in [
                    ("سيرفر ديسكورد", "https://discord.gg/QJC8KWZ6F6", true),
                    ("الكود على GitHub", "https://github.com/AboElsid/AD-Quran", false),
                    ("الإبلاغ عن مشكلة", "https://github.com/AboElsid/AD-Quran/issues", false),
                ] {
                    let (btn, left) = pill_abs(ui, bx, cy, lbl, filled, false);
                    if btn.clicked() {
                        ui.ctx().open_url(egui::OpenUrl::new_tab(url));
                    }
                    bx = left - 10.0;
                }

                ui.add_space(24.0);
            });
        });
    }

    fn ui_search(&mut self, ui: &mut egui::Ui) {
        let q = self.search.trim().to_string();
        self.title_row(ui, "نتائج البحث", &format!("«{}»", q));
        let recs: Vec<usize> = RECITERS.iter().enumerate().filter(|(_, r)| r.name.contains(&q)).map(|(i, _)| i).collect();
        let surahs: Vec<usize> = SURAHS.iter().enumerate().filter(|(_, s)| s.contains(&q)).map(|(i, _)| i + 1).collect();
        if recs.is_empty() && surahs.is_empty() {
            let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 120.0), Sense::hover());
            let p = ui.painter().clone();
            ic_search(&p, pos2(rect.center().x, rect.center().y - 22.0), 34.0, MUTED.gamma_multiply(0.5));
            txt(&p, pos2(rect.center().x, rect.center().y + 22.0), Align2::CENTER_CENTER, "لا توجد نتائج مطابقة", 15.0, MUTED, rect.width());
            return;
        }
        if !recs.is_empty() {
            let rects = grid_rects(ui, recs.len(), 172.0, 16.0, 8, |cw| cw + 56.0);
            for (k, rect) in rects.iter().enumerate() {
                let i = recs[k];
                let r = &RECITERS[i];
                if self.media_card(ui, *rect, ("sq", i), CardArt::Circle(r.image, r.name), r.name, "قارئ", MUTED).is_some() {
                    self.open_reciter(i, None);
                }
            }
        }
        if !surahs.is_empty() {
            self.section(ui, "السور", None);
            let ar_i = self.active_rec;
            for num in surahs {
                let playing = self.is_playing_surah(ar_i, num);
                let (go, _) = self.list_row(ui, ("ss", num), Some(num), &format!("سورة {}", SURAHS[num - 1]), RECITERS[ar_i].name, playing, None);
                if go {
                    self.play_surah(ar_i, num);
                }
            }
        }
    }
}

fn main() -> eframe::Result<()> {
    let icon = resvg::usvg::Tree::from_data(LOGO_SVG, &resvg::usvg::Options::default()).ok().and_then(|tree| {
        let sz = tree.size();
        let scale = 64.0 / sz.width().max(sz.height()).max(1.0);
        let mut pixmap = resvg::tiny_skia::Pixmap::new(64, 64)?;
        let dx = (64.0 - sz.width() * scale) * 0.5;
        let dy = (64.0 - sz.height() * scale) * 0.5;
        let ts = resvg::tiny_skia::Transform::from_scale(scale, scale).post_translate(dx, dy);
        resvg::render(&tree, ts, &mut pixmap.as_mut());
        Some(std::sync::Arc::new(egui::IconData { rgba: pixmap.take(), width: 64, height: 64 }))
    });
    let mut vp = egui::ViewportBuilder::default()
        .with_decorations(false)
        .with_inner_size([1280.0, 820.0])
        .with_min_inner_size([940.0, 640.0])
        .with_title("AD Quran");
    if let Some(ic) = icon {
        vp = vp.with_icon(ic);
    }
    let options = eframe::NativeOptions {
        viewport: vp,
        ..Default::default()
    };
    eframe::run_native("AD Quran", options, Box::new(|cc| Ok(Box::new(AdQuranApp::new(cc)))))
}
