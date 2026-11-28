use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use eframe::egui::{ColorImage, Context, TextureHandle, TextureOptions};
use serde::{Deserialize, Serialize};
use unicode_bidi::BidiInfo;

/// Shapes and reorders Arabic text for proper RTL rendering in egui.
pub fn ar(input: &str) -> String {
    if !input.chars().any(|c| ('\u{0600}'..='\u{06FF}').contains(&c)) {
        return input.to_string();
    }
    let reshaped = arabic_reshaper::arabic_reshape(input);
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
    Reciter { id: 86, name: "ناصر القطامي", riwayah: "حفص عن عاصم - مرتل", server: "https://cdn.mp3quran.net/audio/nasser-qatami/r1/", image: "https://thumb.wikimedia.org/wikipedia/commons/thumb/c/ca/%D8%B5%D9%88%D8%B1%D8%A9_%D8%B4%D8%AE%D8%B5%D9%8A%D8%A9_%D8%A7%D9%84%D8%B4%D9%8A%D8%AE_%D9%86%D8%A7%D8%B5%D8%B1_%D8%A7%D9%84%D9%82%D8%B7%D8%A7%D9%85%D9%8A.jpg/500px-%D8%B5%D9%88%D8%B1%D8%A9_%D8%B4%D8%AE%D8%B5%D9%8A%D8%A9_%D8%A7%D9%84%D8%B4%D9%8A%D8%AE_%D9%86%D8%A7%D8%B5%D8%B1_%D8%A7%D9%84%D9%82%D8%B7%D8%A7%D9%85%D9%8A.jpg" },
    Reciter { id: 102, name: "ماهر المعيقلي", riwayah: "حفص عن عاصم - المصحف المجود", server: "https://cdn.mp3quran.net/audio/maher-muaiqly/r3/", image: "https://upload.wikimedia.org/wikipedia/commons/9/90/Maher_Al_Mueaqly.png" },
    Reciter { id: 123, name: "مشاري العفاسي", riwayah: "حفص عن عاصم - مرتل", server: "https://cdn.mp3quran.net/audio/mishary-alafasy/r2/", image: "https://upload.wikimedia.org/wikipedia/commons/2/24/%D0%9C%D0%B8%D1%88%D0%B0%D1%80%D0%B8_%D0%A0%D0%B0%D1%88%D0%B8%D0%B4.jpg" },
    Reciter { id: 51, name: "عبدالباسط عبدالصمد", riwayah: "حفص عن عاصم - مرتل", server: "https://cdn.mp3quran.net/audio/abdulbasit-abdulsamad/r3/", image: "https://thumb.wikimedia.org/wikipedia/commons/thumb/b/b9/Abdul_Basit_Abd_us-Samad_in_South_Africa_in_1966_%283%29_%28cropped%29.jpg/500px-Abdul_Basit_Abd_us-Samad_in_South_Africa_in_1966_%283%29_%28cropped%29.jpg" },
    Reciter { id: 112, name: "محمد صديق المنشاوي", riwayah: "حفص عن عاصم - مرتل", server: "https://cdn.mp3quran.net/audio/muhammad-minshawi/r4/", image: "https://upload.wikimedia.org/wikipedia/commons/e/ee/Elminshwey.jpg" },
    Reciter { id: 118, name: "محمود خليل الحصري", riwayah: "قالون عن نافع - مرتل", server: "https://cdn.mp3quran.net/audio/mahmoud-husary/r5/", image: "https://upload.wikimedia.org/wikipedia/commons/7/70/Hussary.jpg" },
    Reciter { id: 54, name: "عبدالرحمن السديس", riwayah: "حفص عن عاصم - مرتل", server: "https://cdn.mp3quran.net/audio/abdulrahman-sudais/r1/", image: "https://thumb.wikimedia.org/wikipedia/commons/thumb/1/18/Abdul-Rahman_Al-Sudais_%28Cropped%2C_2011%29.jpg/500px-Abdul-Rahman_Al-Sudais_%28Cropped%2C_2011%29.jpg" },
    Reciter { id: 92, name: "ياسر الدوسري", riwayah: "حفص عن عاصم - مرتل", server: "https://cdn.mp3quran.net/audio/yasser-dosari/r1/", image: "https://thumb.wikimedia.org/wikipedia/commons/thumb/8/8b/Yasser_Al-Dosari_%28cropped%29.jpg/500px-Yasser_Al-Dosari_%28cropped%29.jpg" },
    Reciter { id: 30, name: "سعد الغامدي", riwayah: "حفص عن عاصم - مرتل", server: "https://cdn.mp3quran.net/audio/saad-ghamdi/r1/", image: "https://thumb.wikimedia.org/wikipedia/commons/thumb/4/43/Saad_al_Ghamdi.jpg/500px-Saad_al_Ghamdi.jpg" },
    Reciter { id: 31, name: "سعود الشريم", riwayah: "حفص عن عاصم - مرتل", server: "https://cdn.mp3quran.net/audio/saud-shuraim/r1/", image: "https://upload.wikimedia.org/wikipedia/commons/5/5d/Saud_Shuraim_doing_the_Khutbah.png" },
    Reciter { id: 74, name: "علي الحذيفي", riwayah: "حفص عن عاصم - مرتل", server: "https://cdn.mp3quran.net/audio/ali-hudhaifi/r3/", image: "https://upload.wikimedia.org/wikipedia/commons/d/d7/Huthaify.jpg" },
    Reciter { id: 125, name: "مصطفى إسماعيل", riwayah: "حفص عن عاصم - المصحف المجود", server: "https://cdn.mp3quran.net/audio/mustafa-ismail/r2/", image: "https://upload.wikimedia.org/wikipedia/commons/5/55/Mostafa_Ismaeel.jpg" },
    Reciter { id: 217, name: "بندر بليلة", riwayah: "حفص عن عاصم - مرتل", server: "https://cdn.mp3quran.net/audio/bandar-baleela/r1/", image: "https://thumb.wikimedia.org/wikipedia/commons/thumb/8/87/Bandar_Baleela.jpg/500px-Bandar_Baleela.jpg" },
    Reciter { id: 160, name: "عادل الكلباني", riwayah: "حفص عن عاصم - مرتل", server: "https://cdn.mp3quran.net/audio/adel-kalbani/r1/", image: "https://thumb.wikimedia.org/wikipedia/commons/thumb/8/82/Kalbani.jpg/500px-Kalbani.jpg" },
    Reciter { id: 5, name: "أحمد بن علي العجمي", riwayah: "حفص عن عاصم - مرتل", server: "https://cdn.mp3quran.net/audio/ahmad-ajmi/r1/", image: "" },
    Reciter { id: 81, name: "فارس عباد", riwayah: "حفص عن عاصم - مرتل", server: "https://cdn.mp3quran.net/audio/fares-abbad/r1/", image: "" },
    Reciter { id: 253, name: "إسلام صبحي", riwayah: "حفص عن عاصم - مرتل", server: "https://cdn.mp3quran.net/audio/islam-sobhi/r1/", image: "" },
    Reciter { id: 231, name: "هزاع البلوشي", riwayah: "حفص عن عاصم - مرتل", server: "https://cdn.mp3quran.net/audio/hazza-balushi/r1/", image: "" },
    Reciter { id: 4, name: "أبو بكر الشاطري", riwayah: "حفص عن عاصم - مرتل", server: "https://cdn.mp3quran.net/audio/abubakr-shatri/r1/", image: "" },
    Reciter { id: 76, name: "علي جابر", riwayah: "حفص عن عاصم - مرتل", server: "https://cdn.mp3quran.net/audio/ali-jaber/r1/", image: "" },
];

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
    PodcastSeries { id: "mohammad-hassaan-155-khotab-moassera-almawso3a-alsawteyya-mp3", title: "موسوعة الدروس والخطب", speaker: "الشيخ محمد حسان", count: 156, cover: "https://thumb.wikimedia.org/wikipedia/commons/thumb/6/69/Al_Azhar_Mosque.jpg/500px-Al_Azhar_Mosque.jpg" },
    PodcastSeries { id: "Qisas_Sahaba", title: "قصص الصحابة", speaker: "قصص مختارة", count: 20, cover: "https://thumb.wikimedia.org/wikipedia/commons/thumb/0/0c/Masjid_Nabawi_The_Prophet%27s_Mosque%2C_Madina.jpg/500px-Masjid_Nabawi_The_Prophet%27s_Mosque%2C_Madina.jpg" },
    PodcastSeries { id: "3_20251028_202510", title: "قصص الأنبياء", speaker: "الشيخ محمد متولي الشعراوي", count: 43, cover: "https://upload.wikimedia.org/wikipedia/commons/d/da/Sheik_Sharawy.jpg" },
    PodcastSeries { id: "2_20200913_20200913", title: "كأنك تراه", speaker: "د. حازم شومان", count: 29, cover: "https://thumb.wikimedia.org/wikipedia/commons/thumb/8/89/The_Ka%27ba%2C_Great_Mosque_of_Mecca%2C_Saudi_Arabia_%284%29.jpg/500px-The_Ka%27ba%2C_Great_Mosque_of_Mecca%2C_Saudi_Arabia_%284%29.jpg" },
    PodcastSeries { id: "Fi_Dilal_Seera_RagheB_SarjanI_Al_Ahd-maKKi_uP_bY_mUSLEm", title: "في ظلال السيرة (العهد المكي)", speaker: "د. راغب السرجاني", count: 14, cover: "https://thumb.wikimedia.org/wikipedia/commons/thumb/b/b8/Edited_Great_Mosque_of_Mecca1_5-2019-ccsa4.0_%28cropped%29.jpg/500px-Edited_Great_Mosque_of_Mecca1_5-2019-ccsa4.0_%28cropped%29.jpg" },
    PodcastSeries { id: "Fi_Dilal_Seera_RagheB_SarjanI_Al_Ahd-madani_uP_bY_mUSLEm", title: "في ظلال السيرة (العهد المدني)", speaker: "د. راغب السرجاني", count: 32, cover: "https://thumb.wikimedia.org/wikipedia/commons/thumb/8/87/Jerusalem-2013-Temple_Mount-Al-Aqsa_Mosque_%28NE_exposure%29.jpg/500px-Jerusalem-2013-Temple_Mount-Al-Aqsa_Mosque_%28NE_exposure%29.jpg" },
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
}

