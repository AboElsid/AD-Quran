use crate::app::*;

pub(in crate::app) fn icon_btn(ui: &mut egui::Ui, center: Pos2, size: f32, key: &str, f: impl FnOnce(&Painter, Pos2, f32)) -> egui::Response {
    let rect = Rect::from_center_size(center, Vec2::splat(size));
    let r = click(ui, rect, key);
    let t = hov(ui, &r);
    f(ui.painter(), center, t);
    r
}

/// Width of a `pill_abs` button for `label`.
pub(in crate::app) fn pill_w(p: &Painter, label: &str) -> f32 {
    p.layout_no_wrap(a(label), FontId::proportional(15.0), TEXT).size().x + 44.0
}

/// Filled pill button placed absolutely, right edge at `right`. Returns (response, left edge).
pub(in crate::app) fn pill_abs(ui: &mut egui::Ui, right: f32, cy: f32, label: &str, filled: bool, play: bool) -> (egui::Response, f32) {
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

pub(in crate::app) fn nav_item(ui: &egui::Ui, rect: Rect, label: &str, active: bool) -> egui::Response {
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

pub(in crate::app) fn app_menu_row(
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
pub(in crate::app) fn chip(ui: &mut egui::Ui, label: &str, active: bool) -> egui::Response {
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

pub(in crate::app) struct BarOut {
    pub(in crate::app) live: Option<f32>,
    pub(in crate::app) released: bool,
}

/// LTR slider: fill grows from the left edge (standard media player direction).
pub(in crate::app) fn bar(ui: &mut egui::Ui, rect: Rect, key: &str, frac: f32) -> BarOut {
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

#[allow(dead_code)]
pub(in crate::app) fn toggle_row(ui: &mut egui::Ui, title: &str, desc: &str, val: &mut bool) -> bool {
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

pub(in crate::app) fn cols_for(avail: f32, min_w: f32, gap: f32, max_cols: usize) -> usize {
    (((avail + gap) / (min_w + gap)).floor() as usize).clamp(1, max_cols)
}

/// Lay out `count` cells right-to-left. Returns one rect per cell.
pub(in crate::app) fn grid_rects(ui: &mut egui::Ui, count: usize, min_w: f32, gap: f32, max_cols: usize, hf: impl Fn(f32) -> f32) -> Vec<Rect> {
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
