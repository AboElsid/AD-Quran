use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use eframe::egui::{ColorImage, Context, TextureHandle, TextureOptions};
use serde::{Deserialize, Serialize};
use unicode_bidi::BidiInfo;

/// Returns [isolated, final, initial, medial] presentation forms for Arabic letters.
fn arabic_forms(c: char) -> Option<[char; 4]> {
    // Letters that only connect to the right (no initial/medial) use '\0' for [2],[3].
    Some(match c {
        '\u{0621}' => ['\u{FE80}', '\0', '\0', '\0'],       // ء
        '\u{0622}' => ['\u{FE81}', '\u{FE82}', '\0', '\0'], // آ
        '\u{0623}' => ['\u{FE83}', '\u{FE84}', '\0', '\0'], // أ
        '\u{0624}' => ['\u{FE85}', '\u{FE86}', '\0', '\0'], // ؤ
        '\u{0625}' => ['\u{FE87}', '\u{FE88}', '\0', '\0'], // إ
        '\u{0626}' => ['\u{FE89}', '\u{FE8A}', '\u{FE8B}', '\u{FE8C}'], // ئ
        '\u{0627}' => ['\u{FE8D}', '\u{FE8E}', '\0', '\0'], // ا
        '\u{0628}' => ['\u{FE8F}', '\u{FE90}', '\u{FE91}', '\u{FE92}'], // ب
        '\u{0629}' => ['\u{FE93}', '\u{FE94}', '\0', '\0'], // ة
        '\u{062A}' => ['\u{FE95}', '\u{FE96}', '\u{FE97}', '\u{FE98}'], // ت
        '\u{062B}' => ['\u{FE99}', '\u{FE9A}', '\u{FE9B}', '\u{FE9C}'], // ث
        '\u{062C}' => ['\u{FE9D}', '\u{FE9E}', '\u{FE9F}', '\u{FEA0}'], // ج
        '\u{062D}' => ['\u{FEA1}', '\u{FEA2}', '\u{FEA3}', '\u{FEA4}'], // ح
        '\u{062E}' => ['\u{FEA5}', '\u{FEA6}', '\u{FEA7}', '\u{FEA8}'], // خ
        '\u{062F}' => ['\u{FEA9}', '\u{FEAA}', '\0', '\0'], // د
        '\u{0630}' => ['\u{FEAB}', '\u{FEAC}', '\0', '\0'], // ذ
        '\u{0631}' => ['\u{FEAD}', '\u{FEAE}', '\0', '\0'], // ر
        '\u{0632}' => ['\u{FEAF}', '\u{FEB0}', '\0', '\0'], // ز
        '\u{0633}' => ['\u{FEB1}', '\u{FEB2}', '\u{FEB3}', '\u{FEB4}'], // س
        '\u{0634}' => ['\u{FEB5}', '\u{FEB6}', '\u{FEB7}', '\u{FEB8}'], // ش
        '\u{0635}' => ['\u{FEB9}', '\u{FEBA}', '\u{FEBB}', '\u{FEBC}'], // ص
        '\u{0636}' => ['\u{FEBD}', '\u{FEBE}', '\u{FEBF}', '\u{FEC0}'], // ض
        '\u{0637}' => ['\u{FEC1}', '\u{FEC2}', '\u{FEC3}', '\u{FEC4}'], // ط
        '\u{0638}' => ['\u{FEC5}', '\u{FEC6}', '\u{FEC7}', '\u{FEC8}'], // ظ
        '\u{0639}' => ['\u{FEC9}', '\u{FECA}', '\u{FECB}', '\u{FECC}'], // ع
        '\u{063A}' => ['\u{FECD}', '\u{FECE}', '\u{FECF}', '\u{FED0}'], // غ
        '\u{0640}' => ['\u{0640}', '\u{0640}', '\u{0640}', '\u{0640}'], // ـ (tatweel)
        '\u{0641}' => ['\u{FED1}', '\u{FED2}', '\u{FED3}', '\u{FED4}'], // ف
        '\u{0642}' => ['\u{FED5}', '\u{FED6}', '\u{FED7}', '\u{FED8}'], // ق
        '\u{0643}' => ['\u{FED9}', '\u{FEDA}', '\u{FEDB}', '\u{FEDC}'], // ك
        '\u{0644}' => ['\u{FEDD}', '\u{FEDE}', '\u{FEDF}', '\u{FEE0}'], // ل
        '\u{0645}' => ['\u{FEE1}', '\u{FEE2}', '\u{FEE3}', '\u{FEE4}'], // م
        '\u{0646}' => ['\u{FEE5}', '\u{FEE6}', '\u{FEE7}', '\u{FEE8}'], // ن
        '\u{0647}' => ['\u{FEE9}', '\u{FEEA}', '\u{FEEB}', '\u{FEEC}'], // ه
        '\u{0648}' => ['\u{FEED}', '\u{FEEE}', '\0', '\0'], // و
        '\u{0649}' => ['\u{FEEF}', '\u{FEF0}', '\0', '\0'], // ى
        '\u{064A}' => ['\u{FEF1}', '\u{FEF2}', '\u{FEF3}', '\u{FEF4}'], // ي
        _ => return None,
    })
}

fn is_harakah(c: char) -> bool {
    matches!(c, '\u{0610}'..='\u{061A}' | '\u{064B}'..='\u{065F}' | '\u{0670}' | '\u{06D6}'..='\u{06ED}')
}

