use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::{
    DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass, Shell_NotifyIconW, NIF_ICON,
    NIF_INFO, NIF_MESSAGE, NIF_REALTIME, NIF_SHOWTIP, NIF_TIP, NIIF_NOSOUND, NIM_ADD, NIM_DELETE,
    NIM_MODIFY, NIM_SETFOCUS, NIM_SETVERSION, NIN_BALLOONHIDE, NIN_BALLOONTIMEOUT,
    NIN_BALLOONUSERCLICK, NIN_SELECT, NOTIFYICONDATAW, NOTIFYICON_VERSION_4,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, DestroyWindow, GetCursorPos, IsIconic, LoadIconW,
    KillTimer, PostMessageW, PostQuitMessage, RegisterWindowMessageW, SetForegroundWindow, SetTimer, ShowWindow,
    TrackPopupMenu, HICON, IDI_APPLICATION, MF_SEPARATOR, MF_STRING, SW_HIDE, SW_RESTORE, SW_SHOW,
    SW_SHOWMINNOACTIVE, TPM_LAYOUTRTL, TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON, WM_APP,
    WM_CONTEXTMENU, WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_NCDESTROY, WM_NULL, WM_RBUTTONUP, WM_TIMER,
};

const ICON_ID: u32 = 1;
const SUBCLASS_ID: usize = 1;
const TRAY_EVENT: u32 = WM_APP + 20;
const HIDE_WINDOW: u32 = WM_APP + 21;
const EXIT_WINDOW: u32 = WM_APP + 22;
const NIN_KEYSELECT: u32 = NIN_SELECT | 1;
const OPEN: usize = 1;
const EXIT: usize = 2;
const PRAYER_TIMER: usize = 0xAD51;

pub struct Tray {
    hwnd: HWND,
    state: Rc<State>,
}

struct State {
    icon: HICON,
    taskbar_created: u32,
    attached: Cell<bool>,
    registered: Cell<bool>,
    version_4: Cell<bool>,
    exit_requested: Cell<bool>,
    hidden: Cell<bool>,
    notice_until: Cell<Option<Instant>>,
    prayer: RefCell<Option<PrayerNotifications>>,
}

struct PrayerNotifications {
    display: crate::prayer::PrayerDisplay,
    mask: u8,
    last: String,
}

impl Tray {
    pub fn attach(frame: &eframe::Frame) -> Option<Self> {
        let RawWindowHandle::Win32(handle) = frame.window_handle().ok()?.as_raw() else {
            return None;
        };
        Self::attach_to(HWND(handle.hwnd.get() as *mut _))
    }

    fn attach_to(hwnd: HWND) -> Option<Self> {
        // Use the application's embedded icon. Both LoadIconW results are shared handles.
        let icon = unsafe {
            GetModuleHandleW(PCWSTR::null())
                .and_then(|module| LoadIconW(HINSTANCE(module.0), PCWSTR(1_usize as *const u16)))
                .or_else(|_| LoadIconW(HINSTANCE::default(), IDI_APPLICATION))
                .ok()?
        };
        let state = Rc::new(State {
            icon,
            taskbar_created: unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) },
            attached: Cell::new(false),
            registered: Cell::new(false),
            version_4: Cell::new(false),
            exit_requested: Cell::new(false),
            hidden: Cell::new(false),
            notice_until: Cell::new(None),
            prayer: RefCell::new(None),
        });
        let attached = unsafe {
            SetWindowSubclass(
                hwnd,
                Some(window_proc),
                SUBCLASS_ID,
                Rc::as_ptr(&state) as usize,
            )
        }
        .as_bool();
        state.attached.set(attached);
        attached.then_some(Self { hwnd, state })
    }

    pub fn hide(&self) -> bool {
        if !self.state.attached.get() || !self.state.register(self.hwnd) {
            return false;
        }
        // Let the current eframe update finish before changing window visibility.
        if unsafe { PostMessageW(self.hwnd, HIDE_WINDOW, WPARAM(0), LPARAM(0)) }.is_ok() {
            return true;
        }
        self.state.unregister(self.hwnd);
        false
    }

    pub fn is_exiting(&self) -> bool {
        self.state.exit_requested.get()
    }

    pub fn set_prayer_notifications(&self, display: crate::prayer::PrayerDisplay, mask: u8) {
        let mut prayer = self.state.prayer.borrow_mut();
        if let Some(prayer) = prayer.as_mut() {
            prayer.mask = mask;
        } else if mask != 0 && unsafe { SetTimer(self.hwnd, PRAYER_TIMER, 1000, None) } != 0 {
            *prayer = Some(PrayerNotifications { display, mask, last: String::new() });
        }
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        if self.state.attached.replace(false) {
            let _ = unsafe { KillTimer(self.hwnd, PRAYER_TIMER) };
            self.state.unregister(self.hwnd);
            unsafe {
                let _ = RemoveWindowSubclass(self.hwnd, Some(window_proc), SUBCLASS_ID);
            }
        }
    }
}