fn default_true() -> bool { true }
fn default_surah() -> usize { 18 }

impl Default for AppSettings {
    fn default() -> Self { Self { enhance: false, autoplay: true, discord_rpc: true, last_rec_idx: 0, last_surah: 18 } }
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

/// Fetches verified Quran text + Tafsir Muyassar + Sahih International English (cached locally).
pub fn fetch_surah_ayahs(num: usize) -> Vec<AyahItem> {
    let dir = cache_root().join("surah_data");
    let _ = std::fs::create_dir_all(&dir);
    let cache_file = dir.join(format!("{:03}.json", num));
    if let Ok(s) = std::fs::read_to_string(&cache_file) {
        if let Ok(v) = serde_json::from_str::<Vec<AyahItem>>(&s) {
            if !v.is_empty() {
                return v;
            }
        }
    }
    let url = format!("https://api.alquran.cloud/v1/surah/{}/editions/quran-simple-clean,ar.muyassar,en.sahih", num);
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
        let text = a
            .get("text")
            .and_then(|t| t.as_str())
            .unwrap_or("")
            .trim_start_matches('\u{feff}')
            .trim()
            .to_string();
        let tafsir = tafsir_list
            .and_then(|l| l.get(i))
            .and_then(|x| x.get("text"))
            .and_then(|t| t.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        let en = en_list
            .and_then(|l| l.get(i))
            .and_then(|x| x.get("text"))
            .and_then(|t| t.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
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

    pub fn get(&mut self, ctx: &Context, url: &str) -> Option<&TextureHandle> {
        if url.is_empty() { return None; }
        if self.textures.contains_key(url) {
            return self.textures.get(url);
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
            let tex = ctx.load_texture(url, cimg, TextureOptions::LINEAR);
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
    use super::ar;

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
}