fn lam_alef_ligature(alef: char, prev_connects: bool) -> Option<char> {
    Some(match (alef, prev_connects) {
        ('\u{0622}', false) => '\u{FEF5}', // ﻵ isolated
        ('\u{0622}', true)  => '\u{FEF6}', // ﻶ final
        ('\u{0623}', false) => '\u{FEF7}', // ﻷ isolated
        ('\u{0623}', true)  => '\u{FEF8}', // ﻸ final
        ('\u{0625}', false) => '\u{FEF9}', // ﻹ isolated
        ('\u{0625}', true)  => '\u{FEFA}', // ﻺ final
        ('\u{0627}', false) => '\u{FEFB}', // ﻻ isolated
        ('\u{0627}', true)  => '\u{FEFC}', // ﻼ final
        _ => return None,
    })
}

/// Exact, zero-bug Arabic contextual reshaper with proper Lam-Alef (U+FEF5..U+FEFC) ligatures.
fn reshape_arabic(input: &str) -> String {
    let chars: Vec<char> = input.chars().filter(|&c| !is_harakah(c)).collect();
    let mut out = String::with_capacity(input.len() * 2);
    let mut i = 0;
    let mut prev_connects = false;

    while i < chars.len() {
        let c = chars[i];
        // Handle Lam + Alef/Hamza/Madda ligatures as a single Presentation Form-B glyph
        if c == '\u{0644}' && i + 1 < chars.len() {
            if let Some(lig) = lam_alef_ligature(chars[i + 1], prev_connects) {
                out.push(lig);
                prev_connects = false; // Lam-Alef never connects to the following letter
                i += 2;
                continue;
            }
        }
        if let Some(forms) = arabic_forms(c) {
            let can_connect_after = forms[2] != '\0';
            let next_connects = if can_connect_after && i + 1 < chars.len() {
                arabic_forms(chars[i + 1]).map(|nf| nf[1] != '\0').unwrap_or(false)
            } else {
                false
            };
            let shaped = match (prev_connects && forms[1] != '\0', next_connects && forms[2] != '\0') {
                (true, true) => forms[3],
                (true, false) => forms[1],
                (false, true) => forms[2],
                (false, false) => forms[0],
            };
            out.push(shaped);
            prev_connects = can_connect_after;
        } else {
            out.push(c);
            prev_connects = false;
        }
        i += 1;
    }
    out
}

/// Shapes and reorders Arabic text for proper RTL rendering in egui.
pub fn ar(input: &str) -> String {
    if !input.chars().any(|c| ('\u{0600}'..='\u{06FF}').contains(&c)) {
        return input.to_string();
    }
    let reshaped = reshape_arabic(input);
    let bidi = BidiInfo::new(&reshaped, Some(unicode_bidi::Level::rtl()));
    let mut out = String::with_capacity(reshaped.len());
    for (i, para) in bidi.paragraphs.iter().enumerate() {
        if i > 0 { out.push('\n'); }
        let line = para.range.clone();
        let (levels, runs) = bidi.visual_runs(para, line);
        for run in runs {
            if run.is_empty() {
                continue;
            }
            if levels[run.start].is_rtl() {
                for ch in reshaped[run].chars().rev() {
                    out.push(match ch {
                        '(' => ')',
                        ')' => '(',
                        '[' => ']',
                        ']' => '[',
                        '{' => '}',
                        '}' => '{',
                        '«' => '»',
                        '»' => '«',
                        '<' => '>',
                        '>' => '<',
                        _ => ch,
                    });
                }
            } else {
                out.push_str(&reshaped[run]);
            }
        }
    }
    out
}

/// Formats Arabic countable nouns properly (0, 1, 2, 3..10, 11+).
pub fn ar_count(n: usize, one: &str, two: &str, plural: &str, singular_acc: &str) -> String {
    match n {
        0 => format!("لا توجد {}", plural),
        1 => one.to_string(),
        2 => two.to_string(),
        _ => {
            let rem = n % 100;
            if (3..=10).contains(&rem) {
                format!("{} {}", n, plural)
            } else {
                format!("{} {}", n, singular_acc)
            }
        }
    }
}

