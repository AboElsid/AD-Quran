use crate::app::*;

pub(in crate::app) fn ic_download(p: &Painter, center: Pos2, color: Color32) {
    let stroke = Stroke::new(1.6_f32, color);
    p.line_segment([center + vec2(0.0, -7.0), center + vec2(0.0, 3.0)], stroke);
    p.line_segment([center + vec2(-4.0, -1.0), center + vec2(0.0, 3.0)], stroke);
    p.line_segment([center + vec2(0.0, 3.0), center + vec2(4.0, -1.0)], stroke);
    p.line_segment([center + vec2(-6.0, 7.0), center + vec2(6.0, 7.0)], stroke);
}

pub(in crate::app) fn arc(p: &Painter, c: Pos2, rad: f32, a0: f32, a1: f32, st: Stroke) {
    let pts: Vec<Pos2> = (0..=14)
        .map(|i| {
            let ang = (a0 + (a1 - a0) * i as f32 / 14.0).to_radians();
            pos2(c.x + rad * ang.cos(), c.y + rad * ang.sin())
        })
        .collect();
    p.add(Shape::line(pts, st));
}

pub(in crate::app) fn ic_play(p: &Painter, c: Pos2, s: f32, col: Color32) {
    let pts = vec![pos2(c.x - 0.30 * s, c.y - 0.46 * s), pos2(c.x - 0.30 * s, c.y + 0.46 * s), pos2(c.x + 0.50 * s, c.y)];
    p.add(Shape::convex_polygon(pts, col, Stroke::new(s * 0.12, col)));
}

pub(in crate::app) fn ic_pause(p: &Painter, c: Pos2, s: f32, col: Color32) {
    for dx in [-0.22_f32, 0.22] {
        p.rect_filled(Rect::from_center_size(pos2(c.x + dx * s, c.y), vec2(0.24 * s, 0.9 * s)), s * 0.06, col);
    }
}

pub(in crate::app) fn ic_skip(p: &Painter, c: Pos2, s: f32, col: Color32, next: bool) {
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

pub(in crate::app) fn ic_repeat(p: &Painter, c: Pos2, s: f32, col: Color32) {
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

pub(in crate::app) fn ic_heart(p: &Painter, c: Pos2, s: f32, col: Color32, filled: bool) {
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

pub(in crate::app) fn ic_sparkle(p: &Painter, c: Pos2, s: f32, col: Color32, filled: bool) {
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

pub(in crate::app) fn ic_lyrics(p: &Painter, c: Pos2, s: f32, col: Color32) {
    let stroke = Stroke::new((s * 0.085).max(1.4), col);
    p.rect_stroke(Rect::from_center_size(c, vec2(0.78, 0.94) * s), s * 0.12, stroke);
    for (y, left) in [(-0.20, -0.20), (0.0, -0.20), (0.20, -0.05)] {
        p.line_segment([c + vec2(left, y) * s, c + vec2(0.20, y) * s], stroke);
    }
}

pub(in crate::app) fn ic_volume(p: &Painter, c: Pos2, s: f32, col: Color32, vol: f32, muted: bool) {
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

pub(in crate::app) fn ic_home(p: &Painter, c: Pos2, s: f32, col: Color32) {
    let point = |x, y| c + vec2(x, y) * s;
    let stroke = Stroke::new((s * 0.085).max(1.4), col);
    p.add(Shape::line(vec![point(-0.46, -0.06), point(0.0, -0.44), point(0.46, -0.06)], stroke));
    p.add(Shape::line(vec![
        point(-0.34, -0.15), point(-0.34, 0.37), point(-0.11, 0.37),
        point(-0.11, 0.09), point(0.11, 0.09), point(0.11, 0.37),
        point(0.34, 0.37), point(0.34, -0.15),
    ], stroke));
}

pub(in crate::app) fn ic_search(p: &Painter, c: Pos2, s: f32, col: Color32) {
    let stroke = Stroke::new((s * 0.085).max(1.4), col);
    p.circle_stroke(c + vec2(-0.10, -0.10) * s, 0.30 * s, stroke);
    p.line_segment([c + vec2(0.12, 0.12) * s, c + vec2(0.40, 0.40) * s], stroke);
}

pub(in crate::app) fn ic_eq(p: &Painter, c: Pos2, time: f64, col: Color32) {
    for i in 0..3 {
        let h = 6.0 + 11.0 * (0.5 + 0.5 * ((time * 5.5) as f32 + i as f32 * 1.9).sin());
        let x = c.x + (i as f32 - 1.0) * 6.0;
        p.rect_filled(Rect::from_min_max(pos2(x - 1.7, c.y + 8.0 - h), pos2(x + 1.7, c.y + 8.0)), 1.5, col);
    }
}
