use crate::app::*;

pub(in crate::app) const BG: Color32 = Color32::from_rgb(9, 9, 11);
pub(in crate::app) const SURFACE: Color32 = Color32::from_rgb(14, 14, 17);
pub(in crate::app) const CARD: Color32 = Color32::from_rgb(22, 22, 26);
pub(in crate::app) const CARD_HI: Color32 = Color32::from_rgb(34, 34, 40);
pub(in crate::app) const BORDER: Color32 = Color32::from_rgb(49, 46, 53);
pub(in crate::app) const GOLD: Color32 = Color32::from_rgb(225, 29, 38);
pub(in crate::app) const GOLD_HI: Color32 = Color32::from_rgb(255, 62, 72);
pub(in crate::app) const WINE: Color32 = Color32::from_rgb(90, 12, 18);
pub(in crate::app) const ROSE: Color32 = Color32::from_rgb(225, 29, 38);
pub(in crate::app) const TEXT: Color32 = Color32::from_rgb(245, 245, 247);
pub(in crate::app) const MUTED: Color32 = Color32::from_rgb(154, 154, 164);
pub(in crate::app) const INK: Color32 = Color32::from_rgb(255, 255, 255);

thread_local! {
    static AR_CACHE: RefCell<HashMap<String, String>> = RefCell::new(HashMap::new());
}

/// Cached Arabic shaping (reshape + bidi) so we don't redo it every frame.
pub(in crate::app) fn a(s: &str) -> String {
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
pub(in crate::app) fn txt(p: &Painter, pos: Pos2, al: Align2, s: &str, size: f32, col: Color32, max_w: f32) -> Rect {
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

pub(in crate::app) fn hash_str_fast(s: &str) -> u64 {
    let mut h: u64 = 14695981039346656037;
    for b in s.as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(1099511628211);
    }
    h
}

/// Wraps text into lines that fit within `max_w` (cached per width bucket so 60 FPS scrolling has zero lag).
pub(in crate::app) fn wrap_lines(p: &Painter, text: &str, size: f32, max_w: f32, shape_ar: bool) -> Vec<String> {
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

pub(in crate::app) fn mix(x: Color32, y: Color32, t: f32) -> Color32 {
    x.lerp_to_gamma(y, t.clamp(0.0, 1.0))
}

pub(in crate::app) fn fmt_time(s: u64) -> String {
    format!("{}:{:02}", s / 60, s % 60)
}

pub(in crate::app) fn click(ui: &egui::Ui, rect: Rect, key: impl std::hash::Hash) -> egui::Response {
    ui.interact(rect, ui.id().with(key), Sense::click()).on_hover_cursor(CursorIcon::PointingHand)
}

pub(in crate::app) fn text_link(ui: &egui::Ui, rect: Rect, key: impl std::hash::Hash, hint: &str) -> bool {
    let response = click(ui, rect.expand2(vec2(3.0, 1.0)), key).on_hover_text(a(hint));
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, hint));
    if response.hovered() || response.has_focus() {
        ui.painter().line_segment([rect.left_bottom(), rect.right_bottom()], Stroke::new(1.0_f32, MUTED));
    }
    response.clicked()
}

/// Smooth 0→1 hover animation.
pub(in crate::app) fn hov(ui: &egui::Ui, r: &egui::Response) -> f32 {
    ui.ctx().animate_bool_with_time(r.id.with("hov"), r.hovered(), 0.14)
}

pub(in crate::app) fn rr_points(rect: Rect, r: f32) -> Vec<Pos2> {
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
pub(in crate::app) fn rounded_grad(p: &Painter, rect: Rect, r: f32, f: impl Fn(Pos2) -> Color32) {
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

pub(in crate::app) fn fan(p: &Painter, c: Pos2, pts: &[Pos2], col: Color32) {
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

pub(in crate::app) fn star8(p: &Painter, c: Pos2, s: f32, stroke: Stroke) {
    p.rect_stroke(Rect::from_center_size(c, Vec2::splat(s * 2.0)), Rounding::ZERO, stroke);
    let d = s * 1.414;
    p.add(Shape::closed_line(
        vec![pos2(c.x, c.y - d), pos2(c.x + d, c.y), pos2(c.x, c.y + d), pos2(c.x - d, c.y)],
        stroke,
    ));
}

pub(in crate::app) fn paint_geometric_pattern(painter: &Painter, area: Rect, texture: egui::TextureId) {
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