pub fn cache_root() -> PathBuf {
    let dir = dirs::cache_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("AD-Quran");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

pub const SURAHS: [&str; 114] = [
    "الفاتحة","البقرة","آل عمران","النساء","المائدة","الأنعام","الأعراف","الأنفال","التوبة","يونس",
    "هود","يوسف","الرعد","إبراهيم","الحجر","النحل","الإسراء","الكهف","مريم","طه",
    "الأنبياء","الحج","المؤمنون","النور","الفرقان","الشعراء","النمل","القصص","العنكبوت","الروم",
    "لقمان","السجدة","الأحزاب","سبأ","فاطر","يس","الصافات","ص","الزمر","غافر",
    "فصلت","الشورى","الزخرف","الدخان","الجاثية","الأحقاف","محمد","الفتح","الحجرات","ق",
    "الذاريات","الطور","النجم","القمر","الرحمن","الواقعة","الحديد","المجادلة","الحشر","الممتحنة",
    "الصف","الجمعة","المنافقون","التغابن","الطلاق","التحريم","الملك","القلم","الحاقة","المعارج",
    "نوح","الجن","المزمل","المدثر","القيامة","الإنسان","المرسلات","النبأ","النازعات","عبس",
    "التكوير","الانفطار","المطففين","الانشقاق","البروج","الطارق","الأعلى","الغاشية","الفجر","البلد",
    "الشمس","الليل","الضحى","الشرح","التين","العلق","القدر","البينة","الزلزلة","العاديات",
    "القارعة","التكاثر","العصر","الهمزة","الفيل","قريش","الماعون","الكوثر","الكافرون","النصر",
    "المسد","الإخلاص","الفلق","الناس"
];

#[derive(Clone, Debug)]
pub struct Reciter {
    pub id: u32,
    pub name: &'static str,
    pub riwayah: &'static str,
    pub server: &'static str,
    pub image: &'static str,
}

impl Reciter {
    pub fn surah_url(&self, num: usize) -> String {
        format!("{}{:03}.mp3", self.server, num)
    }
}

pub const RECITERS: &[Reciter] = &[
    Reciter { id: 86, name: "ناصر القطامي", riwayah: "حفص عن عاصم - مرتل", server: "https://cdn.mp3quran.net/audio/nasser-qatami/r1/", image: "builtin:qatami" },
    Reciter { id: 102, name: "ماهر المعيقلي", riwayah: "حفص عن عاصم - المصحف المجود", server: "https://cdn.mp3quran.net/audio/maher-muaiqly/r3/", image: "builtin:maher" },
    Reciter { id: 123, name: "مشاري العفاسي", riwayah: "حفص عن عاصم - مرتل", server: "https://cdn.mp3quran.net/audio/mishary-alafasy/r2/", image: "builtin:mishary" },
    Reciter { id: 51, name: "عبدالباسط عبدالصمد", riwayah: "حفص عن عاصم - مرتل", server: "https://cdn.mp3quran.net/audio/abdulbasit-abdulsamad/r3/", image: "builtin:abdulbasit" },
    Reciter { id: 112, name: "محمد صديق المنشاوي", riwayah: "حفص عن عاصم - مرتل", server: "https://cdn.mp3quran.net/audio/muhammad-minshawi/r4/", image: "builtin:minshawi" },
    Reciter { id: 118, name: "محمود خليل الحصري", riwayah: "قالون عن نافع - مرتل", server: "https://cdn.mp3quran.net/audio/mahmoud-husary/r5/", image: "builtin:husary" },
    Reciter { id: 54, name: "عبدالرحمن السديس", riwayah: "حفص عن عاصم - مرتل", server: "https://cdn.mp3quran.net/audio/abdulrahman-sudais/r1/", image: "builtin:sudais" },
    Reciter { id: 92, name: "ياسر الدوسري", riwayah: "حفص عن عاصم - مرتل", server: "https://cdn.mp3quran.net/audio/yasser-dosari/r1/", image: "builtin:dosari" },
    Reciter { id: 30, name: "سعد الغامدي", riwayah: "حفص عن عاصم - مرتل", server: "https://cdn.mp3quran.net/audio/saad-ghamdi/r1/", image: "builtin:ghamdi" },
    Reciter { id: 31, name: "سعود الشريم", riwayah: "حفص عن عاصم - مرتل", server: "https://cdn.mp3quran.net/audio/saud-shuraim/r1/", image: "builtin:shuraim" },
    Reciter { id: 74, name: "علي الحذيفي", riwayah: "حفص عن عاصم - مرتل", server: "https://cdn.mp3quran.net/audio/ali-hudhaifi/r3/", image: "builtin:hudhaifi" },
    Reciter { id: 125, name: "مصطفى إسماعيل", riwayah: "حفص عن عاصم - المصحف المجود", server: "https://cdn.mp3quran.net/audio/mustafa-ismail/r2/", image: "builtin:ismail" },
    Reciter { id: 217, name: "بندر بليلة", riwayah: "حفص عن عاصم - مرتل", server: "https://cdn.mp3quran.net/audio/bandar-baleela/r1/", image: "builtin:baleela" },
    Reciter { id: 160, name: "عادل الكلباني", riwayah: "حفص عن عاصم - مرتل", server: "https://cdn.mp3quran.net/audio/adel-kalbani/r1/", image: "builtin:kalbani" },
    Reciter { id: 5, name: "أحمد بن علي العجمي", riwayah: "حفص عن عاصم - مرتل", server: "https://cdn.mp3quran.net/audio/ahmad-ajmi/r1/", image: "builtin:ajmi" },
    Reciter { id: 81, name: "فارس عباد", riwayah: "حفص عن عاصم - مرتل", server: "https://cdn.mp3quran.net/audio/fares-abbad/r1/", image: "builtin:abbad" },
    Reciter { id: 253, name: "إسلام صبحي", riwayah: "حفص عن عاصم - مرتل", server: "https://cdn.mp3quran.net/audio/islam-sobhi/r1/", image: "builtin:sobhi" },
    Reciter { id: 231, name: "هزاع البلوشي", riwayah: "حفص عن عاصم - مرتل", server: "https://cdn.mp3quran.net/audio/hazza-balushi/r1/", image: "builtin:balushi" },
    Reciter { id: 4, name: "أبو بكر الشاطري", riwayah: "حفص عن عاصم - مرتل", server: "https://cdn.mp3quran.net/audio/abubakr-shatri/r1/", image: "builtin:shatri" },
    Reciter { id: 76, name: "علي جابر", riwayah: "حفص عن عاصم - مرتل", server: "https://cdn.mp3quran.net/audio/ali-jaber/r1/", image: "builtin:jaber" },
];

pub const SURAH_COVER: &str = "builtin:surah-cover";

pub fn surah_cover(num: usize) -> &'static str {
    match num {
        1 | 36 => "https://thumb.wikimedia.org/wikipedia/commons/thumb/8/89/The_Ka%27ba%2C_Great_Mosque_of_Mecca%2C_Saudi_Arabia_%284%29.jpg/500px-The_Ka%27ba%2C_Great_Mosque_of_Mecca%2C_Saudi_Arabia_%284%29.jpg",
        2 => "https://thumb.wikimedia.org/wikipedia/commons/thumb/0/0c/Masjid_Nabawi_The_Prophet%27s_Mosque%2C_Madina.jpg/500px-Masjid_Nabawi_The_Prophet%27s_Mosque%2C_Madina.jpg",
        12 => "https://thumb.wikimedia.org/wikipedia/commons/thumb/4/4a/Sahara_real_color.jpg/500px-Sahara_real_color.jpg",
        17 => "https://thumb.wikimedia.org/wikipedia/commons/thumb/8/87/Jerusalem-2013-Temple_Mount-Al-Aqsa_Mosque_%28NE_exposure%29.jpg/500px-Jerusalem-2013-Temple_Mount-Al-Aqsa_Mosque_%28NE_exposure%29.jpg",
        18 => "https://thumb.wikimedia.org/wikipedia/commons/thumb/0/02/Lechuguilla_Cave_Pearlsian_Gulf.jpg/500px-Lechuguilla_Cave_Pearlsian_Gulf.jpg",
        19 => "https://thumb.wikimedia.org/wikipedia/commons/thumb/4/45/Dates005.jpg/500px-Dates005.jpg",
        52 | 56 | 95 => "https://thumb.wikimedia.org/wikipedia/commons/thumb/3/36/Mount_Sinai_from_the_southwest.jpg/500px-Mount_Sinai_from_the_southwest.jpg",
        53 | 54 | 67 | 92 => "https://thumb.wikimedia.org/wikipedia/commons/thumb/4/43/ESO-VLT-Laser-phot-33a-07.jpg/500px-ESO-VLT-Laser-phot-33a-07.jpg",
        55 | 89 | 91 => "https://thumb.wikimedia.org/wikipedia/commons/thumb/e/ea/Spring_Lake%2C_New_Jersey_Beach_at_Sunrise.jpg/500px-Spring_Lake%2C_New_Jersey_Beach_at_Sunrise.jpg",
        _ => "https://thumb.wikimedia.org/wikipedia/commons/thumb/b/b8/Edited_Great_Mosque_of_Mecca1_5-2019-ccsa4.0_%28cropped%29.jpg/500px-Edited_Great_Mosque_of_Mecca1_5-2019-ccsa4.0_%28cropped%29.jpg",
    }
}

