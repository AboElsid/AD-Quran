# AD Quran

Fast, lightweight **100% Native Rust** Quran & Islamic Podcasts desktop player for Windows (`eframe` + `rodio` — zero WebView2, zero ads, ultra-low RAM).

## Features
- **114 Surahs** with 20 renowned reciters, portraits, and thematic Surah covers.
- **Islamic Podcasts & Seerah Series** (Mustafa Hosny, Mohamed Hassan, Al-Shaarawy, Hazem Shoman, Ragheb Al-Sergany) with direct MP3 & RSS support.
- **Offline Favorites:** Liking any Surah automatically caches it locally on your device for instant offline listening.
- **Downloads:** Save individual recitations and podcast episodes for offline listening, with download status and retry controls.
- **Arabic Search:** Search Surahs, reciters, podcast series, and episodes with support for Arabic spelling and digit variants.
- **Mushaf Reader:** Read any Surah without starting audio. Select a verse to save your place and return to it later.
- **Khatma Planner:** Set a reading duration, follow a daily verse target, and resume in the Mushaf. The plan redistributes unread verses after a missed day and lets you mark a portion read outside the app.
- **Real-Time Voice Enhancement:** Adaptive noise reduction, vocal EQ, and gentle leveling to clarify recitations and older recordings during playback.
- **Azkar:** Morning, evening, after-prayer, bedtime, and daily collections with saved tap counters. Complete the morning or evening collection to keep a daily streak.
- **Prayer Times:** Choose a city or use Windows location. The app saves at least a week of prayer times when the schedule is available, displays the next prayer beside the taskbar clock, and can send Windows notifications for selected prayers while the app is running.
- **Discord Rich Presence (Optional):** Displays the current Surah/Episode and Reciter on Discord (can be toggled off anytime in Settings).
- **Keyboard Shortcuts & Sleep Timer:** `Space` (play/pause), `←/→` (±5s), `↑/↓` (volume), `M` (mute), plus playback speed (`1x / 1.25x / 1.5x`).
- **Built-in Privacy & Security Page:** Full transparency inside Settings about how the app works.

## Privacy, Security & Transparency
- **100% Open Source & Zero Telemetry:** AD Quran sends no analytics or tracking data. If you choose Windows location, the app saves approximate coordinates locally and sends them to AlAdhan to update the prayer schedule. Select a city to stop using coordinates for updates.
- **Network Connections (HTTPS only):** The app only connects to:
  - `cdn.mp3quran.net` — Quran audio streams
  - `archive.org` & `anchor.fm` — Islamic podcast feeds & audio
  - `wikimedia.org` & `mzstatic.com` — Reciter portraits & podcast covers
  - `api.github.com` — Checking for new official releases
  - `api.aladhan.com` & `cdn.aladhan.com` — Prayer schedules and Adhan audio
- **Local Storage Only:** Settings, favorites, reading and Azkar progress, and offline audio/image cache are stored in your local cache folder (`%LOCALAPPDATA%\AD-Quran`).
- **How Updates Work:** On startup, AD Quran checks the official GitHub Releases page (`AboElsid/AD-Quran`). **No update is ever downloaded or installed automatically** — it only notifies you with an "Update Now" button, and you can always download releases manually from the [Releases](https://github.com/AboElsid/AD-Quran/releases) page and verify their SHA-256 checksums.

## Build from Source
Anyone can verify and compile the exact binary from source:
```bash
git clone https://github.com/AboElsid/AD-Quran.git
cd AD-Quran
cargo build --release
```

## Developer & Support
- **Developer:** DR.AD (AD Studio) — AboElsid
- **Discord Community & Support:** https://discord.gg/QJC8KWZ6F6
- **Bug Reports & Suggestions:** [GitHub Issues](https://github.com/AboElsid/AD-Quran/issues)
