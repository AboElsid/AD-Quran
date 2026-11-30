<p align="center">
  <img src="quran-logo.svg" width="84" alt="AD Quran logo">
</p>

<h1 align="center">AD Quran · القرآن</h1>

<p align="center">
  <strong>Listen, read, and keep up with your daily wird.</strong><br>
  An ad-free Windows desktop app built in Rust with egui.
</p>

<p align="center" dir="rtl">استمع للقرآن، اقرأ وردك، وتابع الأذكار ومواقيت الصلاة من مكان واحد.</p>

<p align="center">
  <a href="https://github.com/AboElsid/AD-Quran/releases/latest"><strong>Download for Windows</strong></a> ·
  <a href="#build-from-source">Build from source</a> ·
  <a href="https://github.com/AboElsid/AD-Quran/issues">Give feedback</a>
</p>

![AD Quran home screen with featured recitation, daily reading progress, and the audio player](docs/screenshots/home.jpg)

The interface is designed for Arabic, from the right-to-left navigation to search that recognizes common spelling and digit variants. The player stays at the bottom as you move between the Mushaf, reciters, and podcasts. The desktop UI uses `egui` through `eframe`, with `rodio` for audio playback and no WebView2 dependency.

## Get AD Quran

On the [latest release page](https://github.com/AboElsid/AD-Quran/releases/latest), download the **Windows installer** or the **portable ZIP**. You can verify either download against the published `SHA256SUMS.txt`.

## What you can do

| | |
| --- | --- |
| **Listen to the Quran** | Browse all 114 surahs and 20 reciters. Favorite a recitation to cache it for offline listening, or manage individual downloads with status and retry controls. |
| **Read and follow a khatma** | Open the Mushaf without starting audio and select an ayah to save your place. Set a daily reading goal, let the plan redistribute unread verses after a missed day, and log reading done outside the app. |
| **Explore podcasts and seerah** | Stream or download episodes from series by Mustafa Hosny, Mohamed Hassan, Al-Shaarawy, Hazem Shoman, and Ragheb Al-Sergany. The catalog supports direct MP3 and RSS sources. |
| **Keep up with azkar** | Use morning, evening, after-prayer, bedtime, and daily collections with saved repetition counters. Complete the morning or evening collection to keep a daily streak. |
| **See the next prayer** | Choose a city or use Windows location. Check the next prayer beside the taskbar clock, use cached schedules offline, and get notifications for selected prayers while AD Quran is running. |

**Playback controls** include a sleep timer, `1x` / `1.25x` / `1.5x` speed, and real-time voice enhancement with adaptive noise reduction, vocal EQ, and gentle leveling. Use `Space` to play or pause, `←` / `→` to seek five seconds, `↑` / `↓` for volume, and `M` to mute. Optional Discord Rich Presence can share the current surah or episode and its reciter when enabled.

## A closer look

| Mushaf | Azkar |
| --- | --- |
| ![Mushaf reader highlighting the saved ayah](docs/screenshots/mushaf.jpg) | ![Morning azkar with an index, Arabic text, and a repetition counter](docs/screenshots/azkar.jpg) |

## Privacy and updates

- **Local storage.** Settings, favorites, reading and azkar progress, and cached audio and images are stored under `%LOCALAPPDATA%\AD-Quran`. The app sends no analytics or tracking data.
- **Content services.** The app fetches recitations and ayah timings from MP3Quran, Mushaf text and translations from Al Quran Cloud, prayer schedules and adhan audio from AlAdhan, and podcasts and artwork from their providers.
- **Location is optional.** If you use Windows location, approximate coordinates are saved locally and sent to AlAdhan to refresh prayer times. Select a city to use city-based updates instead.
- **Updates are up to you.** The app checks GitHub Releases on startup and lets you choose when to update. See **Privacy & Security** in Settings for details.

## Build from source

With Rust and Cargo installed on Windows, run:

```powershell
git clone https://github.com/AboElsid/AD-Quran.git
cd AD-Quran
cargo build --release
```

The executable is built at `target\release\ad-quran.exe`.

## Contributing and support

Bug reports, feature ideas, and pull requests are welcome. If you report a bug, include your Windows version, AD Quran version, and what you did before it happened. [GitHub Issues](https://github.com/AboElsid/AD-Quran/issues) · [Discord community](https://discord.gg/QJC8KWZ6F6)

Built by **DR.AD (AD Studio)** · **AboElsid**