#[derive(Clone, Debug)]
pub struct Zikr {
    pub text: &'static str,
    pub count: u8,
    pub note: &'static str,
}

pub const AZKAR_MORNING: &[Zikr] = &[
    Zikr { text: "أَصْبَحْنَا وَأَصْبَحَ الْمُلْكُ لِلَّهِ، وَالْحَمْدُ لِلَّهِ، لَا إِلَهَ إِلَّا اللَّهُ وَحْدَهُ لَا شَرِيكَ لَهُ", count: 1, note: "أذكار الصباح" },
    Zikr { text: "اللَّهُمَّ بِكَ أَصْبَحْنَا، وَبِكَ أَمْسَيْنَا، وَبِكَ نَحْيَا، وَبِكَ نَمُوتُ، وَإِلَيْكَ النُّشُورُ", count: 1, note: "أذكار الصباح" },
    Zikr { text: "سُبْحَانَ اللَّهِ وَبِحَمْدِهِ", count: 33, note: "حُطَّتْ خطاياه وإن كانت مثل زبد البحر" },
    Zikr { text: "أَسْتَغْفِرُ اللَّهَ الْعَظِيمَ وَأَتُوبُ إِلَيْهِ", count: 33, note: "الاستغفار" },
    Zikr { text: "اللَّهُمَّ صَلِّ وَسَلِّمْ عَلَى نَبِيِّنَا مُحَمَّدٍ", count: 10, note: "الصلاة على النبي ﷺ" },
    Zikr { text: "بِسْمِ اللَّهِ الَّذِي لَا يَضُرُّ مَعَ اسْمِهِ شَيْءٌ فِي الْأَرْضِ وَلَا فِي السَّمَاءِ وَهُوَ السَّمِيعُ الْعَلِيمُ", count: 3, note: "حفظ من كل سوء" },
    Zikr { text: "رَضِيتُ بِاللَّهِ رَبًّا، وَبِالْإِسْلَامِ دِينًا، وَبِمُحَمَّدٍ ﷺ نَبِيًّا", count: 3, note: "كان حقاً على الله أن يرضيه" },
    Zikr { text: "حَسْبِيَ اللَّهُ لَا إِلَهَ إِلَّا هُوَ عَلَيْهِ تَوَكَّلْتُ وَهُوَ رَبُّ الْعَرْشِ الْعَظِيمِ", count: 7, note: "كفاه الله ما أهمه" },
];

pub const AZKAR_EVENING: &[Zikr] = &[
    Zikr { text: "أَمْسَيْنَا وَأَمْسَى الْمُلْكُ لِلَّهِ، وَالْحَمْدُ لِلَّهِ، لَا إِلَهَ إِلَّا اللَّهُ وَحْدَهُ لَا شَرِيكَ لَهُ", count: 1, note: "أذكار المساء" },
    Zikr { text: "اللَّهُمَّ بِكَ أَمْسَيْنَا، وَبِكَ أَصْبَحْنَا، وَبِكَ نَحْيَا، وَبِكَ نَمُوتُ، وَإِلَيْكَ الْمَصِيرُ", count: 1, note: "أذكار المساء" },
    Zikr { text: "أَعُوذُ بِكَلِمَاتِ اللَّهِ التَّامَّاتِ مِنْ شَرِّ مَا خَلَقَ", count: 3, note: "حفظ في المساء" },
    Zikr { text: "بِسْمِ اللَّهِ الَّذِي لَا يَضُرُّ مَعَ اسْمِهِ شَيْءٌ فِي الْأَرْضِ وَلَا فِي السَّمَاءِ وَهُوَ السَّمِيعُ الْعَلِيمُ", count: 3, note: "حفظ من كل سوء" },
    Zikr { text: "اللَّهُمَّ أَنْتَ رَبِّي لَا إِلَهَ إِلَّا أَنْتَ خَلَقْتَنِي وَأَنَا عَبْدُكَ", count: 1, note: "سيد الاستغفار" },
    Zikr { text: "سُبْحَانَ اللَّهِ وَبِحَمْدِهِ، سُبْحَانَ اللَّهِ الْعَظِيمِ", count: 33, note: "كلمتان حبيبتان إلى الرحمن" },
];

