<p align="center">
  <img src="quran-logo.svg" width="92" alt="AD Quran logo">
</p>

<h1 align="center">AD Quran · القرآن</h1>

<p align="center">
  <strong>Listen, read, reflect, and keep up with your daily wird — all in one native Windows app.</strong><br>
  <span dir="rtl">استمع للقرآن، اقرأ وردك، تدبّر التفسير، وتابع الأذكار ومواقيت الصلاة من مكان واحد.</span>
</p>

<p align="center">
  <a href="https://github.com/AboElsid/AD-Quran/releases/latest">
    <img src="https://img.shields.io/github/v/release/AboElsid/AD-Quran?style=for-the-badge&color=b91c1c&label=Latest%20Release" alt="Latest Release">
  </a>
  <img src="https://img.shields.io/badge/Platform-Windows%20x64-1f2937?style=for-the-badge&logo=windows" alt="Windows x64">
  <img src="https://img.shields.io/badge/Built%20With-Rust%20%2B%20egui-dea584?style=for-the-badge&logo=rust" alt="Built with Rust">
  <img src="https://img.shields.io/badge/Privacy-0%25%20Tracking%20%C2%B7%20Ad--Free-15803d?style=for-the-badge" alt="Zero Tracking">
  <a href="https://discord.gg/QJC8KWZ6F6">
    <img src="https://img.shields.io/badge/Community-Discord-5865F2?style=for-the-badge&logo=discord&logoColor=white" alt="Discord">
  </a>
</p>

<p align="center">
  <a href="https://github.com/AboElsid/AD-Quran/releases/latest"><strong>⬇️ Download for Windows</strong></a> ·
  <a href="#-العربية" lang="ar">العربية</a> ·
  <a href="#-english">English</a> ·
  <a href="#-privacy-transparency--attribution">Privacy &amp; Sources</a> ·
  <a href="#-build-from-source">Build from Source</a> ·
  <a href="https://github.com/AboElsid/AD-Quran/issues">Feedback</a>
</p>

<p align="center">
  <img src="docs/screenshots/home.jpg" alt="AD Quran home screen with featured recitation, daily reading progress, and the audio player" width="920">
</p>

---

## 🌙 العربية

<div dir="rtl" lang="ar">

**AD Quran** هو تطبيق سطح مكتب لنظام ويندوز بواجهة عربية أصلية (من اليمين لليسار)، مبني بالكامل بلغة **Rust** وواجهة **egui** — سريع، خفيف، بدون إعلانات، بدون تتبّع، ولا يحتاج إلى WebView2 أو متصفح خفي.

### ⬇️ التحميل والتثبيت

