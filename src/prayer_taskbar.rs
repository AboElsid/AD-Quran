#[cfg(windows)]
mod native {
    use std::cell::{Cell, RefCell};
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicU16, Ordering};
    use std::sync::{mpsc, Arc};
    use std::thread::{self, JoinHandle};
    use std::time::Instant;

    use windows::core::{w, Error, HRESULT, PCWSTR};
    use windows::Win32::Foundation::{
        COLORREF, ERROR_CLASS_ALREADY_EXISTS, E_FAIL, HINSTANCE, HWND, LPARAM, LRESULT, RECT,
        WPARAM,
    };
    use windows::Win32::Graphics::Gdi::{
        BeginPaint, CreateFontW, CreatePen, CreateRoundRectRgn, CreateSolidBrush, DeleteObject,
        DrawTextW, EndPaint, FillRect, GetMonitorInfoW, InvalidateRect, MonitorFromWindow,
        RoundRect, SelectObject, SetBkMode, SetTextColor, SetWindowRgn, CLEARTYPE_QUALITY,
        DEFAULT_CHARSET, DT_CENTER, DT_LEFT, DT_NOPREFIX, DT_RIGHT, DT_RTLREADING, DT_SINGLELINE,
        DT_VCENTER, HDC, MONITORINFO, MONITOR_DEFAULTTONEAREST, PAINTSTRUCT, PS_SOLID, TRANSPARENT,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::HiDpi::GetDpiForWindow;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, FindWindowExW,
        FindWindowW, GetClientRect, GetMessageW, GetParent, GetWindow, GetWindowLongPtrW,
        GetWindowRect, GetWindowThreadProcessId, IsWindowVisible, KillTimer, LoadCursorW,
        PostMessageW, PostQuitMessage, RegisterClassW, SetForegroundWindow,
        SetLayeredWindowAttributes, SetParent, SetTimer, SetWindowLongPtrW, SetWindowPos,
        ShowWindow, CREATESTRUCTW, GWLP_USERDATA, GWL_EXSTYLE, GW_HWNDPREV, HCURSOR, HMENU,
        HWND_TOP, HWND_TOPMOST, IDC_ARROW, IDC_HAND, LWA_ALPHA, MA_NOACTIVATE, MSG,
        SET_WINDOW_POS_FLAGS, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER, SWP_NOSIZE,
        SWP_NOZORDER, SWP_SHOWWINDOW, SW_HIDE, WA_INACTIVE, WM_ACTIVATE, WM_APP,
        WM_CLOSE, WM_DESTROY, WM_ERASEBKGND, WM_KEYDOWN, WM_LBUTTONUP, WM_MOUSEACTIVATE,
        WM_NCCREATE, WM_NCDESTROY, WM_PAINT, WM_TIMER, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE,
        WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
    };

    use crate::prayer::PrayerDisplay;

    const WIDTH: f32 = 116.0;
    const HEIGHT: f32 = 36.0;
    const FLYOUT_WIDTH: f32 = 286.0;
    const FLYOUT_HEIGHT: f32 = 326.0;
    const CLASS: PCWSTR = w!("ADQuranPrayerTaskbar");
    const FLYOUT_CLASS: PCWSTR = w!("ADQuranPrayerFlyout");
    const TIMER_ID: usize = 1;
    const TIMER_MS: u32 = 250;
    const WM_REFRESH: u32 = WM_APP + 1;
    const VK_ESCAPE: usize = 0x1B;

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
        flyout: Cell<usize>,
        flyout_shown_at: Cell<Option<Instant>>,
        flyout_hidden_at: Cell<Option<Instant>>,
    }

    impl WindowState {
        fn flyout_hwnd(&self) -> Option<HWND> {
            let raw = self.flyout.get();
            (raw != 0).then_some(HWND(raw as *mut c_void))
        }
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
                flyout: Cell::new(0),
                flyout_shown_at: Cell::new(None),
                flyout_hidden_at: Cell::new(None),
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
        // WS_EX_LAYERED windows start invisible until SetLayeredWindowAttributes is called;
        // this also enables DWM composition above Windows 11's XAML taskbar when parented to Shell_TrayWnd.
        let _ = unsafe { SetLayeredWindowAttributes(hwnd, COLORREF(0), 255, LWA_ALPHA) };
        Ok(hwnd)
    }

    fn ensure_flyout(state: &WindowState) -> Option<HWND> {
        if let Some(existing) = state.flyout_hwnd() {
            return Some(existing);
        }
        let instance = HINSTANCE(unsafe { GetModuleHandleW(PCWSTR::null()) }.ok()?.0);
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
                return None;
            }
        }
        let flyout = unsafe {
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
        .ok()?;
        state.flyout.set(flyout.0 as usize);
        Some(flyout)
    }

    fn toggle_flyout(tile_hwnd: HWND, state: &WindowState) {
        if let Some(existing) = state.flyout_hwnd() {
            if unsafe { IsWindowVisible(existing) }.as_bool() {
                let _ = unsafe { ShowWindow(existing, SW_HIDE) };
                state.flyout_hidden_at.set(Some(Instant::now()));
                return;
            }
        }
        if let Some(hidden_at) = state.flyout_hidden_at.get() {
            if hidden_at.elapsed().as_millis() < 220 {
                return;
            }
        }
        let Some(flyout) = ensure_flyout(state) else {
            return;
        };
        let Some(tile_rect) = window_rect(tile_hwnd) else {
            return;
        };
        let dpi = unsafe { GetDpiForWindow(tile_hwnd) }.max(96) as f32;
        let scale = dpi / 96.0;
        let fw = (FLYOUT_WIDTH * scale).round() as i32;
        let fh = (FLYOUT_HEIGHT * scale).round() as i32;
        let gap = (10.0 * scale).round() as i32;

        let mut monitor = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let work = unsafe {
            let hmon = MonitorFromWindow(tile_hwnd, MONITOR_DEFAULTTONEAREST);
            if GetMonitorInfoW(hmon, &mut monitor).as_bool() {
                monitor.rcWork
            } else {
                RECT {
                    left: 0,
                    top: 0,
                    right: tile_rect.right + 400,
                    bottom: tile_rect.top,
                }
            }
        };

        let tile_cx = (tile_rect.left + tile_rect.right) / 2;
        let x = (tile_cx - fw / 2)
            .min(work.right - fw - gap)
            .max(work.left + gap);
        let y = (tile_rect.top - fh - gap).max(work.top + gap);

        unsafe {
            state.flyout_shown_at.set(Some(Instant::now()));
            let _ = SetWindowPos(
                flyout,
                HWND_TOPMOST,
                x,
                y,
                fw,
                fh,
                SWP_SHOWWINDOW | SWP_NOACTIVATE,
            );
            let rad = (14.0 * scale).round() as i32;
            let region = CreateRoundRectRgn(0, 0, fw + 1, fh + 1, rad, rad);
            if !region.0.is_null() && SetWindowRgn(flyout, region, true) == 0 {
                let _ = DeleteObject(region);
            }
            let _ = InvalidateRect(flyout, None, false);
            let _ = SetForegroundWindow(flyout);
        }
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
                refresh_window(hwnd, state);
                if let Some(flyout) = state.flyout_hwnd() {
                    if unsafe { IsWindowVisible(flyout) }.as_bool() {
                        let _ = unsafe { InvalidateRect(flyout, None, false) };
                    }
                }
                LRESULT(0)
            }
            WM_REFRESH => {
                refresh_window(hwnd, state);
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                toggle_flyout(hwnd, state);
                LRESULT(0)
            }
            WM_DESTROY => {
                let raw = state.flyout.replace(0);
                if raw != 0 {
                    let _ = unsafe { DestroyWindow(HWND(raw as *mut c_void)) };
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

    fn refresh_window(hwnd: HWND, state: &WindowState) {
        let visible = unsafe { IsWindowVisible(hwnd) }.as_bool();
        let Some(Placement { bar, rect }) = placement(state.offset.load(Ordering::Relaxed)) else {
            if visible {
                let _ = unsafe { ShowWindow(hwnd, SW_HIDE) };
            }
            return;
        };

        // Inject into Shell_TrayWnd while keeping WS_POPUP + WS_EX_LAYERED (Awqat-Salaat technique):
        // DWM composites layered popups above Windows 11's XAML taskbar, and SetParent locks Z-order
        // atomically to the taskbar with zero flicker.
        let mut docked = unsafe { GetParent(hwnd) }.ok() == Some(bar);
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
            let sibling_above = unsafe { GetWindow(hwnd, GW_HWNDPREV) }.is_ok();
            (
                HWND_TOP,
                rect.left - bar_rect.left,
                rect.top - bar_rect.top,
                !visible || sibling_above,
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
            let dc = BeginPaint(hwnd, &mut paint);
            let mut bounds = RECT::default();
            if !dc.0.is_null() && GetClientRect(hwnd, &mut bounds).is_ok() {
                let brush = CreateSolidBrush(COLORREF(0x001e1d1d));
                FillRect(dc, &bounds, brush);
                let _ = DeleteObject(brush);
                SetBkMode(dc, TRANSPARENT);
                let font = CreateFontW(
                    -(bounds.bottom * 13 / HEIGHT as i32).max(1),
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
                    CLEARTYPE_QUALITY.0 as u32,
                    0,
                    w!("Segoe UI"),
                );
                let old_font = SelectObject(dc, font);
                if let Some(text) = state.text.borrow().as_ref() {
                    let mid = bounds.right / 2;
                    let row = bounds.bottom / 2;
                    SetTextColor(dc, COLORREF(0x00cdcdca));
                    draw_line(dc, "بعد", 0, 1, mid, row, true);
                    draw_line(dc, &text.name, mid, 1, bounds.right, row, true);
                    SetTextColor(dc, COLORREF(0x00f7f5f5));
                    draw_line(dc, &text.remaining, 0, row, mid, bounds.bottom - 1, false);
                    draw_line(
                        dc,
                        &text.time,
                        mid,
                        row,
                        bounds.right,
                        bounds.bottom - 1,
                        true,
                    );
                } else {
                    SetTextColor(dc, COLORREF(0x00f7f5f5));
                    draw_line(dc, "مواقيت الصلاة", 0, 0, bounds.right, bounds.bottom, true);
                }
                if !font.0.is_null() {
                    SelectObject(dc, old_font);
                    let _ = DeleteObject(font);
                }
            }
            let _ = EndPaint(hwnd, &paint);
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
            WM_ACTIVATE if (wparam.0 & 0xffff) == WA_INACTIVE as usize => {
                if let Some(shown_at) = state.flyout_shown_at.get() {
                    if shown_at.elapsed().as_millis() < 280 {
                        return LRESULT(0);
                    }
                }
                let _ = unsafe { ShowWindow(hwnd, SW_HIDE) };
                state.flyout_hidden_at.set(Some(Instant::now()));
                LRESULT(0)
            }
            WM_KEYDOWN if wparam.0 == VK_ESCAPE => {
                let _ = unsafe { ShowWindow(hwnd, SW_HIDE) };
                state.flyout_hidden_at.set(Some(Instant::now()));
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

    fn paint_flyout(hwnd: HWND, state: &WindowState) {
        let mut paint = PAINTSTRUCT::default();
        unsafe {
            let dc = BeginPaint(hwnd, &mut paint);
            let mut bounds = RECT::default();
            if !dc.0.is_null() && GetClientRect(hwnd, &mut bounds).is_ok() {
                let w = bounds.right;
                let h = bounds.bottom;
                let scale = (h as f32 / FLYOUT_HEIGHT).max(0.75);
                let s = |v: f32| (v * scale).round() as i32;

                // Dark AD-Quran card surface + crisp subtle border
                let bg = CreateSolidBrush(COLORREF(0x001b171b));
                FillRect(dc, &bounds, bg);
                let _ = DeleteObject(bg);

                let border_pen = CreatePen(PS_SOLID, 1, COLORREF(0x00342d34));
                let old_pen = SelectObject(dc, border_pen);
                let null_brush = CreateSolidBrush(COLORREF(0x001b171b));
                let old_brush = SelectObject(dc, null_brush);
                let _ = RoundRect(dc, 0, 0, w, h, s(14.0), s(14.0));
                SelectObject(dc, old_brush);
                SelectObject(dc, old_pen);
                let _ = DeleteObject(null_brush);
                let _ = DeleteObject(border_pen);

                SetBkMode(dc, TRANSPARENT);
                let mk_font = |px: f32, weight: i32| {
                    CreateFontW(
                        -s(px).max(1),
                        0,
                        0,
                        0,
                        weight,
                        0,
                        0,
                        0,
                        DEFAULT_CHARSET.0 as u32,
                        0,
                        0,
                        CLEARTYPE_QUALITY.0 as u32,
                        0,
                        w!("Segoe UI"),
                    )
                };
                let f_title = mk_font(16.0, 700);
                let f_sub = mk_font(12.0, 400);
                let f_row = mk_font(14.5, 400);
                let f_row_bold = mk_font(14.5, 700);
                let f_cd = mk_font(15.0, 700);
                let old_font = SelectObject(dc, f_title);

                let pad = s(16.0);
                if let Some(snapshot) = state.display.snapshot() {
                    // Header: Title + Hijri date on right, Countdown on left
                    SetTextColor(dc, COLORREF(0x00f5f3f5));
                    draw_aligned(dc, "مواقيت الصلاة", pad, s(14.0), w - pad, s(36.0), DT_RIGHT | DT_RTLREADING);

                    SelectObject(dc, f_sub);
                    SetTextColor(dc, COLORREF(0x00a29aa2));
                    draw_aligned(dc, &snapshot.day.hijri_ar, pad, s(38.0), w - pad, s(56.0), DT_RIGHT | DT_RTLREADING);

                    if let Some(status) = &snapshot.status {
                        SelectObject(dc, f_sub);
                        SetTextColor(dc, COLORREF(0x00a29aa2));
                        draw_aligned(dc, &format!("المتبقي لـ {}", status.next_name_ar), pad, s(16.0), w / 2, s(34.0), DT_LEFT | DT_RTLREADING);

                        SelectObject(dc, f_cd);
                        SetTextColor(dc, COLORREF(0x00483eff)); // GOLD_HI (#FF3E48 in BGR)
                        draw_aligned(dc, &status.countdown_hms(), pad, s(34.0), w / 2, s(56.0), DT_LEFT);
                    }

                    // Divider
                    let div_y = s(68.0);
                    let div_rect = RECT { left: pad, top: div_y, right: w - pad, bottom: div_y + 1 };
                    let div_brush = CreateSolidBrush(COLORREF(0x002f282f));
                    FillRect(dc, &div_rect, div_brush);
                    let _ = DeleteObject(div_brush);

                    // 6 Prayer Rows
                    let row_h = s(38.0);
                    let start_y = s(78.0);
                    let next_idx = snapshot.status.as_ref().filter(|st| !st.is_tomorrow).map(|st| st.next_idx);
                    for (i, entry) in snapshot.day.entries.iter().enumerate() {
                        let y0 = start_y + i as i32 * row_h;
                        let y1 = y0 + row_h - s(4.0);
                        let is_next = next_idx == Some(i);
                        let is_past = entry.timestamp < snapshot.timestamp && !is_next;

                        if is_next {
                            let hi_pen = CreatePen(PS_SOLID, 1, COLORREF(0x003a2468));
                            let hi_brush = CreateSolidBrush(COLORREF(0x00241838));
                            let op = SelectObject(dc, hi_pen);
                            let ob = SelectObject(dc, hi_brush);
                            let _ = RoundRect(dc, pad - s(4.0), y0, w - pad + s(4.0), y1, s(10.0), s(10.0));
                            SelectObject(dc, ob);
                            SelectObject(dc, op);
                            let _ = DeleteObject(hi_brush);
                            let _ = DeleteObject(hi_pen);
                        }

                        SelectObject(dc, if is_next { f_row_bold } else { f_row });
                        let name_col = if is_next {
                            COLORREF(0x00ffffff)
                        } else if is_past {
                            COLORREF(0x0088828a)
                        } else {
                            COLORREF(0x00ece9ec)
                        };
                        let time_col = if is_next {
                            COLORREF(0x006052ff)
                        } else if is_past {
                            COLORREF(0x007c767e)
                        } else {
                            COLORREF(0x00d8d4d8)
                        };
                        SetTextColor(dc, name_col);
                        draw_aligned(dc, &entry.name_ar, w / 2, y0, w - pad - s(4.0), y1, DT_RIGHT | DT_RTLREADING);
                        SetTextColor(dc, time_col);
                        draw_aligned(dc, &entry.time_12h_ar(), pad + s(4.0), y0, w / 2, y1, DT_LEFT | DT_RTLREADING);
                    }
                } else {
                    SelectObject(dc, f_row);
                    SetTextColor(dc, COLORREF(0x00a29aa2));
                    draw_line(dc, "جارٍ تحميل مواقيت الصلاة...", 0, 0, w, h, true);
                }

                SelectObject(dc, old_font);
                for f in [f_title, f_sub, f_row, f_row_bold, f_cd] {
                    if !f.0.is_null() {
                        let _ = DeleteObject(f);
                    }
                }
            }
            let _ = EndPaint(hwnd, &paint);
        }
    }

    fn draw_aligned(dc: HDC, text: &str, left: i32, top: i32, right: i32, bottom: i32, align: windows::Win32::Graphics::Gdi::DRAW_TEXT_FORMAT) {
        let mut text: Vec<u16> = text.encode_utf16().collect();
        let mut rect = RECT { left, top, right, bottom };
        unsafe {
            DrawTextW(dc, &mut text, &mut rect, align | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX);
        }
    }

    fn draw_line(dc: HDC, text: &str, left: i32, top: i32, right: i32, bottom: i32, rtl: bool) {
        let mut text: Vec<u16> = text.encode_utf16().collect();
        let mut rect = RECT {
            left,
            top,
            right,
            bottom,
        };
        let mut flags = DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX;
        if rtl {
            flags |= DT_RTLREADING;
        }
        unsafe {
            DrawTextW(dc, &mut text, &mut rect, flags);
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
                flyout: Cell::new(0),
                flyout_shown_at: Cell::new(None),
                flyout_hidden_at: Cell::new(None),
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
