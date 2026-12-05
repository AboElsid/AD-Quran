#[cfg(windows)]
mod native {
    use resvg::{tiny_skia, usvg};
    use std::cell::{Cell, RefCell};
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicU16, Ordering};
    use std::sync::{mpsc, Arc, OnceLock};
    use std::thread::{self, JoinHandle};

    use windows::core::{w, Error, HRESULT, PCWSTR};
    use windows::Win32::Foundation::{
        COLORREF, ERROR_CLASS_ALREADY_EXISTS, E_FAIL, HINSTANCE, HWND, LPARAM, LRESULT, POINT,
        RECT, WPARAM,
    };
    use windows::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
    };
    use windows::Win32::Graphics::Gdi::{
        BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateFontW,
        CreateRoundRectRgn, CreateSolidBrush, DeleteDC, DeleteObject, DrawTextW, EndPaint,
        FillRect, GetMonitorInfoW, InvalidateRect, MonitorFromWindow, SelectObject, SetBkMode,
        SetDIBitsToDevice, SetTextColor, SetWindowRgn, ANTIALIASED_QUALITY, BITMAPINFO,
        BITMAPINFOHEADER, BI_RGB, DEFAULT_CHARSET, DIB_RGB_COLORS, DT_CENTER, DT_NOPREFIX,
        DT_RTLREADING, DT_SINGLELINE, DT_VCENTER, HDC, MONITORINFO, MONITOR_DEFAULTTONEAREST,
        PAINTSTRUCT, SRCCOPY, TRANSPARENT,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::HiDpi::GetDpiForWindow;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, FindWindowExW,
        FindWindowW, GetAncestor, GetClientRect, GetCursorPos, GetMessageW, GetWindow,
        GetWindowLongPtrW, GetWindowRect, GetWindowThreadProcessId, IsWindowVisible, KillTimer,
        LoadCursorW, PostMessageW, PostQuitMessage, RegisterClassW, SetForegroundWindow,
        SetLayeredWindowAttributes, SetParent, SetTimer, SetWindowLongPtrW, SetWindowPos,
        ShowWindow, CREATESTRUCTW, GA_PARENT, GWLP_USERDATA, GWL_EXSTYLE, GW_HWNDPREV, HCURSOR,
        HMENU, HWND_TOP, HWND_TOPMOST, IDC_ARROW, IDC_HAND, LWA_ALPHA, LWA_COLORKEY,
        MA_NOACTIVATE, MSG, SET_WINDOW_POS_FLAGS, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER,
        SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW, SW_HIDE, SW_SHOW, WM_ACTIVATE, WM_APP,
        WM_CLOSE, WM_DESTROY, WM_ERASEBKGND, WM_LBUTTONUP, WM_MOUSEACTIVATE, WM_MOUSEMOVE,
        WM_NCCREATE, WM_NCDESTROY, WM_PAINT, WM_TIMER, WNDCLASSW, WS_EX_LAYERED,
        WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
    };

    use crate::prayer::PrayerDisplay;

    const WIDTH: f32 = 128.0;
    const HEIGHT: f32 = 38.0;
    const FLYOUT_W: f32 = 316.0;
    const FLYOUT_H: f32 = 398.0;
    const UI_FONT_BYTES: &[u8] = include_bytes!("ui/font.ttf");
    const CLASS: PCWSTR = w!("ADQuranPrayerTaskbar");
    const FLYOUT_CLASS: PCWSTR = w!("ADQuranPrayerFlyout");
    const TIMER_ID: usize = 1;
    const TIMER_MS: u32 = 250;
    const WM_REFRESH: u32 = WM_APP + 1;
    const CHROMA_KEY: COLORREF = COLORREF(0x00010101);
    const HOVER_BG: COLORREF = COLORREF(0x00333130);

    fn window_rect(hwnd: HWND) -> Option<RECT> {
        let mut rect = RECT::default();
        unsafe { GetWindowRect(hwnd, &mut rect) }.ok()?;
        Some(rect)
    }

    struct Placement {
        bar: HWND,
        rect: RECT,
    }

    fn placement(offset: u16) -> Option<Placement> {
        let bar = unsafe { FindWindowW(w!("Shell_TrayWnd"), PCWSTR::null()) }.ok()?;
        if !unsafe { IsWindowVisible(bar) }.as_bool() {
            return None;
        }
        let rect = window_rect(bar)?;
        let monitor = unsafe { MonitorFromWindow(bar, MONITOR_DEFAULTTONEAREST) };
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool() {
            return None;
        }
        let screen = info.rcMonitor;
        let scale = (unsafe { GetDpiForWindow(bar) }.max(96) as f32) / 96.0;
        let px = |points: f32| (points * scale).round() as i32;
        let width = px(WIDTH);
        let mut height = px(HEIGHT);
        let offset = px(f32::from(offset.min(260)));
        let gap = px(5.0);

        // The visible intersection shrinks when an auto-hidden taskbar slides off screen.
        let left = rect.left.max(screen.left);
        let right = rect.right.min(screen.right);
        let top = rect.top.max(screen.top);
        let bottom = rect.bottom.min(screen.bottom);
        let horizontal = rect.right - rect.left >= rect.bottom - rect.top;
        let (x, y) = if horizontal {
            if bottom - top < px(24.0) || right - left < width + 2 * gap {
                return None;
            }
            height = height.min(bottom - top);
            let tray =
                unsafe { FindWindowExW(bar, HWND::default(), w!("TrayNotifyWnd"), PCWSTR::null()) }
                    .ok()
                    .and_then(window_rect)
                    .filter(|r| r.right > r.left && r.left >= left && r.right <= right);
            let target = match tray {
                Some(tray) if tray.left - left <= right - tray.right => tray.right + gap + offset,
                Some(tray) => tray.left - gap - width - offset,
                None => right - px(190.0) - width - offset,
            };
            (
                target.clamp(left + gap, right - width - gap),
                top + (bottom - top - height) / 2,
            )
        } else {
            if right - left < px(24.0) || bottom - top < height + 2 * gap {
                return None;
            }
            let x = if rect.left <= screen.left {
                right + gap
            } else {
                left - width - gap
            };
            let y = (bottom - px(130.0) - height - offset).max(top + gap);
            (x, y)
        };
        Some(Placement {
            bar,
            rect: RECT {
                left: x,
                top: y,
                right: x + width,
                bottom: y + height,
            },
        })
    }

    fn taskbar_is_above(widget: HWND, bar: HWND, tile: RECT) -> bool {
        let mut shell_pid = 0;
        unsafe { GetWindowThreadProcessId(bar, Some(&mut shell_pid)) };
        let bar_rect = window_rect(bar);
        let mut window = widget;
        for _ in 0..128 {
            let Ok(previous) = (unsafe { GetWindow(window, GW_HWNDPREV) }) else {
                break;
            };
            if previous == bar {
                return true;
            }
            if shell_pid != 0 && unsafe { IsWindowVisible(previous) }.as_bool() {
                let mut pid = 0;
                unsafe { GetWindowThreadProcessId(previous, Some(&mut pid)) };
                // Explorer can paint parts of the taskbar in separate windows. Leave its flyouts alone.
                if pid == shell_pid
                    && bar_rect
                        .zip(window_rect(previous))
                        .is_some_and(|(bar, rect)| overlaps_taskbar_tile(bar, rect, tile))
                {
                    return true;
                }
            }
            window = previous;
        }
        false
    }

    fn overlaps_taskbar_tile(bar: RECT, window: RECT, tile: RECT) -> bool {
        window.top >= bar.top
            && window.bottom <= bar.bottom
            && window.left < tile.right
            && window.right > tile.left
            && window.top < tile.bottom
            && window.bottom > tile.top
    }

    fn position_flags(same_rect: bool, raise: bool) -> Option<SET_WINDOW_POS_FLAGS> {
        if same_rect && !raise {
            return None;
        }
        let mut flags = SWP_NOACTIVATE | SWP_NOOWNERZORDER;
        if same_rect {
            flags |= SWP_NOMOVE | SWP_NOSIZE;
        }
        if !raise {
            flags |= SWP_NOZORDER;
        }
        Some(flags)
    }

    #[derive(PartialEq, Eq)]
    struct TileText {
        name: String,
        time: String,
        remaining: String,
    }

    struct WindowState {
        display: PrayerDisplay,
        offset: Arc<AtomicU16>,
        text: RefCell<Option<TileText>>,
        misses: Cell<u8>,
        hovered: Cell<bool>,
        flyout: Cell<usize>,
    }

    pub struct PrayerTaskbar {
        hwnd: HWND,
        offset: Arc<AtomicU16>,
        worker: Option<JoinHandle<()>>,
    }

    impl PrayerTaskbar {
        pub fn new(display: PrayerDisplay, offset: u16) -> windows::core::Result<Self> {
            let offset = Arc::new(AtomicU16::new(offset));
            let state = WindowState {
                display,
                offset: offset.clone(),
                text: RefCell::new(None),
                misses: Cell::new(0),
                hovered: Cell::new(false),
                flyout: Cell::new(0),
            };
            let (ready, initialized) = mpsc::sync_channel(1);
            let worker = thread::Builder::new()
                .name("prayer-taskbar".into())
                .spawn(move || run_window(state, ready))
                .map_err(|error| Error::new(E_FAIL, error.to_string()))?;
            let hwnd = match initialized.recv() {
                Ok(Ok(handle)) => HWND(handle as *mut c_void),
                result => {
                    let _ = worker.join();
                    return Err(result.ok().and_then(Result::err).unwrap_or_else(|| {
                        Error::new(E_FAIL, "The taskbar window thread ended during startup")
                    }));
                }
            };
            Ok(Self {
                hwnd,
                offset,
                worker: Some(worker),
            })
        }

        pub fn set_offset(&self, offset: u16) {
            if self.offset.swap(offset, Ordering::Relaxed) != offset {
                let _ = unsafe { PostMessageW(self.hwnd, WM_REFRESH, WPARAM(0), LPARAM(0)) };
            }
        }
    }

    impl Drop for PrayerTaskbar {
        fn drop(&mut self) {
            if let Some(worker) = self.worker.take() {
                if unsafe { PostMessageW(self.hwnd, WM_CLOSE, WPARAM(0), LPARAM(0)) }.is_ok() {
                    let _ = worker.join();
                }
            }
        }
    }

    fn run_window(state: WindowState, ready: mpsc::SyncSender<windows::core::Result<usize>>) {
        let hwnd = match create_window(&state) {
            Ok(hwnd) => hwnd,
            Err(error) => {
                let _ = ready.send(Err(error));
                return;
            }
        };
        if unsafe { SetTimer(hwnd, TIMER_ID, TIMER_MS, None) } == 0 {
            let error = Error::from_win32();
            let _ = unsafe { DestroyWindow(hwnd) };
            let _ = ready.send(Err(error));
            return;
        }
        // HWND is an opaque Win32 handle. All painting and destruction stay on this thread.
        if ready.send(Ok(hwnd.0 as usize)).is_ok() {
            refresh_window(hwnd, &state);
            let mut message = MSG::default();
            while unsafe { GetMessageW(&mut message, HWND::default(), 0, 0) }.0 > 0 {
                unsafe { DispatchMessageW(&message) };
            }
        }
        let _ = unsafe { DestroyWindow(hwnd) };
    }

    fn create_window(state: &WindowState) -> windows::core::Result<HWND> {
        let instance = HINSTANCE(unsafe { GetModuleHandleW(PCWSTR::null()) }?.0);
        let cursor = unsafe { LoadCursorW(HINSTANCE::default(), IDC_HAND) }
            .or_else(|_| unsafe { LoadCursorW(HINSTANCE::default(), IDC_ARROW) })
            .unwrap_or(HCURSOR::default());
        let class = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: instance,
            hCursor: cursor,
            lpszClassName: CLASS,
            ..Default::default()
        };
        if unsafe { RegisterClassW(&class) } == 0 {
            let error = Error::from_win32();
            if error.code() != HRESULT::from_win32(ERROR_CLASS_ALREADY_EXISTS.0) {
                return Err(error);
            }
        }
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_LAYERED,
                CLASS,
                w!("مواقيت الصلاة · AD Quran"),
                WS_POPUP,
                0,
                0,
                0,
                0,
                // An unowned top-level window stays independent of the player when it minimizes.
                HWND::default(),
                HMENU::default(),
                instance,
                Some((state as *const WindowState).cast::<c_void>()),
            )
        }?;
        // True transparent background via LWA_COLORKEY so the Windows 11/10 taskbar acrylic/mica
        // shines right through behind the text, matching the native system clock.
        let _ = unsafe { SetLayeredWindowAttributes(hwnd, CHROMA_KEY, 255, LWA_COLORKEY) };
        Ok(hwnd)
    }

    unsafe extern "system" fn window_proc(
        hwnd: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if message == WM_NCCREATE {
            let creation = unsafe { &*(lparam.0 as *const CREATESTRUCTW) };
            unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, creation.lpCreateParams as isize) };
            return LRESULT(1);
        }

        let state_ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const WindowState;
        let Some(state) = (unsafe { state_ptr.as_ref() }) else {
            return unsafe { DefWindowProcW(hwnd, message, wparam, lparam) };
        };
        match message {
            WM_TIMER if wparam.0 == TIMER_ID => {
                state.display.tick();
                update_hover(hwnd, state);
                refresh_window(hwnd, state);
                let flyout = HWND(state.flyout.get() as *mut c_void);
                if !flyout.0.is_null() && unsafe { IsWindowVisible(flyout) }.as_bool() {
                    let _ = unsafe { InvalidateRect(flyout, None, false) };
                }
                LRESULT(0)
            }
            WM_MOUSEMOVE => {
                update_hover(hwnd, state);
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                toggle_flyout(hwnd, state);
                LRESULT(0)
            }
            WM_REFRESH => {
                refresh_window(hwnd, state);
                LRESULT(0)
            }
            WM_DESTROY => {
                let flyout = HWND(state.flyout.replace(0) as *mut c_void);
                if !flyout.0.is_null() {
                    let _ = unsafe { DestroyWindow(flyout) };
                }
                unsafe { PostQuitMessage(0) };
                LRESULT(0)
            }
            WM_PAINT => {
                paint_window(hwnd, state);
                LRESULT(0)
            }
            WM_ERASEBKGND => LRESULT(1),
            WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
            WM_NCDESTROY => unsafe {
                let _ = KillTimer(hwnd, TIMER_ID);
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                DefWindowProcW(hwnd, message, wparam, lparam)
            },
            _ => unsafe { DefWindowProcW(hwnd, message, wparam, lparam) },
        }
    }

    fn update_hover(hwnd: HWND, state: &WindowState) {
        let mut pt = POINT::default();
        let inside = unsafe { GetCursorPos(&mut pt) }.is_ok()
            && window_rect(hwnd).is_some_and(|r| {
                pt.x >= r.left && pt.x < r.right && pt.y >= r.top && pt.y < r.bottom
            });
        if state.hovered.get() != inside {
            state.hovered.set(inside);
            if inside {
                let _ = unsafe { SetLayeredWindowAttributes(hwnd, COLORREF(0), 225, LWA_ALPHA) };
            } else {
                let _ = unsafe {
                    SetLayeredWindowAttributes(hwnd, CHROMA_KEY, 255, LWA_COLORKEY)
                };
            }
            let _ = unsafe { InvalidateRect(hwnd, None, false) };
        }
    }

    fn refresh_window(hwnd: HWND, state: &WindowState) {
        let visible = unsafe { IsWindowVisible(hwnd) }.as_bool();
        let Some(Placement { bar, rect }) = placement(state.offset.load(Ordering::Relaxed)) else {
            let misses = state.misses.get().saturating_add(1);
            state.misses.set(misses);
            if misses >= 3 && visible {
                let _ = unsafe { ShowWindow(hwnd, SW_HIDE) };
            }
            return;
        };
        state.misses.set(0);

        // Inject into Shell_TrayWnd while keeping WS_POPUP + WS_EX_LAYERED (Awqat-Salaat technique):
        // DWM composites layered popups above Windows 11's XAML taskbar, and SetParent locks Z-order
        // atomically to the taskbar with zero flicker.
        let mut docked = unsafe { GetAncestor(hwnd, GA_PARENT) } == bar;
        if !docked && unsafe { SetParent(hwnd, bar) }.is_ok() {
            docked = true;
        }

        let width = rect.right - rect.left;
        let height = rect.bottom - rect.top;
        let current = window_rect(hwnd).unwrap_or_default();
        let size_changed =
            current.right - current.left != width || current.bottom - current.top != height;

        let (insert_after, target_x, target_y, raise) = if docked {
            let Some(bar_rect) = window_rect(bar) else {
                return;
            };
            (
                HWND_TOP,
                rect.left - bar_rect.left,
                rect.top - bar_rect.top,
                !visible,
            )
        } else {
            let style = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) };
            let raise =
                !visible || style & WS_EX_TOPMOST.0 as isize == 0 || taskbar_is_above(hwnd, bar, rect);
            (HWND_TOPMOST, rect.left, rect.top, raise)
        };

        let text = state.display.snapshot().and_then(|snapshot| {
            let status = snapshot.status?;
            let remaining = status.countdown_hm();
            Some(TileText {
                name: status.next_name_ar,
                time: status.next_time_short,
                remaining,
            })
        });
        let text_changed = {
            let mut current_text = state.text.borrow_mut();
            let changed = *current_text != text;
            if changed {
                *current_text = text;
            }
            changed
        };

        if let Some(mut flags) = position_flags(current == rect, raise) {
            if !visible {
                flags |= SWP_SHOWWINDOW;
            }
            let _ = unsafe {
                SetWindowPos(
                    hwnd,
                    insert_after,
                    target_x,
                    target_y,
                    width,
                    height,
                    flags,
                )
            };
        }
        if size_changed {
            let diameter = (height * 10 / HEIGHT as i32).max(1);
            let region =
                unsafe { CreateRoundRectRgn(0, 0, width + 1, height + 1, diameter, diameter) };
            if !region.0.is_null() && unsafe { SetWindowRgn(hwnd, region, false) } == 0 {
                // The system owns the region only after a successful SetWindowRgn.
                let _ = unsafe { DeleteObject(region) };
            }
        }
        if text_changed || size_changed || !visible {
            let _ = unsafe { InvalidateRect(hwnd, None, false) };
        }
    }

    fn paint_window(hwnd: HWND, state: &WindowState) {
        let mut paint = PAINTSTRUCT::default();
        unsafe {
            let paint_dc = BeginPaint(hwnd, &mut paint);
            let mut bounds = RECT::default();
            if !paint_dc.0.is_null()
                && GetClientRect(hwnd, &mut bounds).is_ok()
                && bounds.right > 0
                && bounds.bottom > 0
            {
                let mem = CreateCompatibleDC(paint_dc);
                let bitmap = CreateCompatibleBitmap(paint_dc, bounds.right, bounds.bottom);
                let old_bitmap = if !mem.0.is_null() && !bitmap.0.is_null() {
                    SelectObject(mem, bitmap)
                } else {
                    Default::default()
                };
                let buffered = !old_bitmap.0.is_null();
                let dc = if buffered { mem } else { paint_dc };

                let hovered = state.hovered.get();
                let bg = if hovered { HOVER_BG } else { CHROMA_KEY };
                let brush = CreateSolidBrush(bg);
                FillRect(dc, &bounds, brush);
                let _ = DeleteObject(brush);
                SetBkMode(dc, TRANSPARENT);
                let top_font = CreateFontW(
                    -(bounds.bottom * 12 / HEIGHT as i32).max(1),
                    0,
                    0,
                    0,
                    400,
                    0,
                    0,
                    0,
                    DEFAULT_CHARSET.0 as u32,
                    0,
                    0,
                    ANTIALIASED_QUALITY.0 as u32,
                    0,
                    w!("Segoe UI"),
                );
                let bot_font = CreateFontW(
                    -(bounds.bottom * 12 / HEIGHT as i32).max(1),
                    0,
                    0,
                    0,
                    400,
                    0,
                    0,
                    0,
                    DEFAULT_CHARSET.0 as u32,
                    0,
                    0,
                    ANTIALIASED_QUALITY.0 as u32,
                    0,
                    w!("Segoe UI"),
                );
                let old_font = SelectObject(dc, top_font);
                if let Some(text) = state.text.borrow().as_ref() {
                    let mid = (bounds.right * 46) / 100;
                    let row = bounds.bottom / 2;
                    SetTextColor(dc, COLORREF(0x00d0d0d0));
                    draw_line(dc, "بعد", 2, 2, mid, row, true);
                    draw_line(dc, &text.name, mid, 2, bounds.right - 2, row, true);
                    SelectObject(dc, bot_font);
                    SetTextColor(dc, COLORREF(0x00ffffff));
                    draw_line(dc, &text.remaining, 2, row - 1, mid, bounds.bottom - 2, false);
                    draw_line(
                        dc,
                        &text.time,
                        mid,
                        row - 1,
                        bounds.right - 2,
                        bounds.bottom - 2,
                        true,
                    );
                } else {
                    SetTextColor(dc, COLORREF(0x00f7f5f5));
                    draw_line(dc, "مواقيت الصلاة", 0, 0, bounds.right, bounds.bottom, true);
                }
                if !top_font.0.is_null() {
                    SelectObject(dc, old_font);
                    let _ = DeleteObject(top_font);
                }
                if !bot_font.0.is_null() {
                    let _ = DeleteObject(bot_font);
                }
                if buffered {
                    let _ = BitBlt(paint_dc, 0, 0, bounds.right, bounds.bottom, mem, 0, 0, SRCCOPY);
                    SelectObject(mem, old_bitmap);
                }
                if !bitmap.0.is_null() {
                    let _ = DeleteObject(bitmap);
                }
                if !mem.0.is_null() {
                    let _ = DeleteDC(mem);
                }
            }
            let _ = EndPaint(hwnd, &paint);
        }
    }

    fn draw_line(dc: HDC, text: &str, left: i32, top: i32, right: i32, bottom: i32, rtl: bool) {
        draw_aligned(dc, text, left, top, right, bottom, DT_CENTER, rtl);
    }

    fn draw_aligned(
        dc: HDC,
        text: &str,
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
        align: windows::Win32::Graphics::Gdi::DRAW_TEXT_FORMAT,
        rtl: bool,
    ) {
        let mut text: Vec<u16> = text.encode_utf16().collect();
        let mut rect = RECT {
            left,
            top,
            right,
            bottom,
        };
        let mut flags = align | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX;
        if rtl {
            flags |= DT_RTLREADING;
        }
        unsafe {
            DrawTextW(dc, &mut text, &mut rect, flags);
        }
    }

    fn toggle_flyout(anchor: HWND, state: &WindowState) {
        let mut flyout = HWND(state.flyout.get() as *mut c_void);
        if !flyout.0.is_null() && unsafe { IsWindowVisible(flyout) }.as_bool() {
            let _ = unsafe { ShowWindow(flyout, SW_HIDE) };
            return;
        }
        if flyout.0.is_null() {
            let Ok(created) = create_flyout(state) else {
                return;
            };
            flyout = created;
            state.flyout.set(flyout.0 as usize);
        }
        let Some(tile) = window_rect(anchor) else {
            return;
        };
        let monitor = unsafe { MonitorFromWindow(anchor, MONITOR_DEFAULTTONEAREST) };
        let mut info = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let screen = if unsafe { GetMonitorInfoW(monitor, &mut info) }.as_bool() {
            info.rcWork
        } else {
            RECT {
                left: 0,
                top: 0,
                right: 1920,
                bottom: 1040,
            }
        };
        let scale = (unsafe { GetDpiForWindow(anchor) }.max(96) as f32) / 96.0;
        let w = (FLYOUT_W * scale).round() as i32;
        let h = (FLYOUT_H * scale).round() as i32;
        let gap = (10.0 * scale).round() as i32;
        let x = ((tile.left + tile.right - w) / 2).clamp(screen.left + gap, screen.right - w - gap);
        let y = (tile.top - h - gap).clamp(screen.top + gap, screen.bottom - h - gap);
        let _ = unsafe { SetWindowPos(flyout, HWND_TOPMOST, x, y, w, h, SWP_SHOWWINDOW) };
        let pref = DWMWCP_ROUND;
        let _ = unsafe {
            DwmSetWindowAttribute(
                flyout,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                &pref as *const _ as *const c_void,
                std::mem::size_of_val(&pref) as u32,
            )
        };
        let _ = unsafe { ShowWindow(flyout, SW_SHOW) };
        let _ = unsafe { SetForegroundWindow(flyout) };
        let _ = unsafe { InvalidateRect(flyout, None, false) };
    }

    fn create_flyout(state: &WindowState) -> windows::core::Result<HWND> {
        let instance = HINSTANCE(unsafe { GetModuleHandleW(PCWSTR::null()) }?.0);
        let cursor = unsafe { LoadCursorW(HINSTANCE::default(), IDC_ARROW) }.unwrap_or(HCURSOR::default());
        let class = WNDCLASSW {
            lpfnWndProc: Some(flyout_proc),
            hInstance: instance,
            hCursor: cursor,
            lpszClassName: FLYOUT_CLASS,
            ..Default::default()
        };
        if unsafe { RegisterClassW(&class) } == 0 {
            let error = Error::from_win32();
            if error.code() != HRESULT::from_win32(ERROR_CLASS_ALREADY_EXISTS.0) {
                return Err(error);
            }
        }
        unsafe {
            CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
                FLYOUT_CLASS,
                w!("مواقيت الصلاة · AD Quran"),
                WS_POPUP,
                0,
                0,
                0,
                0,
                HWND::default(),
                HMENU::default(),
                instance,
                Some((state as *const WindowState).cast::<c_void>()),
            )
        }
    }

    unsafe extern "system" fn flyout_proc(
        hwnd: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if message == WM_NCCREATE {
            let creation = unsafe { &*(lparam.0 as *const CREATESTRUCTW) };
            unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, creation.lpCreateParams as isize) };
            return LRESULT(1);
        }
        let state_ptr = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const WindowState;
        let Some(state) = (unsafe { state_ptr.as_ref() }) else {
            return unsafe { DefWindowProcW(hwnd, message, wparam, lparam) };
        };
        match message {
            WM_ACTIVATE if (wparam.0 & 0xFFFF) == 0 => {
                let _ = unsafe { ShowWindow(hwnd, SW_HIDE) };
                LRESULT(0)
            }
            WM_PAINT => {
                paint_flyout(hwnd, state);
                LRESULT(0)
            }
            WM_ERASEBKGND => LRESULT(1),
            WM_NCDESTROY => unsafe {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                DefWindowProcW(hwnd, message, wparam, lparam)
            },
            _ => unsafe { DefWindowProcW(hwnd, message, wparam, lparam) },
        }
    }

    fn flyout_svg_opts() -> &'static usvg::Options<'static> {
        static OPTS: OnceLock<usvg::Options<'static>> = OnceLock::new();
        OPTS.get_or_init(|| {
            let mut db = usvg::fontdb::Database::new();
            db.load_font_data(UI_FONT_BYTES.to_vec());
            let family = db
                .faces()
                .next()
                .and_then(|f| f.families.first().map(|(name, _)| name.clone()))
                .unwrap_or_else(|| "Cairo".to_string());
            let mut opts = usvg::Options::default();
            opts.fontdb = Arc::new(db);
            opts.font_family = family;
            opts
        })
    }

    fn xml_esc(s: &str) -> String {
        let mut out = String::with_capacity(s.len());
        for c in s.chars() {
            match c {
                '&' => out.push_str("&amp;"),
                '<' => out.push_str("&lt;"),
                '>' => out.push_str("&gt;"),
                '"' => out.push_str("&quot;"),
                _ => out.push(c),
            }
        }
        out
    }

    fn build_flyout_svg(snap: Option<&crate::prayer::PrayerSnapshot>) -> String {
        let w = FLYOUT_W as i32;
        let h = FLYOUT_H as i32;
        let mut svg = format!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}">
  <defs>
    <linearGradient id="bg" x1="0" y1="0" x2="0" y2="1">
      <stop offset="0%" stop-color="#19181d"/>
      <stop offset="100%" stop-color="#121115"/>
    </linearGradient>
    <linearGradient id="hero" x1="0" y1="0" x2="1" y2="1">
      <stop offset="0%" stop-color="#481624"/>
      <stop offset="55%" stop-color="#2c131b"/>
      <stop offset="100%" stop-color="#1d141a"/>
    </linearGradient>
    <linearGradient id="prog" x1="0" y1="0" x2="1" y2="0">
      <stop offset="0%" stop-color="#f43f5e"/>
      <stop offset="100%" stop-color="#fbbf24"/>
    </linearGradient>
    <linearGradient id="activeRow" x1="0" y1="0" x2="1" y2="0">
      <stop offset="0%" stop-color="#351822"/>
      <stop offset="100%" stop-color="#24151c"/>
    </linearGradient>
  </defs>
  <rect x="0" y="0" width="{w}" height="{h}" fill="url(#bg)"/>