- نزّل **ملف التثبيت (`AD-Quran-Setup-*.exe`)** أو **النسخة المحمولة (`AD-Quran-Portable-*.zip`)** من [صفحة أحدث إصدار](https://github.com/AboElsid/AD-Quran/releases/latest).
- يمكنك التحقق من سلامة الملفات ومطابقتها باستخدام ملف `SHA256SUMS.txt` المرفق مع كل إصدار.

### ✨ أبرز المميزات

| القسم | التفاصيل |
| --- | --- |
| **التلاوات والتحميلات** | استمع إلى ١١٤ سورة بصوت ٢٠ قارئًا. التلاوات المفضلة تُحفظ للاستماع بدون إنترنت، مع مدير تحميلات مستقل للتلاوات والحلقات. |
| **المصحف والختمة** | اقرأ المصحف بالرسم العثماني (بخط Amiri Quran)، وحدد أي آية لحفظ موضعك. ضع خطة ختمة يومية، ولو فاتك يوم يعيد البرنامج توزيع المتبقي تلقائياً، مع إمكانية تسجيل قراءتك من مصحف ورقي. |
| **التفسير والترجمة المتزامنة** | عرض الآيات مع **التفسير الميسّر** والترجمة الإنجليزية متزامنة مع التلاوة، مع إمكانية الضغط على أي آية للانتقال إليها مباشرة في الصوت. |
| **البودكاست والسيرة** | استمع أو نزّل حلقات الدروس، قصص الصحابة، والسيرة النبوية (مصطفى حسني، محمد حسان، الشعراوي، حازم شومان، راغب السرجاني). |
| **الأذكار اليومية** | أذكار الصباح والمساء وبعد الصلاة وقبل النوم وأذكار يومية، مع عدّاد تكرار يحفظ تقدمك وسلسلة التزام يومية (Streak). |
| **مواقيت الصلاة** | اختر مدينتك يدوياً أو استخدم موقع ويندوز، مع عرض الصلاة القادمة بجوار الساعة في شريط المهام وتنبيهات قابلة للتخصيص. |
| **مشغّل ذكي وبحث عربي** | بحث ذكي يراعي اختلافات الهمزات والأرقام بالعربي، مؤقت نوم، تحكم في سرعة التشغيل، تحسين اختياري للصوت، وتكامل اختياري مع Discord Rich Presence. |

### 🛡️ الخصوصية والشفافية ومصادر المحتوى

- **صفر تتبّع وإعلانات:** التطبيق لا يجمع أي بيانات استخدام أو تحليلات، وكل إعداداتك ومفضلتك وتقدمك محفوظة محلياً فقط داخل `%LOCALAPPDATA%\AD-Quran`.
- **الموقع الجغرافي اختياري:** لا يُستخدم موقع ويندوز إلا إذا فعّلته بنفسك، ويمكنك اختيار المدينة يدوياً في أي وقت.
- **تحديثات بشفافية:** يتحقق التطبيق من GitHub Releases فقط، ولا يحمّل أو يثبّت أي تحديث إلا بعد موافقتك.

| الخدمة (HTTPS فقط) | الغرض والمصدر |
| --- | --- |
| `quranenc.com` | التفسير الميسّر وترجمة معاني القرآن الكريم — **[موسوعة القرآن الكريم (QuranEnc)](https://quranenc.com/)** · **[IslamHouse.com](https://islamhouse.com/)** |
| `api.alquran.cloud` | نص المصحف العثماني (ومصدر احتياطي للتفسير والترجمة) |
| `mp3quran.net` · `cdn.mp3quran.net` | بث التلاوات الصوتية وتوقيتات الآيات المتزامنة |
| `api.aladhan.com` · `cdn.aladhan.com` | مواقيت الصلاة والتاريخ الهجري وصوت الأذان |
| `archive.org` · `anchor.fm` | بث وتحميل حلقات البودكاست والسيرة النبوية |
| `api.github.com` | التحقق من توفر إصدار رسمي جديد على GitHub فقط |

</div>

---

## 🌍 English

**AD Quran** is an ad-free, native Windows desktop application built with **Rust**, `egui`/`eframe`, and `rodio` — with zero WebView2 dependency and full right-to-left Arabic typography. The audio player stays pinned at the bottom as you move seamlessly between the Mushaf, reciters, podcasts, azkar, and prayer times.

### ✨ Features at a Glance

| Feature | What's Included |
| --- | --- |
| **Quran Recitations** | Stream all 114 surahs across 20 reciters. Favorite recitations cache automatically for offline listening, alongside a dedicated download manager with retry controls. |
| **Mushaf & Khatma Planner** | Read Uthmani script rendered with HarfBuzz + Amiri Quran, click any ayah to save your reading position, set a khatma goal that auto-redistributes missed days, and log external reading. |
| **Synced Tafsir & Translation** | Follow along with live ayah-synced **Tafsir Muyassar** and **Saheeh International** English translation powered by **QuranEnc.com (IslamHouse.com)**, and click any verse to seek audio. |
| **Podcasts & Seerah** | Stream or download Islamic lessons, stories of the Sahaba, and Seerah series via direct MP3 and RSS feeds. |
| **Daily Azkar** | Morning, evening, post-prayer, bedtime, and daily collections with persistent repetition counters and daily streak tracking. |
| **Prayer Times & Taskbar Widget** | Choose a city or optional Windows location, view the next prayer beside the taskbar clock, cache schedules offline, and enable per-prayer notifications. |

### 📸 A Closer Look

| Mushaf Reader | Daily Azkar |
| :---: | :---: |
| ![Mushaf reader highlighting the saved ayah](docs/screenshots/mushaf.jpg) | ![Morning azkar with an index, Arabic text, and a repetition counter](docs/screenshots/azkar.jpg) |

### ⌨️ Playback Controls & Shortcuts

Includes a sleep timer, `1x` / `1.25x` / `1.5x` playback speed, real-time voice enhancement (adaptive noise reduction, vocal EQ, gentle leveling), and optional **Discord Rich Presence**.

| Shortcut | Action |
| :---: | --- |
| `Space` | Play / Pause |
| `←` / `→` | Seek backward / forward 5 seconds |
| `↑` / `↓` | Volume up / down |
| `M` | Mute / Unmute |

---

## 🔒 Privacy, Transparency & Attribution

- **Local-First Storage:** Settings, favorites, reading & azkar progress, and cached media are stored strictly on your device under `%LOCALAPPDATA%\AD-Quran`. Zero analytics, zero telemetry, zero ads.
- **Optional Location:** Approximate coordinates are only sent to AlAdhan when you explicitly enable Windows Location. You can select a city manually instead.
- **User-Controlled Updates:** Checks GitHub Releases on startup and never downloads or installs updates without your confirmation.
- **Verified Content Attribution:**
  - **Tafsir & Translations:** [QuranEnc.com](https://quranenc.com/) — [IslamHouse.com](https://islamhouse.com/) (`arabic_moyassar`, `english_saheeh`), with [Al Quran Cloud](https://alquran.cloud/) fallback.
  - **Mushaf Text:** [Al Quran Cloud](https://alquran.cloud/) (`quran-uthmani`).
  - **Recitations & Ayah Timings:** [MP3Quran](https://mp3quran.net/).
  - **Prayer Schedules & Adhan:** [AlAdhan](https://aladhan.com/).
  - **Podcasts & Artwork:** Respective RSS / MP3 providers (`archive.org`, `anchor.fm`).

---

## 🛠️ Build from Source

Requires **Rust** and **Cargo** on Windows:

```powershell
git clone https://github.com/AboElsid/AD-Quran.git
cd AD-Quran
cargo build --release
```

The compiled executable will be available at `target\release\ad-quran.exe`.

---

## 🤝 Contributing & Community

Bug reports, feature ideas, and pull requests are always welcome! When reporting a bug, please include your Windows version, AD Quran version, and steps to reproduce.

- 💬 **Discord Community:** https://discord.gg/QJC8KWZ6F6
- 🐛 **GitHub Issues:** https://github.com/AboElsid/AD-Quran/issues
- 📦 **Latest Release:** https://github.com/AboElsid/AD-Quran/releases/latest

<p align="center">
  Built with care by <strong>DR.AD (AD Studio)</strong> · <strong>AboElsid</strong>
</p>
