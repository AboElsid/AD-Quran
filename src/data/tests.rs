use super::{ar, AppSettings};

#[test]
fn old_desktop_widget_preferences_do_not_reset_the_taskbar_counter() {
    let old = serde_json::json!({
        "enhance": false,
        "autoplay": true,
        "prayer_widget": true,
        "prayer_widget_x": 124.0,
        "prayer_taskbar": true,
        "prayer_taskbar_offset": 30
    });
    let settings: AppSettings = serde_json::from_value(old).unwrap();
    assert!(settings.prayer_taskbar);
    assert_eq!(settings.prayer_taskbar_offset, 30);
    assert_eq!(settings.prayer_alert_mask, crate::prayer::ALL_PRAYER_ALERTS);
    assert!(settings.downloads.is_empty());
    assert!(settings.reading_position.is_none());
    assert!(serde_json::to_value(settings).unwrap().get("prayer_widget").is_none());
}

#[test]
fn numbers_inside_arabic_are_not_reversed() {
    let s18 = ar("سورة 18");
    assert!(s18.contains("18"), "expected '18' in {:?}", s18);
    assert!(!s18.contains("81"), "unexpected '81' in {:?}", s18);

    let s67 = ar("سورة 67");
    assert!(s67.contains("67"), "expected '67' in {:?}", s67);

    let s56 = ar("سورة 56");
    assert!(s56.contains("56"), "expected '56' in {:?}", s56);

    let kahf = ar("سورة الكهف · مكية · 110 آية");
    assert!(kahf.contains("110"), "expected '110' in {:?}", kahf);
    assert!(!kahf.contains("011"), "unexpected '011' in {:?}", kahf);
}

#[test]
fn leading_numbers_keep_arabic_reversed_and_shaped() {
    let one_surah = ar("1 سورة");
    let surah_only = ar("سورة");
    assert_eq!(one_surah, format!("{} 1", surah_only));

    let twenty_reciters = ar("20 قارئ");
    let reciter_only = ar("قارئ");
    assert_eq!(twenty_reciters, format!("{} 20", reciter_only));
}

#[test]
fn brackets_and_latin_in_arabic() {
    let s = ar("في ظلال السيرة (العهد المكي)");
    let open_pos = s.find('(').expect("expected '('");
    let close_pos = s.find(')').expect("expected ')'");
    assert!(open_pos < close_pos, "visual '(' should appear left of ')' in {:?}", s);

    let upd = ar("يوجد تحديث جديد (v2.1.0) متاح الآن لـ AD Quran");
    assert!(upd.contains("v2.1.0"), "expected 'v2.1.0' in {:?}", upd);
    assert!(upd.contains("AD Quran"), "expected 'AD Quran' in {:?}", upd);
}

#[test]
fn lam_alef_ligatures_and_basmalah_are_exact() {
    // Isolated Lam-Alef variants (preceded by non-connecting Alif / start of word)
    assert!(ar("الأرض").contains('\u{FEF7}'), "الأرض should use U+FEF7 (ﻷ)");
    assert!(ar("قصص الأنبياء").contains('\u{FEF7}'), "الأنبياء should use U+FEF7 (ﻷ)");
    assert!(ar("لآبائهم").contains('\u{FEF5}'), "لآبائهم should use U+FEF5 (ﻵ)");
    assert!(ar("الآيات").contains('\u{FEF5}'), "الآيات should use U+FEF5 (ﻵ)");
    assert!(ar("الإنجليزية").contains('\u{FEF9}'), "الإنجليزية should use U+FEF9 (ﻹ)");
    assert!(ar("إلا").contains('\u{FEFB}'), "إلا should use U+FEFB (ﻻ)");
    assert!(ar("الاثنين").contains('\u{FEFB}'), "الاثنين should use U+FEFB (ﻻ)");
    // Final (right-connected) Lam-Alef variants
    assert!(ar("اختلاف").contains('\u{FEFC}'), "اختلاف should use U+FEFC (ﻼ)");
    assert!(ar("ملأ").contains('\u{FEF8}'), "ملأ should use U+FEF8 (ﻸ)");

    // Basmalah separation, double-space collapse & waqf mark gluing
    let kahf1 = super::clean_ayah_text(18, 1, "بسم الله الرحمن الرحيم  الحمد لله   الذي أنزل عِوَجَا ۜ");
    assert_eq!(kahf1, "الحمد لله الذي أنزل عِوَجَاۜ");
    let kahf5 = super::clean_ayah_text(18, 5, "مَّا لَهُم بِهِۦ مِنْ عِلْمٍ وَلَا لِءَابَآئِهِمْ ۚ كَبُرَتْ");
    assert_eq!(kahf5, "مَّا لَهُم بِهِۦ مِنْ عِلْمٍ وَلَا لِءَابَآئِهِمْۚ كَبُرَتْ");
    let fatiha1 = super::clean_ayah_text(1, 1, "بسم الله الرحمن الرحيم");
    assert_eq!(fatiha1, "بسم الله الرحمن الرحيم");
}
