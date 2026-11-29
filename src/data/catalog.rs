use serde::{Deserialize, Serialize};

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