impl State {
    fn icon_data(&self, hwnd: HWND) -> NOTIFYICONDATAW {
        NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: ICON_ID,
            ..Default::default()
        }
    }

    fn register(&self, hwnd: HWND) -> bool {
        if self.registered.get() {
            return true;
        }
        let mut data = self.icon_data(hwnd);
        data.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP | NIF_SHOWTIP;
        data.hIcon = self.icon;
        data.uCallbackMessage = TRAY_EVENT;
        for (slot, character) in data.szTip.iter_mut().zip("AD Quran".encode_utf16()) {
            *slot = character;
        }
        if !unsafe { Shell_NotifyIconW(NIM_ADD, &data) }.as_bool() {
            return false;
        }
        self.registered.set(true);
        data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
        self.version_4
            .set(unsafe { Shell_NotifyIconW(NIM_SETVERSION, &data) }.as_bool());
        true
    }

    fn unregister(&self, hwnd: HWND) {
        if self.registered.replace(false) {
            unsafe {
                let _ = Shell_NotifyIconW(NIM_DELETE, &self.icon_data(hwnd));
            }
        }
    }

    fn restore(&self, hwnd: HWND) {
        self.hidden.set(false);
        unsafe {
            let show = if IsIconic(hwnd).as_bool() {
                SW_RESTORE
            } else {
                SW_SHOW
            };
            let _ = ShowWindow(hwnd, show);
            let _ = SetForegroundWindow(hwnd);
        }
        self.unregister(hwnd);
    }

    fn tick_prayer(&self, hwnd: HWND) {
        if self.notice_until.get().is_some_and(|until| Instant::now() >= until) {
            self.finish_notice(hwnd);
        }
        let name = {
            let mut prayer = self.prayer.borrow_mut();
            let Some(prayer) = prayer.as_mut().filter(|prayer| prayer.mask != 0) else { return };
            prayer.display.tick();
            prayer.display.recent_adhan(&mut prayer.last, prayer.mask)
        };
        let Some(name) = name else { return };
        if !self.register(hwnd) {
            return;
        }
        let mut data = self.icon_data(hwnd);
        data.uFlags = NIF_INFO | NIF_REALTIME;
        data.dwInfoFlags = NIIF_NOSOUND;
        for (slot, unit) in data.szInfoTitle.iter_mut().zip("مواقيت الصلاة · AD Quran".encode_utf16()) {
            *slot = unit;
        }
        for (slot, unit) in data.szInfo.iter_mut().zip(format!("حان الآن موعد أذان {name}").encode_utf16()) {
            *slot = unit;
        }
        self.notice_until.set(Some(Instant::now() + Duration::from_secs(30)));
        if !unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) }.as_bool() {
            self.finish_notice(hwnd);
        }
    }

    fn finish_notice(&self, hwnd: HWND) {
        if self.notice_until.take().is_some() && !self.hidden.get() {
            self.unregister(hwnd);
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
enum TrayInput {
    Open,
    ContextMenu,
    Ignore,
}

fn tray_input(lparam: LPARAM, version_4: bool) -> TrayInput {
    let event = lparam.0 as u32;
    let message = if version_4 {
        if event >> 16 != ICON_ID {
            return TrayInput::Ignore;
        }
        event & 0xffff
    } else {
        event
    };
    match message {
        NIN_SELECT | NIN_KEYSELECT | WM_LBUTTONUP | WM_LBUTTONDBLCLK => TrayInput::Open,
        WM_CONTEXTMENU if version_4 => TrayInput::ContextMenu,
        WM_RBUTTONUP if !version_4 => TrayInput::ContextMenu,
        _ => TrayInput::Ignore,
    }
}

fn context_menu(hwnd: HWND, wparam: WPARAM, version_4: bool) -> usize {
    let mut position = POINT {
        x: wparam.0 as i16 as i32,
        y: (wparam.0 >> 16) as i16 as i32,
    };
    if !version_4 || (position.x == -1 && position.y == -1) {
        if unsafe { GetCursorPos(&mut position) }.is_err() {
            return 0;
        }
    }
    let Ok(menu) = (unsafe { CreatePopupMenu() }) else {
        return 0;
    };
    unsafe {
        let items = AppendMenuW(menu, MF_STRING, OPEN, w!("فتح AD Quran"))
            .and_then(|_| AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null()))
            .and_then(|_| AppendMenuW(menu, MF_STRING, EXIT, w!("خروج نهائي")));
        let selection = if items.is_ok() {
            let _ = SetForegroundWindow(hwnd);
            TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON | TPM_LAYOUTRTL,
                position.x,
                position.y,
                0,
                hwnd,
                None,
            )
            .0 as usize
        } else {
            0
        };
        let _ = DestroyMenu(menu);
        let _ = PostMessageW(hwnd, WM_NULL, WPARAM(0), LPARAM(0));
        selection
    }
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    _subclass_id: usize,
    reference: usize,
) -> LRESULT {
    // The menu runs a nested message loop, so retain the state until this callback returns.
    let state = unsafe {
        let pointer = reference as *const State;
        Rc::increment_strong_count(pointer);
        Rc::from_raw(pointer)
    };

    if message == WM_NCDESTROY {
        state.attached.set(false);
        state.unregister(hwnd);
        unsafe {
            let _ = RemoveWindowSubclass(hwnd, Some(window_proc), SUBCLASS_ID);
        }
    } else if message == HIDE_WINDOW {
        if state.registered.get() {
            state.hidden.set(true);
            unsafe {
                let _ = ShowWindow(hwnd, SW_HIDE);
            }
        }
        return LRESULT(0);
    } else if message == EXIT_WINDOW {
        state.unregister(hwnd);
        unsafe {
            let _ = DestroyWindow(hwnd);
            PostQuitMessage(0);
        }
        return LRESULT(0);
    } else if message == WM_TIMER && wparam.0 == PRAYER_TIMER {
        state.tick_prayer(hwnd);
        return LRESULT(0);
    } else if message == state.taskbar_created && message != 0 {
        state.registered.set(false);
        state.notice_until.set(None);
        if state.hidden.get() && !state.register(hwnd) {
            state.hidden.set(false);
            // Give the user a taskbar button if Explorer could not restore the tray icon.
            unsafe {
                let _ = ShowWindow(hwnd, SW_SHOWMINNOACTIVE);
            }
        }
    } else if message == TRAY_EVENT && state.registered.get() {
        let version_4 = state.version_4.get();
        match lparam.0 as u32 & 0xffff {
            NIN_BALLOONUSERCLICK => {
                state.notice_until.set(None);
                state.restore(hwnd);
                return LRESULT(0);
            }
            NIN_BALLOONHIDE | NIN_BALLOONTIMEOUT => {
                state.finish_notice(hwnd);
                return LRESULT(0);
            }
            _ => {}
        }
        match tray_input(lparam, version_4) {
            TrayInput::Open => state.restore(hwnd),
            TrayInput::ContextMenu => {
                let selection = context_menu(hwnd, wparam, version_4);
                if state.attached.get() {
                    match selection {
                        OPEN => state.restore(hwnd),
                        EXIT => {
                            state.exit_requested.set(true);
                            state.unregister(hwnd);
                            if unsafe { PostMessageW(hwnd, EXIT_WINDOW, WPARAM(0), LPARAM(0)) }
                                .is_err()
                            {
                                unsafe {
                                    let _ = DestroyWindow(hwnd);
                                    PostQuitMessage(0);
                                }
                            }
                        }
                        _ => unsafe {
                            let _ = Shell_NotifyIconW(NIM_SETFOCUS, &state.icon_data(hwnd));
                        },
                    }
                }
            }
            TrayInput::Ignore => {}
        }
        return LRESULT(0);
    }

    unsafe { DefSubclassProc(hwnd, message, wparam, lparam) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tray_dispatch_supports_mouse_and_keyboard() {
        let from_icon = |message| LPARAM(((ICON_ID << 16) | message) as isize);
        assert_eq!(tray_input(from_icon(WM_LBUTTONUP), true), TrayInput::Open);
        assert_eq!(tray_input(from_icon(NIN_KEYSELECT), true), TrayInput::Open);
        assert_eq!(
            tray_input(from_icon(WM_CONTEXTMENU), true),
            TrayInput::ContextMenu
        );
        assert_eq!(
            tray_input(LPARAM(WM_RBUTTONUP as isize), false),
            TrayInput::ContextMenu
        );
        assert_eq!(
            tray_input(LPARAM(NIN_SELECT as isize), true),
            TrayInput::Ignore
        );
    }
}