"##,
        );

        if let Some(snap) = snap {
            let hijri = xml_esc(&snap.day.hijri_ar);
            let (next_name, next_time, countdown, prog_w, urgent, is_tomorrow) =
                if let Some(st) = &snap.status {
                    let p = st.progress.clamp(0.03, 1.0);
                    (
                        xml_esc(&st.next_name_ar),
                        xml_esc(&st.next_time_ar),
                        xml_esc(&st.countdown_hms()),
                        (252.0 * p).round() as i32,
                        st.remaining_secs <= 900,
                        st.is_tomorrow,
                    )
                } else {
                    ("—".into(), "—".into(), "--:--:--".into(), 0, false, false)
                };

            let cd_color = if urgent { "#fbbf24" } else { "#ffffff" };
            let badge_txt = if is_tomorrow { "غداً" } else { "AD Quran" };

            // Borderless modern hero card
            svg.push_str(&format!(
                r##"  <rect x="14" y="14" width="288" height="122" rx="14" fill="url(#hero)"/>
  <text x="286" y="38" text-anchor="end" font-size="11.5" fill="#d8b4be">{hijri}</text>
  <rect x="28" y="24" width="74" height="22" rx="11" fill="#ffffff" fill-opacity="0.08"/>
  <text x="65" y="39" text-anchor="middle" font-size="10.5" fill="#fbbf24">{badge_txt}</text>

  <text x="286" y="72" text-anchor="end" font-size="22" font-weight="700" fill="#ffffff">{next_name}</text>
  <text x="286" y="94" text-anchor="end" font-size="12.5" fill="#e5c8d0">{next_time}</text>

  <rect x="28" y="56" width="106" height="40" rx="10" fill="#0f0c10" fill-opacity="0.55"/>
  <text x="81" y="71" text-anchor="middle" font-size="9.5" fill="#b8a5ad">المتبقي</text>
  <text x="81" y="89" text-anchor="middle" font-size="14.5" font-weight="700" fill="{cd_color}">{countdown}</text>

  <rect x="32" y="114" width="252" height="6" rx="3" fill="#ffffff" fill-opacity="0.12"/>
  <rect x="{px}" y="114" width="{prog_w}" height="6" rx="3" fill="url(#prog)"/>
"##,
                px = 32 + (252 - prog_w),
            ));

            // 6 Prayer rows with smart passed-prayer dimming
            let next_idx = snap.status.as_ref().map(|st| st.next_idx);
            let mut y = 148;
            for (idx, entry) in snap.day.entries.iter().take(6).enumerate() {
                let is_next = !is_tomorrow && next_idx == Some(idx);
                let is_passed = is_tomorrow || next_idx.is_some_and(|n| idx < n);
                let name = xml_esc(&entry.name_ar);
                let time = xml_esc(&entry.time_12h_ar());
                if is_next {
                    svg.push_str(&format!(
                        r##"  <rect x="14" y="{y}" width="288" height="36" rx="10" fill="url(#activeRow)"/>
  <circle cx="286" cy="{cy}" r="3.5" fill="#fbbf24"/>
  <text x="274" y="{ty}" text-anchor="end" font-size="14" font-weight="700" fill="#ffffff">{name}</text>
  <text x="30" y="{ty}" text-anchor="start" font-size="13.5" font-weight="700" fill="#fde68a">{time}</text>
"##,
                        cy = y + 18,
                        ty = y + 23,
                    ));
                } else if is_passed {
                    // Dimmed passed prayer
                    svg.push_str(&format!(
                        r##"  <circle cx="286" cy="{cy}" r="2.2" fill="#3a3540"/>
  <text x="274" y="{ty}" text-anchor="end" font-size="13" fill="#5e5866">{name}</text>
  <text x="30" y="{ty}" text-anchor="start" font-size="12.5" fill="#4e4956">{time}</text>
"##,
                        cy = y + 18,
                        ty = y + 23,
                    ));
                } else {
                    // Upcoming prayer
                    svg.push_str(&format!(
                        r##"  <circle cx="286" cy="{cy}" r="2.5" fill="#685f70"/>
  <text x="274" y="{ty}" text-anchor="end" font-size="13.5" fill="#e2dee6">{name}</text>
  <text x="30" y="{ty}" text-anchor="start" font-size="13" fill="#b4aebc">{time}</text>
"##,
                        cy = y + 18,
                        ty = y + 23,
                    ));
                }
                y += 38;
            }
        } else {
            svg.push_str(
                r##"  <text x="158" y="200" text-anchor="middle" font-size="15" fill="#b8b2be">جاري تحميل مواقيت الصلاة...</text>
"##,
            );
        }

        svg.push_str("</svg>");
        svg
    }

    fn paint_flyout(hwnd: HWND, state: &WindowState) {
        let mut paint = PAINTSTRUCT::default();
        unsafe {
            let paint_dc = BeginPaint(hwnd, &mut paint);
            let mut bounds = RECT::default();
            if !paint_dc.0.is_null()
                && GetClientRect(hwnd, &mut bounds).is_ok()
                && bounds.right > 0
                && bounds.bottom > 0
            {
                let w = bounds.right as u32;
                let h = bounds.bottom as u32;
                let snap = state.display.snapshot();
                let svg = build_flyout_svg(snap.as_ref());
                if let Ok(tree) = usvg::Tree::from_str(&svg, flyout_svg_opts()) {
                    if let Some(mut pixmap) = tiny_skia::Pixmap::new(w, h) {
                        let sx = w as f32 / FLYOUT_W;
                        let sy = h as f32 / FLYOUT_H;
                        let transform = tiny_skia::Transform::from_scale(sx, sy);
                        resvg::render(&tree, transform, &mut pixmap.as_mut());
                        // Convert RGBA -> BGRA for Win32 DIB
                        let mut bgra = pixmap.take();
                        for px in bgra.chunks_exact_mut(4) {
                            px.swap(0, 2);
                        }
                        let bmi = BITMAPINFO {
                            bmiHeader: BITMAPINFOHEADER {
                                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                                biWidth: w as i32,
                                biHeight: -(h as i32), // top-down DIB
                                biPlanes: 1,
                                biBitCount: 32,
                                biCompression: BI_RGB.0,
                                ..Default::default()
                            },
                            ..Default::default()
                        };
                        let _ = SetDIBitsToDevice(
                            paint_dc,
                            0,
                            0,
                            w,
                            h,
                            0,
                            0,
                            0,
                            h,
                            bgra.as_ptr().cast(),
                            &bmi,
                            DIB_RGB_COLORS,
                        );
                    }
                }
            }
            let _ = EndPaint(hwnd, &paint);
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use windows::Win32::UI::WindowsAndMessaging::GW_OWNER;

        #[test]
        fn detects_shell_surfaces_over_the_tile_without_raising_it_over_flyouts() {
            let bar = RECT {
                left: 0,
                top: 760,
                right: 1200,
                bottom: 800,
            };
            let tile = RECT {
                left: 850,
                top: 762,
                right: 966,
                bottom: 798,
            };
            let surface = RECT {
                left: 820,
                right: 990,
                ..bar
            };
            assert!(overlaps_taskbar_tile(bar, surface, tile));
            assert!(!overlaps_taskbar_tile(
                bar,
                RECT {
                    left: 970,
                    ..surface
                },
                tile
            ));
            assert!(!overlaps_taskbar_tile(
                bar,
                RECT {
                    top: 600,
                    ..surface
                },
                tile
            ));
        }

        #[test]
        fn raises_covered_widget_even_when_its_bounds_are_unchanged() {
            let flags = position_flags(true, true).unwrap();
            assert!(flags.contains(SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE));
            assert!(!flags.contains(SWP_NOZORDER));
            assert!(position_flags(true, false).is_none());
        }

        #[test]
        fn creates_an_unowned_non_activating_window() {
            let state = WindowState {
                display: crate::prayer::PrayerManager::new().display(),
                offset: Arc::new(AtomicU16::new(0)),
                text: RefCell::new(None),
                misses: Cell::new(0),
                hovered: Cell::new(false),
                flyout: Cell::new(0),
            };
            // Create the native window without its timer so it remains hidden during the test.
            let hwnd = create_window(&state).unwrap();
            let owner = unsafe { GetWindow(hwnd, GW_OWNER) };
            let visible = unsafe { IsWindowVisible(hwnd) }.as_bool();
            let style = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) };
            unsafe { DestroyWindow(hwnd) }.unwrap();
            assert!(owner.is_err());
            assert!(!visible);
            assert!(style & WS_EX_NOACTIVATE.0 as isize != 0);
            assert!(style & WS_EX_TOOLWINDOW.0 as isize != 0);
        }
    }
}

#[cfg(windows)]
pub use native::PrayerTaskbar;
