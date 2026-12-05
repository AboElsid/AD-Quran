use crate::app::*;

impl AdQuranApp {
    pub(in crate::app) fn ui_privacy(&mut self, ui: &mut egui::Ui) {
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

                let endpoints: &[(&str, &str)] = &[
                    ("cdn.mp3quran.net  ·  mp3quran.net", "بث التلاوات الصوتية وجلب توقيتات الآيات"),
                    ("quranenc.com", "التفسير الميسر وترجمة معاني القرآن الكريم (موسوعة القرآن الكريم · IslamHouse)"),
                    ("api.alquran.cloud", "نص المصحف العثماني ومصدر احتياطي للتفسير والترجمة"),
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
}
