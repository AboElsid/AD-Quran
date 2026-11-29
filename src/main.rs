#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod app;
mod audio;
mod data;
mod discord;
mod location;
mod mushaf;
mod prayer;
#[cfg(windows)]
mod prayer_taskbar;
#[cfg(windows)]
mod tray;
mod updater;

fn main() -> eframe::Result<()> {
    app::run()
}