#[derive(Clone, Debug)]
pub struct PodcastSeries {
    pub id: &'static str,
    pub title: &'static str,
    pub speaker: &'static str,
    pub count: usize,
    pub cover: &'static str,
}

pub const PODCASTS: &[PodcastSeries] = &[
    PodcastSeries { id: "rss:https://anchor.fm/s/fb80e14c/podcast/rss", title: "أسوياء — قصص حياة الصحابة", speaker: "مصطفى حسني", count: 87, cover: "https://is1-ssl.mzstatic.com/image/thumb/Podcasts221/v4/40/84/0a/40840a06-79f0-cba6-ed12-19b59336b346/mza_5713260771337988578.jpg/600x600bb.jpg" },
    PodcastSeries { id: "rss:https://anchor.fm/s/ef0fe82c/podcast/rss", title: "نور — السيرة النبوية", speaker: "مصطفى حسني", count: 40, cover: "https://is1-ssl.mzstatic.com/image/thumb/Podcasts122/v4/45/70/7e/45707e48-ab75-5226-5991-dd3344b77dcc/mza_16726849996190556549.jpg/600x600bb.jpg" },
    PodcastSeries { id: "rss:https://anchor.fm/s/10eee8c48/podcast/rss", title: "الحصن", speaker: "مصطفى حسني", count: 30, cover: "https://is1-ssl.mzstatic.com/image/thumb/Podcasts221/v4/d5/ec/ee/d5ecee56-81ed-6f54-1f66-519ef55a9748/mza_13016277948039698377.jpg/600x600bb.jpg" },
    PodcastSeries { id: "rss:https://anchor.fm/s/f9879e08/podcast/rss", title: "سلسلة الطريق", speaker: "مصطفى حسني", count: 96, cover: "https://is1-ssl.mzstatic.com/image/thumb/Podcasts211/v4/cf/08/8e/cf088e95-f981-3b9f-78cf-8fb9e52db87a/mza_15548057616579459930.jpg/600x600bb.jpg" },
    PodcastSeries { id: "mohammad-hassaan-155-khotab-moassera-almawso3a-alsawteyya-mp3", title: "موسوعة الدروس والخطب", speaker: "الشيخ محمد حسان", count: 156, cover: "builtin:pod_hassan" },
    PodcastSeries { id: "Qisas_Sahaba", title: "قصص الصحابة", speaker: "قصص مختارة", count: 20, cover: "builtin:pod_sahaba" },
    PodcastSeries { id: "3_20251028_202510", title: "قصص الأنبياء", speaker: "الشيخ محمد متولي الشعراوي", count: 43, cover: "builtin:pod_sharawy" },
    PodcastSeries { id: "2_20200913_20200913", title: "كأنك تراه", speaker: "د. حازم شومان", count: 29, cover: "builtin:pod_shoman" },
    PodcastSeries { id: "Fi_Dilal_Seera_RagheB_SarjanI_Al_Ahd-maKKi_uP_bY_mUSLEm", title: "في ظلال السيرة (العهد المكي)", speaker: "د. راغب السرجاني", count: 14, cover: "builtin:pod_makki" },
    PodcastSeries { id: "Fi_Dilal_Seera_RagheB_SarjanI_Al_Ahd-madani_uP_bY_mUSLEm", title: "في ظلال السيرة (العهد المدني)", speaker: "د. راغب السرجاني", count: 32, cover: "builtin:pod_madani" },
];

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Episode {
    pub name: String,
    pub url: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LikedItem {
    pub rec_id: u32,
    pub rec_name: String,
    pub server: String,
    pub num: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LikedEpisode {
    pub pod_id: String,
    pub pod_title: String,
    pub speaker: String,
    pub cover: String,
    pub ep_name: String,
    pub url: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AyahItem {
    pub number: usize,
    pub text: String,
    pub tafsir: String,
    pub en: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AyahTiming {
    pub ayah: usize,
    pub start_ms: u64,
    pub end_ms: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BackupBundle {
    pub settings: AppSettings,
    pub liked: Vec<LikedItem>,
    pub liked_eps: Vec<LikedEpisode>,
    pub progress: HashMap<String, f32>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SavedTrack {
    Surah { rec_id: u32, num: usize },
    Podcast { pod_id: String, ep_idx: usize, title: String, url: String },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LastPlayback {
    pub track: SavedTrack,
    #[serde(default)]
    pub duration_secs: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AppSettings {
    pub enhance: bool,
    pub autoplay: bool,
    #[serde(default = "default_true")]
    pub discord_rpc: bool,
    #[serde(default)]
    pub last_rec_idx: usize,
    #[serde(default = "default_surah")]
    pub last_surah: usize,
    #[serde(default)]
    pub last_playback: Option<LastPlayback>,
    #[serde(default)]
    pub mono: bool,
    #[serde(default)]
    pub eq_enabled: bool,
    #[serde(default = "default_eq")]
    pub eq_gains: [f32; 6],
    #[serde(default = "default_zoom")]
    pub zoom: f32,
    #[serde(default = "default_mushaf_size")]
    pub mushaf_size: f32,
    #[serde(default = "default_true")]
    pub show_now_panel: bool,
    #[serde(default = "default_true")]
    pub close_to_tray: bool,
    #[serde(default = "default_prayer_city")]
    pub prayer_city: String,
    #[serde(default = "default_prayer_country")]
    pub prayer_country: String,
    #[serde(default = "default_prayer_city_ar")]
    pub prayer_city_ar: String,
    #[serde(default = "default_prayer_method")]
    pub prayer_method: u8,
    #[serde(default)]
    pub prayer_coordinates: Option<crate::prayer::Coordinates>,
    #[serde(default)]
    pub prayer_taskbar: bool,
    #[serde(default)]
    pub prayer_taskbar_offset: u16,
    #[serde(default = "default_true")]
    pub prayer_adhan_alert: bool,
    #[serde(default)]
    pub prayer_adhan_audio: bool,
}

fn default_true() -> bool { true }
fn default_surah() -> usize { 18 }
fn default_eq() -> [f32; 6] { [0.0; 6] }
fn default_zoom() -> f32 { 1.0 }
fn default_mushaf_size() -> f32 { 32.0 }
fn default_prayer_city() -> String { "Cairo".into() }
fn default_prayer_country() -> String { "Egypt".into() }
fn default_prayer_city_ar() -> String { "القاهرة، مصر".into() }
fn default_prayer_method() -> u8 { 5 }

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            enhance: false,
            autoplay: true,
            discord_rpc: true,
            last_rec_idx: 0,
            last_surah: 18,
            last_playback: None,
            mono: false,
            eq_enabled: false,
            eq_gains: [0.0; 6],
            zoom: 1.0,
            mushaf_size: 32.0,
            show_now_panel: true,
            close_to_tray: true,
            prayer_city: default_prayer_city(),
            prayer_country: default_prayer_country(),
            prayer_city_ar: default_prayer_city_ar(),
            prayer_method: default_prayer_method(),
            prayer_coordinates: None,
            prayer_taskbar: false,
            prayer_taskbar_offset: 0,
            prayer_adhan_alert: true,
            prayer_adhan_audio: false,
        }
    }
}

pub fn dir_size_bytes(dir: &std::path::Path) -> u64 {
    let Ok(rd) = std::fs::read_dir(dir) else { return 0; };
    let mut total = 0u64;
    for entry in rd.flatten() {
        let p = entry.path();
        if p.is_dir() {
            total += dir_size_bytes(&p);
        } else if let Ok(m) = entry.metadata() {
            total += m.len();
        }
    }
    total
}

pub fn format_size_mb(bytes: u64) -> String {
    if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
    }
}

pub fn offline_audio_bytes() -> u64 {
    dir_size_bytes(&cache_root().join("audio_cache"))
}

pub fn clear_offline_audio() {
    let dir = cache_root().join("audio_cache");
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::create_dir_all(&dir);
}

pub fn temp_cache_bytes() -> u64 {
    let r = cache_root();
    dir_size_bytes(&r.join("img_cache"))
        + dir_size_bytes(&r.join("podcasts"))
        + dir_size_bytes(&r.join("surah_data"))
        + dir_size_bytes(&r.join("ayat_timing"))
}

pub fn load_settings() -> AppSettings {
    let p = cache_root().join("settings.json");
    std::fs::read_to_string(p).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}
pub fn save_settings(s: &AppSettings) {
    let p = cache_root().join("settings.json");
    if let Ok(j) = serde_json::to_string_pretty(s) { let _ = std::fs::write(p, j); }
}

pub fn load_liked() -> Vec<LikedItem> {
    let p = cache_root().join("liked.json");
    std::fs::read_to_string(p).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}
pub fn save_liked(items: &[LikedItem]) {
    let p = cache_root().join("liked.json");
    if let Ok(j) = serde_json::to_string_pretty(items) { let _ = std::fs::write(p, j); }
}

pub fn load_liked_episodes() -> Vec<LikedEpisode> {
    let p = cache_root().join("liked_episodes.json");
    std::fs::read_to_string(p).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}
pub fn save_liked_episodes(items: &[LikedEpisode]) {
    let p = cache_root().join("liked_episodes.json");
    if let Ok(j) = serde_json::to_string_pretty(items) { let _ = std::fs::write(p, j); }
}

pub fn load_progress() -> HashMap<String, f32> {
    let p = cache_root().join("progress.json");
    std::fs::read_to_string(p).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}
pub fn save_progress(map: &HashMap<String, f32>) {
    let p = cache_root().join("progress.json");
    if let Ok(j) = serde_json::to_string_pretty(map) { let _ = std::fs::write(p, j); }
}

pub fn backup_file_path() -> PathBuf {
    dirs::desktop_dir()
        .or_else(dirs::document_dir)
        .unwrap_or_else(cache_root)
        .join("AD-Quran-Backup.json")
}

pub fn export_backup(bundle: &BackupBundle) -> Result<PathBuf, String> {
    let path = backup_file_path();
    let json = serde_json::to_string_pretty(bundle).map_err(|e| e.to_string())?;
    std::fs::write(&path, json).map_err(|e| e.to_string())?;
    Ok(path)
}

pub fn import_backup() -> Result<(BackupBundle, PathBuf), String> {
    let path = backup_file_path();
    let s = std::fs::read_to_string(&path).map_err(|_| "لم يتم العثور على ملف AD-Quran-Backup.json على سطح المكتب".to_string())?;
    let b: BackupBundle = serde_json::from_str(&s).map_err(|_| "صيغة ملف النسخة الاحتياطية غير صالحة".to_string())?;
    Ok((b, path))
}

fn is_quran_pause_mark(c: char) -> bool {
    matches!(c, '\u{06D6}'..='\u{06DC}' | '\u{06DF}'..='\u{06E8}' | '\u{06EA}'..='\u{06ED}')
}

/// Normalizes whitespace, glues Quranic pause/waqf marks directly to their preceding word,
/// and strips leading Basmalah (both plain & Uthmani) from Ayah 1 (except Surah 1 & 9).
pub fn clean_ayah_text(surah_num: usize, ayah_num: usize, raw: &str) -> String {
    let mut words: Vec<&str> = raw.trim_start_matches('\u{feff}').split_whitespace().collect();
    if ayah_num == 1 && surah_num != 1 && surah_num != 9 && words.len() > 4 {
        let norm = |w: &str| -> String {
            w.chars()
                .filter(|&c| !is_harakah(c))
                .map(|c| if c == '\u{0671}' { 'ا' } else { c }) // ٱ -> ا
                .collect()
        };
        if norm(words[0]) == "بسم"
            && norm(words[1]) == "الله"
            && norm(words[2]) == "الرحمن"
            && norm(words[3]) == "الرحيم"
        {
            words.drain(0..4);
        }
    }
    let mut out = String::with_capacity(raw.len());
    for w in words {
        let only_marks = w.chars().all(is_quran_pause_mark);
        if only_marks && !out.is_empty() {
            // Glue pause mark directly onto the preceding word (no space before it)
            out.push_str(w);
        } else {
            if !out.is_empty() {
                out.push(' ');
            }
            out.push_str(w);
        }
    }
    out
}

/// Fetches verified Uthmani Quran text (with full Tashkeel) + Tafsir Muyassar + Sahih International English.
pub fn fetch_surah_ayahs(num: usize) -> Vec<AyahItem> {
    let dir = cache_root().join("surah_data");
    let _ = std::fs::create_dir_all(&dir);
    let cache_file = dir.join(format!("uthmani_{:03}.json", num));
    if let Ok(s) = std::fs::read_to_string(&cache_file) {
        if let Ok(mut v) = serde_json::from_str::<Vec<AyahItem>>(&s) {
            if !v.is_empty() {
                for item in &mut v {
                    item.text = clean_ayah_text(num, item.number, &item.text);
                }
                return v;
            }
        }
    }
    let url = format!("https://api.alquran.cloud/v1/surah/{}/editions/quran-uthmani,ar.muyassar,en.sahih", num);
    let Ok(resp) = ureq::get(&url).set("User-Agent", "AD-Quran/2.0").call() else { return Vec::new(); };
    let Ok(val) = resp.into_json::<serde_json::Value>() else { return Vec::new(); };
    let Some(editions) = val.get("data").and_then(|d| d.as_array()) else { return Vec::new(); };
    if editions.len() < 3 {
        return Vec::new();
    }
    let Some(ar_list) = editions[0].get("ayahs").and_then(|a| a.as_array()) else { return Vec::new(); };
    let tafsir_list = editions[1].get("ayahs").and_then(|a| a.as_array());
    let en_list = editions[2].get("ayahs").and_then(|a| a.as_array());

    let mut out = Vec::with_capacity(ar_list.len());
    for (i, a) in ar_list.iter().enumerate() {
        let number = a.get("numberInSurah").and_then(|n| n.as_u64()).unwrap_or((i + 1) as u64) as usize;
        let raw_text = a.get("text").and_then(|t| t.as_str()).unwrap_or("");
        let text = clean_ayah_text(num, number, raw_text);
        let tafsir = tafsir_list
            .and_then(|l| l.get(i))
            .and_then(|x| x.get("text"))
            .and_then(|t| t.as_str())
            .unwrap_or("")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let en = en_list
            .and_then(|l| l.get(i))
            .and_then(|x| x.get("text"))
            .and_then(|t| t.as_str())
            .unwrap_or("")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        out.push(AyahItem { number, text, tafsir, en });
    }
    if !out.is_empty() {
        if let Ok(j) = serde_json::to_string(&out) {
            let _ = std::fs::write(&cache_file, j);
        }
    }
    out
}

/// Fetches millisecond-accurate Ayah timings from mp3quran.net (cached locally).
pub fn fetch_ayat_timing(rec_id: u32, num: usize) -> Vec<AyahTiming> {
    let dir = cache_root().join("ayat_timing");
    let _ = std::fs::create_dir_all(&dir);
    let cache_file = dir.join(format!("{}_{:03}.json", rec_id, num));
    if let Ok(s) = std::fs::read_to_string(&cache_file) {
        if let Ok(v) = serde_json::from_str::<Vec<AyahTiming>>(&s) {
            return v;
        }
    }
    let url = format!("https://mp3quran.net/api/v3/ayat_timing?surah={}&read={}", num, rec_id);
    let Ok(resp) = ureq::get(&url).set("User-Agent", "AD-Quran/2.0").call() else { return Vec::new(); };
    let Ok(val) = resp.into_json::<serde_json::Value>() else { return Vec::new(); };
    let mut out = Vec::new();
    if let Some(arr) = val.as_array() {
        for item in arr {
            let ayah = item.get("ayah").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
            let start_ms = item.get("start_time").and_then(|v| v.as_u64()).unwrap_or(0);
            let end_ms = item.get("end_time").and_then(|v| v.as_u64()).unwrap_or(0);
            if ayah > 0 && end_ms > start_ms {
                out.push(AyahTiming { ayah, start_ms, end_ms });
            }
        }
    }
    if let Ok(j) = serde_json::to_string(&out) {
        let _ = std::fs::write(&cache_file, j);
    }
    out
}

pub fn fetch_podcast_episodes(series_id: &str) -> Vec<Episode> {
    let pod_dir = cache_root().join("podcasts");
    let _ = std::fs::create_dir_all(&pod_dir);
    let safe_id: String = series_id.chars().map(|c| if c.is_alphanumeric() { c } else { '_' }).collect();
    let cache_file = pod_dir.join(format!("{}.json", safe_id));
    if let Ok(s) = std::fs::read_to_string(&cache_file) {
        if let Ok(eps) = serde_json::from_str::<Vec<Episode>>(&s) {
            if !eps.is_empty() { return eps; }
        }
    }
    let mut eps = Vec::new();
    if let Some(rss_url) = series_id.strip_prefix("rss:") {
        if let Ok(r) = ureq::get(rss_url).set("User-Agent", "AD-Quran/2.0").call() {
            if let Ok(xml) = r.into_string() {
                for item in xml.split("<item>").skip(1) {
                    let title = item.split("<title>").nth(1)
                        .and_then(|s| s.split("</title>").next())
                        .map(|s| s.trim().trim_start_matches("<![CDATA[").trim_end_matches("]]>").trim().to_string())
                        .unwrap_or_default();
                    let url = item.split("<enclosure").nth(1)
                        .and_then(|s| s.split("url=\"").nth(1))
                        .and_then(|s| s.split('"').next())
                        .map(|s| s.replace("&amp;", "&"))
                        .unwrap_or_default();
                    if !title.is_empty() && !url.is_empty() {
                        eps.push(Episode { name: title, url });
                    }
                }
                eps.reverse(); // Oldest to newest (Episode 1 first!)
            }
        }
        if let Ok(j) = serde_json::to_string(&eps) { let _ = std::fs::write(cache_file, j); }
        return eps;
    }
    let url = format!("https://archive.org/metadata/{}/files", series_id);
    let resp = ureq::get(&url).set("User-Agent", "AD-Quran/2.0").call();
    let Ok(r) = resp else { return Vec::new(); };
    let Ok(val) = r.into_json::<serde_json::Value>() else { return Vec::new(); };
    if let Some(arr) = val.get("result").and_then(|v| v.as_array()) {
        for f in arr {
            if let Some(name) = f.get("name").and_then(|n| n.as_str()) {
                if name.to_lowercase().ends_with(".mp3") {
                    let title = f.get("title").and_then(|t| t.as_str())
                        .map(|s| s.to_string())
                        .unwrap_or_else(|| name.trim_end_matches(".mp3").replace(['_', '-'], " "));
                    let encoded = name.replace(' ', "%20");
                    eps.push(Episode {
                        name: title,
                        url: format!("https://archive.org/download/{}/{}", series_id, encoded),
                    });
                }
            }
        }
    }
    if let Ok(j) = serde_json::to_string(&eps) { let _ = std::fs::write(cache_file, j); }
    eps
}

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
        "surah-cover" => include_bytes!("ui/surah-cover.png"),
        "qatami" => include_bytes!("ui/portraits/qatami.jpg"),
        "maher" => include_bytes!("ui/portraits/maher.jpg"),
        "mishary" => include_bytes!("ui/portraits/mishary.jpg"),
        "abdulbasit" => include_bytes!("ui/portraits/abdulbasit.jpg"),
        "minshawi" => include_bytes!("ui/portraits/minshawi.jpg"),
        "husary" => include_bytes!("ui/portraits/husary.jpg"),
        "sudais" => include_bytes!("ui/portraits/sudais.jpg"),
        "dosari" => include_bytes!("ui/portraits/dosari.jpg"),
        "ghamdi" => include_bytes!("ui/portraits/ghamdi.jpg"),
        "shuraim" => include_bytes!("ui/portraits/shuraim.jpg"),
        "hudhaifi" => include_bytes!("ui/portraits/hudhaifi.jpg"),
        "ismail" => include_bytes!("ui/portraits/ismail.jpg"),
        "baleela" => include_bytes!("ui/portraits/baleela.jpg"),
        "kalbani" => include_bytes!("ui/portraits/kalbani.jpg"),
        "ajmi" => include_bytes!("ui/portraits/ajmi.jpg"),
        "abbad" => include_bytes!("ui/portraits/abbad.jpg"),
        "sobhi" => include_bytes!("ui/portraits/sobhi.jpg"),
        "balushi" => include_bytes!("ui/portraits/balushi.jpg"),
        "shatri" => include_bytes!("ui/portraits/shatri.jpg"),
        "jaber" => include_bytes!("ui/portraits/jaber.jpg"),
        "sharawy" => include_bytes!("ui/portraits/sharawy.jpg"),
        "pod_hassan" => include_bytes!("ui/portraits/pod_hassan.jpg"),
        "pod_sahaba" => include_bytes!("ui/portraits/pod_sahaba.jpg"),
        "pod_sharawy" => include_bytes!("ui/portraits/pod_sharawy.jpg"),
        "pod_shoman" => include_bytes!("ui/portraits/pod_shoman.jpg"),
        "pod_makki" => include_bytes!("ui/portraits/pod_makki.jpg"),
        "pod_madani" => include_bytes!("ui/portraits/pod_madani.jpg"),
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

#[cfg(test)]
mod tests {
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
}
