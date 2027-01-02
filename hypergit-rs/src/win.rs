#[cfg(windows)]
pub mod platform {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::process::CommandExt;
    use std::process::Command;
    use std::sync::OnceLock;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc::{Sender, channel};
    use std::thread;
    use std::time::Duration;

    use windows::Win32::Foundation::{
        CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, HWND, LPARAM, POINT, RECT, WAIT_OBJECT_0,
    };
    use windows::Win32::Graphics::Dwm::{DWMNCRP_DISABLED, DWMWCP_DONOTROUND, DWMWINDOWATTRIBUTE, DwmSetWindowAttribute};
    use windows::Win32::Graphics::Gdi::{
        ClientToScreen, CreateRectRgn, CreateRoundRectRgn, GetMonitorInfoW, HRGN, MONITOR_DEFAULTTONEAREST, MONITORINFO,
        MonitorFromPoint, SetWindowRgn,
    };
    use windows::Win32::System::Registry::{
        HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE, REG_SZ, RegCloseKey, RegDeleteValueW, RegOpenKeyExW,
        RegQueryValueExW, RegSetValueExW,
    };
    use windows::Win32::System::Threading::{
        CreateEventW, CreateMutexW, EVENT_MODIFY_STATE, OpenEventW, SetEvent, WaitForSingleObject,
    };
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, RegisterHotKey, UnregisterHotKey, VK_LBUTTON,
    };
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::{
        CS_DROPSHADOW, GCL_STYLE, GWL_EXSTYLE, GWL_STYLE, GetClassLongPtrW, GetClientRect, GetCursorPos,
        GetWindowLongPtrW, GetWindowRect, HWND_TOPMOST, IsWindowVisible, MSG, PM_REMOVE, PeekMessageW,
        SPI_GETWORKAREA, SW_HIDE, SW_SHOWNOACTIVATE, SW_SHOWNORMAL, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
        SWP_NOZORDER, SetClassLongPtrW, SetForegroundWindow, SetWindowLongPtrW, SetWindowPos, ShowWindow,
        SystemParametersInfoW, WM_HOTKEY, WS_BORDER, WS_CAPTION, WS_CLIPSIBLINGS, WS_DLGFRAME, WS_EX_APPWINDOW,
        WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_WINDOWEDGE, WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WS_POPUP, WS_SYSMENU,
        WS_THICKFRAME,
    };
    use windows::core::PCWSTR;

    use crate::config::DockMode;

    const DWMWA_NCRENDERING_POLICY_ID: i32 = 2;
    const DWMWA_EXCLUDED_FROM_PEEK_ID: i32 = 12;
    const DWMWA_USE_IMMERSIVE_DARK_MODE_ID: i32 = 20;
    const DWMWA_WINDOW_CORNER_PREFERENCE_ID: i32 = 33;
    const DWMWA_BORDER_COLOR_ID: i32 = 34;
    const DWMWA_COLOR_NONE: u32 = 0xFFFFFFFE;
    const CREATE_NO_WINDOW: u32 = 0x08000000;

    /// Synchronize RustyFiles' `rf-glass` (HyperGlass or Acrylic blur shader) on a window handle.
    /// Returns `true` when GPU glass is active (`Starting` or `Running`), or `false` when detached
    /// or unavailable so the caller can fall back cleanly to a readable Acrylic/Solid surface wash.
    pub fn sync_glass(
        hwnd_raw: isize,
        material: crate::theme::WindowMaterial,
        dark: bool,
        glass: Option<crate::look::LookGlass>,
        shape: Option<[f32; 4]>,
        radius_px: f32,
        with_shadow: bool,
    ) -> bool {
        if hwnd_raw == 0 {
            return false;
        }
        unsafe {
            let dark_val: u32 = if dark { 1 } else { 0 };
            let _ = DwmSetWindowAttribute(
                HWND(hwnd_raw as *mut _),
                DWMWINDOWATTRIBUTE(DWMWA_USE_IMMERSIVE_DARK_MODE_ID),
                &dark_val as *const u32 as *const _,
                4,
            );
        }
        match material {
            crate::theme::WindowMaterial::Glass | crate::theme::WindowMaterial::Acrylic => {
                if material == crate::theme::WindowMaterial::Glass {
                    let g = glass.unwrap_or_default();
                    rf_glass::set_look(rf_glass::LookParams {
                        frost: g.frost.min(100) as f32,
                        tint: g.tint.min(100) as f32,
                        refraction: g.refraction.min(100) as f32,
                        saturation: g.saturation.min(100) as f32,
                    });
                    rf_glass::set_effects(hwnd_raw, rf_glass::GlassEffects::default());
                } else {
                    rf_glass::set_effects(
                        hwnd_raw,
                        rf_glass::GlassEffects {
                            acrylic: 1.0,
                            ..Default::default()
                        },
                    );
                }

                let opts = rf_glass::GlassOptions {
                    dark,
                    radius_px: Some(radius_px.max(0.0)),
                    cut_corners: true,
                    shape,
                    shadow: if with_shadow {
                        Some(rf_glass::Shadow::SOFT)
                    } else {
                        None
                    },
                    notch_ear: None,
                };

                match rf_glass::state(hwnd_raw) {
                    rf_glass::GlassState::Off => {
                        if rf_glass::attach_with(hwnd_raw, opts) {
                            rf_glass::shown(hwnd_raw);
                            true
                        } else {
                            false
                        }
                    }
                    rf_glass::GlassState::Starting | rf_glass::GlassState::Running => {
                        rf_glass::set_options(hwnd_raw, opts);
                        true
                    }
                    rf_glass::GlassState::Failed(_) => {
                        rf_glass::detach(hwnd_raw);
                        false
                    }
                }
            }
            _ => {
                if rf_glass::state(hwnd_raw) != rf_glass::GlassState::Off {
                    rf_glass::detach(hwnd_raw);
                }
                false
            }
        }
    }

    pub fn detach_glass(hwnd_raw: isize) {
        if hwnd_raw != 0 && rf_glass::state(hwnd_raw) != rf_glass::GlassState::Off {
            rf_glass::detach(hwnd_raw);
        }
    }

    pub const SHOW_EVENT_NAME: &str = "Local\\HyperGit_Show_Event";

    pub fn signal_existing_show() {
        let wide: Vec<u16> = OsStr::new(SHOW_EVENT_NAME).encode_wide().chain(Some(0)).collect();
        unsafe {
            if let Ok(h) = OpenEventW(EVENT_MODIFY_STATE, false, PCWSTR(wide.as_ptr())) {
                let _ = SetEvent(h);
                let _ = CloseHandle(h);
            }
        }
    }

    pub fn spawn_show_event_listener(stop: std::sync::Arc<AtomicBool>, on_show: impl Fn() + Send + 'static) {
        thread::spawn(move || {
            let wide: Vec<u16> = OsStr::new(SHOW_EVENT_NAME).encode_wide().chain(Some(0)).collect();
            unsafe {
                let Ok(ev) = CreateEventW(None, false, false, PCWSTR(wide.as_ptr())) else {
                    return;
                };
                while !stop.load(Ordering::Relaxed) {
                    if WaitForSingleObject(ev, 200) == WAIT_OBJECT_0 {
                        on_show();
                    }
                }
                let _ = CloseHandle(ev);
            }
        });
    }

    pub struct SingleInstance {
        _handle: HANDLE,
        pub is_first: bool,
    }

    impl SingleInstance {
        pub fn acquire(name: &str) -> Self {
            let wide: Vec<u16> = OsStr::new(name).encode_wide().chain(Some(0)).collect();
            unsafe {
                let h = CreateMutexW(None, false, PCWSTR(wide.as_ptr())).unwrap_or_default();
                let already = GetLastError() == ERROR_ALREADY_EXISTS;
                Self { _handle: h, is_first: !already }
            }
        }
    }

    impl Drop for SingleInstance {
        fn drop(&mut self) {
            if !self._handle.is_invalid() && !self._handle.0.is_null() {
                unsafe {
                    let _ = CloseHandle(self._handle);
                }
            }
        }
    }

    pub fn primary_work_area() -> (i32, i32, i32, i32) {
        unsafe {
            let mut r = RECT::default();
            if SystemParametersInfoW(SPI_GETWORKAREA, 0, Some(&mut r as *mut _ as *mut _), Default::default()).is_ok()
                && r.right > r.left
                && r.bottom > r.top
            {
                return (r.left, r.top, r.right, r.bottom);
            }
            (0, 0, 1920, 1080)
        }
    }

    /// Returns the work area `(left, top, right, bottom)` of the monitor containing `(x, y)`.
    pub fn work_area_for_point(x: i32, y: i32) -> (i32, i32, i32, i32) {
        unsafe {
            let hmon = MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST);
            let mut mi = MONITORINFO {
                cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if GetMonitorInfoW(hmon, &mut mi).as_bool() && mi.rcWork.right > mi.rcWork.left && mi.rcWork.bottom > mi.rcWork.top {
                return (mi.rcWork.left, mi.rcWork.top, mi.rcWork.right, mi.rcWork.bottom);
            }
        }
        primary_work_area()
    }

    /// Compute exact window top-left `(win_x, win_y)` and orb anchor `(orb_cx, orb_cy)` in logical px
    /// inside the window for any dock mode, guaranteeing 0px gap on Right / Left / Top edges and
    /// keeping expanded panels 100% onscreen on any monitor resolution.
    pub fn compute_dock_layout(
        dock: DockMode,
        dock_frac: f32,
        float_x: i32,
        float_y: i32,
        wa: (i32, i32, i32, i32),
        win_w: i32,
        win_h: i32,
        scale: f32,
    ) -> (i32, i32, f32, f32) {
        let (wa_l, wa_t, wa_r, wa_b) = wa;
        let wa_w = (wa_r - wa_l).max(win_w);
        let wa_h = (wa_b - wa_t).max(win_h);
        let sc = scale.max(0.5);
        match dock {
            DockMode::Right => {
                let win_x = wa_r - win_w;
                let cy = wa_t + (wa_h as f32 * dock_frac.clamp(0.05, 0.95)).round() as i32;
                let win_y = (cy - win_h / 2).clamp(wa_t, (wa_b - win_h).max(wa_t));
                let pad = (76.0 * sc) as i32;
                let orb_cy = (cy - win_y).clamp(pad, (win_h - pad).max(pad)) as f32 / sc;
                (win_x, win_y, win_w as f32 / sc, orb_cy)
            }
            DockMode::Left => {
                let win_x = wa_l;
                let cy = wa_t + (wa_h as f32 * dock_frac.clamp(0.05, 0.95)).round() as i32;
                let win_y = (cy - win_h / 2).clamp(wa_t, (wa_b - win_h).max(wa_t));
                let pad = (76.0 * sc) as i32;
                let orb_cy = (cy - win_y).clamp(pad, (win_h - pad).max(pad)) as f32 / sc;
                (win_x, win_y, 0.0, orb_cy)
            }
            DockMode::Top => {
                let win_y = wa_t;
                let cx = wa_l + (wa_w as f32 * dock_frac.clamp(0.06, 0.94)).round() as i32;
                let win_x = (cx - win_w / 2).clamp(wa_l, (wa_r - win_w).max(wa_l));
                let pad = (96.0 * sc) as i32;
                let orb_cx = (cx - win_x).clamp(pad, (win_w - pad).max(pad)) as f32 / sc;
                (win_x, win_y, orb_cx, 0.0)
            }
            DockMode::Float => {
                let margin = (34.0 * sc) as i32;
                let fx = if float_x < -90000 { (wa_l + wa_r) / 2 } else { float_x }.clamp(wa_l + margin, wa_r - margin);
                let fy = if float_y < -90000 { (wa_t + wa_b) / 2 } else { float_y }.clamp(wa_t + margin, wa_b - margin);
                let win_x = (fx - win_w / 2).clamp(wa_l, (wa_r - win_w).max(wa_l));
                let win_y = (fy - win_h / 2).clamp(wa_t, (wa_b - win_h).max(wa_t));
                let orb_cx = (fx - win_x) as f32 / sc;
                let orb_cy = (fy - win_y) as f32 / sc;
                (win_x, win_y, orb_cx, orb_cy)
            }
        }
    }

    /// Windows' own app-mode (`AppsUseLightTheme`) so RustyFiles' `theme = "system"` resolves 1:1.
    pub fn apps_use_light_theme() -> bool {
        unsafe {
            let key_w: Vec<u16> = OsStr::new(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
                .encode_wide()
                .chain(Some(0))
                .collect();
            let val_w: Vec<u16> = OsStr::new("AppsUseLightTheme").encode_wide().chain(Some(0)).collect();
            let mut hkey = Default::default();
            if RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(key_w.as_ptr()), Some(0), KEY_READ, &mut hkey).is_err() {
                return false;
            }
            let mut data = 0u32;
            let mut sz = 4u32;
            let ok = RegQueryValueExW(
                hkey,
                PCWSTR(val_w.as_ptr()),
                None,
                None,
                Some(&mut data as *mut u32 as *mut u8),
                Some(&mut sz),
            )
            .is_ok();
            let _ = RegCloseKey(hkey);
            ok && data != 0
        }
    }

    pub fn is_left_mouse_down() -> bool {
        unsafe { (GetAsyncKeyState(VK_LBUTTON.0 as i32) as u16) & 0x8000 != 0 }
    }

    enum WinCmd {
        InitIsland { hwnd: isize, dock: DockMode, dock_frac: f32, dock_mon_x: i32, dock_mon_y: i32, float_x: i32, float_y: i32 },
        ResizeAndDock { hwnd: isize, dock: DockMode, dock_frac: f32, dock_mon_x: i32, dock_mon_y: i32, float_x: i32, float_y: i32, phys_w: i32, phys_h: i32 },
        InitPopup { hwnd: isize, center_x: i32, center_y: i32, logical_w: f32, logical_h: f32, scale: f32 },
        InitModal { hwnd: isize, center_x: i32, center_y: i32, logical_w: f32, logical_h: f32, scale: f32 },
        Move { hwnd: isize, x: i32, y: i32 },
        SetRegion { hwnd: isize, left: i32, top: i32, right: i32, bottom: i32, radius: i32 },
        SetEmptyRegion { hwnd: isize },
        ClearRegion { hwnd: isize, activate: bool },
        SetPopupInteractive { hwnd: isize, interactive: bool },
    }

    fn worker() -> &'static Sender<WinCmd> {
        static TX: OnceLock<Sender<WinCmd>> = OnceLock::new();
        TX.get_or_init(|| {
            let (tx, rx) = channel::<WinCmd>();
            thread::spawn(move || {
                while let Ok(first) = rx.recv() {
                    // Coalesce burst Move & ResizeAndDock commands so rapid drags stay ultra-crisp!
                    let mut cmd = first;
                    if matches!(cmd, WinCmd::Move { .. }) {
                        while let Ok(next) = rx.try_recv() {
                            if matches!(next, WinCmd::Move { .. }) {
                                cmd = next;
                            } else {
                                exec_win_cmd(cmd);
                                cmd = next;
                                break;
                            }
                        }
                    }
                    if matches!(cmd, WinCmd::ResizeAndDock { .. }) {
                        while let Ok(next) = rx.try_recv() {
                            if matches!(next, WinCmd::ResizeAndDock { .. }) {
                                cmd = next;
                            } else {
                                exec_win_cmd(cmd);
                                cmd = next;
                                break;
                            }
                        }
                    }
                    exec_win_cmd(cmd);
                }
            });
            tx
        })
    }

    fn exec_win_cmd(cmd: WinCmd) {
        match cmd {
            WinCmd::InitIsland { hwnd, dock, dock_frac, dock_mon_x, dock_mon_y, float_x, float_y } => {
                init_island_sync(hwnd, dock, dock_frac, dock_mon_x, dock_mon_y, float_x, float_y);
            }
            WinCmd::ResizeAndDock { hwnd, dock, dock_frac, dock_mon_x, dock_mon_y, float_x, float_y, phys_w, phys_h } => {
                if hwnd != 0 {
                    unsafe {
                        let wa = if dock == DockMode::Float && float_x > -90000 && float_y > -90000 {
                            work_area_for_point(float_x, float_y)
                        } else if dock != DockMode::Float && dock_mon_x > -90000 && dock_mon_y > -90000 {
                            work_area_for_point(dock_mon_x, dock_mon_y)
                        } else {
                            primary_work_area()
                        };
                        let max_w = (wa.2 - wa.0 - 16).max(320);
                        let max_h = (wa.3 - wa.1 - 16).max(360);
                        let tw = phys_w.clamp(320, max_w);
                        let th = phys_h.clamp(360, max_h);
                        let (wx, wy, _, _) = compute_dock_layout(dock, dock_frac, float_x, float_y, wa, tw, th, 1.0);
                        let _ = SetWindowPos(HWND(hwnd as *mut _), Some(HWND_TOPMOST), wx, wy, tw, th, SWP_NOACTIVATE | SWP_FRAMECHANGED);
                    }
                }
            }
            WinCmd::InitPopup { hwnd, center_x, center_y, logical_w, logical_h, scale } => {
                init_popup_sync(hwnd, center_x, center_y, logical_w, logical_h, scale);
            }
            WinCmd::InitModal { hwnd, center_x, center_y, logical_w, logical_h, scale } => {
                init_modal_sync(hwnd, center_x, center_y, logical_w, logical_h, scale);
            }
            WinCmd::Move { hwnd, x, y } => {
                if hwnd != 0 {
                    unsafe {
                        let _ = SetWindowPos(
                            HWND(hwnd as *mut _),
                            None,
                            x,
                            y,
                            0,
                            0,
                            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                        );
                    }
                }
            }
            WinCmd::SetRegion { hwnd, left, top, right, bottom, radius } => {
                if hwnd != 0 {
                    unsafe {
                        let diam = (radius * 2).max(2);
                        let hrgn = CreateRoundRectRgn(left, top, right, bottom, diam, diam);
                        let _ = SetWindowRgn(HWND(hwnd as *mut _), Some(hrgn), true);
                    }
                }
            }
            WinCmd::SetEmptyRegion { hwnd } => {
                if hwnd != 0 {
                    unsafe {
                        let hrgn = CreateRectRgn(0, 0, 0, 0);
                        let _ = SetWindowRgn(HWND(hwnd as *mut _), Some(hrgn), true);
                    }
                }
            }
            WinCmd::ClearRegion { hwnd, activate } => {
                if hwnd != 0 {
                    unsafe {
                        let h = HWND(hwnd as *mut _);
                        let _ = SetWindowRgn(h, Option::<HRGN>::None, true);
                        if activate {
                            let _ = SetForegroundWindow(h);
                        }
                    }
                }
            }
            WinCmd::SetPopupInteractive { hwnd, interactive } => {
                if hwnd != 0 {
                    unsafe {
                        let h = HWND(hwnd as *mut _);
                        let ex = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32;
                        let new_ex = if interactive {
                            ex & !WS_EX_NOACTIVATE.0
                        } else {
                            ex | WS_EX_NOACTIVATE.0
                        };
                        if new_ex != ex {
                            SetWindowLongPtrW(h, GWL_EXSTYLE, new_ex as isize);
                            let _ = SetWindowPos(
                                h,
                                Some(HWND_TOPMOST),
                                0,
                                0,
                                0,
                                0,
                                SWP_NOMOVE
                                    | SWP_NOSIZE
                                    | SWP_FRAMECHANGED
                                    | if interactive { Default::default() } else { SWP_NOACTIVATE },
                            );
                        }
                        if interactive {
                            let _ = SetForegroundWindow(h);
                        }
                    }
                }
            }
        }
    }

    /// Exact RustyFiles borderless island recipe:
    /// strips `WS_CAPTION | WS_BORDER | WS_DLGFRAME | WS_THICKFRAME` in favor of pure `WS_POPUP`,
    /// disables DWM border/corners/shadow, triggers a real `WM_SIZE` so rf-gpui's D3D11 swapchain
    /// spans 100% of the window rect (0px gap on Right / Left / Top edges!), and positions at the
    /// saved dock slot. Does NOT set `WS_EX_NOACTIVATE` so inputs accept typing natively.
    fn init_island_sync(hwnd_raw: isize, dock: DockMode, dock_frac: f32, dock_mon_x: i32, dock_mon_y: i32, float_x: i32, float_y: i32) {
        if hwnd_raw == 0 {
            return;
        }
        unsafe {
            let h = HWND(hwnd_raw as *mut _);

            let frame_bits = WS_CAPTION.0
                | WS_BORDER.0
                | WS_DLGFRAME.0
                | WS_THICKFRAME.0
                | WS_SYSMENU.0
                | WS_MINIMIZEBOX.0
                | WS_MAXIMIZEBOX.0;
            let st = GetWindowLongPtrW(h, GWL_STYLE) as u32;
            let new_st = (st & !frame_bits) | WS_POPUP.0 | WS_CLIPSIBLINGS.0;

            let ex = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32;
            let new_ex = (ex | WS_EX_TOOLWINDOW.0 | WS_EX_TOPMOST.0) & !(WS_EX_APPWINDOW.0 | WS_EX_WINDOWEDGE.0);

            let (old_wl, old_wt, old_wr, old_wb) = window_rect(hwnd_raw);
            let old_w = (old_wr - old_wl).max(300);
            let old_h = (old_wb - old_wt).max(400);
            let (il, it, ir, ib) = client_insets(hwnd_raw);
            let target_w = (old_w - il - ir).max(300);
            let target_h = (old_h - it - ib).max(400);

            if new_st != st || new_ex != ex {
                let was_vis = IsWindowVisible(h).as_bool();
                if was_vis {
                    let _ = ShowWindow(h, SW_HIDE);
                }
                if new_st != st {
                    SetWindowLongPtrW(h, GWL_STYLE, new_st as isize);
                }
                if new_ex != ex {
                    SetWindowLongPtrW(h, GWL_EXSTYLE, new_ex as isize);
                }
                let _ = SetWindowPos(
                    h,
                    None,
                    0,
                    0,
                    0,
                    0,
                    SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                );
                if was_vis {
                    let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
                }
            }

            let cls = GetClassLongPtrW(h, GCL_STYLE);
            if (cls as u32) & CS_DROPSHADOW.0 != 0 {
                SetClassLongPtrW(h, GCL_STYLE, ((cls as u32) & !CS_DROPSHADOW.0) as isize);
            }

            let set_u32 = |attr: i32, val: u32| {
                let _ = DwmSetWindowAttribute(h, DWMWINDOWATTRIBUTE(attr), &val as *const u32 as *const _, 4);
            };
            set_u32(DWMWA_WINDOW_CORNER_PREFERENCE_ID, DWMWCP_DONOTROUND.0 as u32);
            set_u32(DWMWA_BORDER_COLOR_ID, DWMWA_COLOR_NONE);
            set_u32(DWMWA_NCRENDERING_POLICY_ID, DWMNCRP_DISABLED.0 as u32);
            set_u32(DWMWA_EXCLUDED_FROM_PEEK_ID, 1);

            let wa = if dock == DockMode::Float && float_x > -90000 && float_y > -90000 {
                work_area_for_point(float_x, float_y)
            } else if dock != DockMode::Float && dock_mon_x > -90000 && dock_mon_y > -90000 {
                work_area_for_point(dock_mon_x, dock_mon_y)
            } else {
                primary_work_area()
            };
            let (wx, wy, _, _) = compute_dock_layout(dock, dock_frac, float_x, float_y, wa, target_w, target_h, 1.0);
            if target_w == old_w && target_h == old_h {
                let _ = SetWindowPos(h, Some(HWND_TOPMOST), wx, wy, target_w - 1, target_h, SWP_NOACTIVATE | SWP_FRAMECHANGED);
            }
            let _ = SetWindowPos(h, Some(HWND_TOPMOST), wx, wy, target_w, target_h, SWP_NOACTIVATE | SWP_FRAMECHANGED);
        }
    }

    fn client_insets(hwnd_raw: isize) -> (i32, i32, i32, i32) {
        if hwnd_raw == 0 {
            return (0, 0, 0, 0);
        }
        unsafe {
            let h = HWND(hwnd_raw as *mut _);
            let mut wr = RECT::default();
            let mut cr = RECT::default();
            let mut pt = POINT::default();
            if GetWindowRect(h, &mut wr).is_err()
                || GetClientRect(h, &mut cr).is_err()
                || !ClientToScreen(h, &mut pt).as_bool()
            {
                return (0, 0, 0, 0);
            }
            let left = (pt.x - wr.left).max(0);
            let top = (pt.y - wr.top).max(0);
            let right = (wr.right - (pt.x + cr.right)).max(0);
            let bottom = (wr.bottom - (pt.y + cr.bottom)).max(0);
            (left, top, right, bottom)
        }
    }

    /// Configure a centered borderless topmost hold-to-preview popup with `WS_EX_NOACTIVATE`
    /// so it NEVER steals focus from the held button on the main HyperGit island.
    pub fn init_popup_sync(hwnd_raw: isize, center_x: i32, center_y: i32, logical_w: f32, logical_h: f32, scale: f32) {
        if hwnd_raw == 0 {
            return;
        }
        unsafe {
            let h = HWND(hwnd_raw as *mut _);
            let frame_bits = WS_CAPTION.0
                | WS_BORDER.0
                | WS_DLGFRAME.0
                | WS_THICKFRAME.0
                | WS_SYSMENU.0
                | WS_MINIMIZEBOX.0
                | WS_MAXIMIZEBOX.0;
            let st = GetWindowLongPtrW(h, GWL_STYLE) as u32;
            let new_st = (st & !frame_bits) | WS_POPUP.0 | WS_CLIPSIBLINGS.0;

            let ex = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32;
            let new_ex = (ex | WS_EX_TOOLWINDOW.0 | WS_EX_TOPMOST.0 | WS_EX_NOACTIVATE.0)
                & !(WS_EX_APPWINDOW.0 | WS_EX_WINDOWEDGE.0);

            if new_st != st {
                SetWindowLongPtrW(h, GWL_STYLE, new_st as isize);
            }
            if new_ex != ex {
                SetWindowLongPtrW(h, GWL_EXSTYLE, new_ex as isize);
            }

            let cls = GetClassLongPtrW(h, GCL_STYLE);
            if (cls as u32) & CS_DROPSHADOW.0 != 0 {
                SetClassLongPtrW(h, GCL_STYLE, ((cls as u32) & !CS_DROPSHADOW.0) as isize);
            }

            let set_u32 = |attr: i32, val: u32| {
                let _ = DwmSetWindowAttribute(h, DWMWINDOWATTRIBUTE(attr), &val as *const u32 as *const _, 4);
            };
            set_u32(DWMWA_WINDOW_CORNER_PREFERENCE_ID, DWMWCP_DONOTROUND.0 as u32);
            set_u32(DWMWA_BORDER_COLOR_ID, DWMWA_COLOR_NONE);
            set_u32(DWMWA_NCRENDERING_POLICY_ID, DWMNCRP_DISABLED.0 as u32);
            set_u32(DWMWA_EXCLUDED_FROM_PEEK_ID, 1);

            let (wa_l, wa_t, wa_r, wa_b) = work_area_for_point(center_x, center_y);
            let wa_w = (wa_r - wa_l).max(320);
            let wa_h = (wa_b - wa_t).max(240);
            let sc = scale.max(0.5);
            let tw = ((logical_w * sc).round() as i32).min(wa_w - 40).max(300);
            let th = ((logical_h * sc).round() as i32).min(wa_h - 40).max(220);
            let wx = wa_l + (wa_w - tw) / 2;
            let wy = wa_t + (wa_h - th) / 2;
            let _ = SetWindowPos(h, Some(HWND_TOPMOST), wx, wy, tw, th, SWP_NOACTIVATE | SWP_FRAMECHANGED);
        }
    }

    pub fn init_popup_async(hwnd_raw: isize, center_x: i32, center_y: i32, logical_w: f32, logical_h: f32, scale: f32) {
        let _ = worker().send(WinCmd::InitPopup { hwnd: hwnd_raw, center_x, center_y, logical_w, logical_h, scale });
    }

    /// Toggle a popup window between non-activating hold-preview mode and interactive pinned mode
    /// on the background Win32 worker thread so it never re-enters GPUI's `WndProc` synchronously.
    pub fn set_popup_interactive(hwnd_raw: isize, interactive: bool) {
        if hwnd_raw == 0 {
            return;
        }
        let _ = worker().send(WinCmd::SetPopupInteractive { hwnd: hwnd_raw, interactive });
    }

    /// Configure a centered borderless topmost interactive modal (e.g. Publish / Link Repo wizard).
    /// Intentionally omits `WS_EX_NOACTIVATE` and calls `SetForegroundWindow` so text inputs
    /// accept keyboard typing and Ctrl+V paste natively.
    pub fn init_modal_sync(hwnd_raw: isize, center_x: i32, center_y: i32, logical_w: f32, logical_h: f32, scale: f32) {
        if hwnd_raw == 0 {
            return;
        }
        unsafe {
            let h = HWND(hwnd_raw as *mut _);
            let frame_bits = WS_CAPTION.0
                | WS_BORDER.0
                | WS_DLGFRAME.0
                | WS_THICKFRAME.0
                | WS_SYSMENU.0
                | WS_MINIMIZEBOX.0
                | WS_MAXIMIZEBOX.0;
            let st = GetWindowLongPtrW(h, GWL_STYLE) as u32;
            let new_st = (st & !frame_bits) | WS_POPUP.0 | WS_CLIPSIBLINGS.0;

            let ex = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32;
            let new_ex = (ex | WS_EX_TOOLWINDOW.0 | WS_EX_TOPMOST.0)
                & !(WS_EX_APPWINDOW.0 | WS_EX_WINDOWEDGE.0 | WS_EX_NOACTIVATE.0);

            if new_st != st {
                SetWindowLongPtrW(h, GWL_STYLE, new_st as isize);
            }
            if new_ex != ex {
                SetWindowLongPtrW(h, GWL_EXSTYLE, new_ex as isize);
            }

            let cls = GetClassLongPtrW(h, GCL_STYLE);
            if (cls as u32) & CS_DROPSHADOW.0 != 0 {
                SetClassLongPtrW(h, GCL_STYLE, ((cls as u32) & !CS_DROPSHADOW.0) as isize);
            }

            let set_u32 = |attr: i32, val: u32| {
                let _ = DwmSetWindowAttribute(h, DWMWINDOWATTRIBUTE(attr), &val as *const u32 as *const _, 4);
            };
            set_u32(DWMWA_WINDOW_CORNER_PREFERENCE_ID, DWMWCP_DONOTROUND.0 as u32);
            set_u32(DWMWA_BORDER_COLOR_ID, DWMWA_COLOR_NONE);
            set_u32(DWMWA_NCRENDERING_POLICY_ID, DWMNCRP_DISABLED.0 as u32);
            set_u32(DWMWA_EXCLUDED_FROM_PEEK_ID, 1);

            let (wa_l, wa_t, wa_r, wa_b) = work_area_for_point(center_x, center_y);
            let wa_w = (wa_r - wa_l).max(320);
            let wa_h = (wa_b - wa_t).max(240);
            let sc = scale.max(0.5);
            let tw = ((logical_w * sc).round() as i32).min(wa_w - 40).max(320);
            let th = ((logical_h * sc).round() as i32).min(wa_h - 40).max(260);
            let wx = wa_l + (wa_w - tw) / 2;
            let wy = wa_t + (wa_h - th) / 2;
            let _ = SetWindowPos(h, Some(HWND_TOPMOST), wx, wy, tw, th, SWP_FRAMECHANGED);
            let _ = ShowWindow(h, SW_SHOWNORMAL);
            let _ = SetForegroundWindow(h);
        }
    }

    pub fn init_modal_async(hwnd_raw: isize, center_x: i32, center_y: i32, logical_w: f32, logical_h: f32, scale: f32) {
        let _ = worker().send(WinCmd::InitModal { hwnd: hwnd_raw, center_x, center_y, logical_w, logical_h, scale });
    }

    pub fn init_island_async(hwnd_raw: isize, dock: DockMode, dock_frac: f32, dock_mon_x: i32, dock_mon_y: i32, float_x: i32, float_y: i32) {
        let _ = worker().send(WinCmd::InitIsland { hwnd: hwnd_raw, dock, dock_frac, dock_mon_x, dock_mon_y, float_x, float_y });
    }

    #[allow(clippy::too_many_arguments)]
    pub fn resize_panel_async(hwnd_raw: isize, dock: DockMode, dock_frac: f32, dock_mon_x: i32, dock_mon_y: i32, float_x: i32, float_y: i32, logical_w: f32, logical_h: f32, scale: f32) {
        let sc = scale.max(0.5);
        let phys_w = (logical_w * sc).round() as i32;
        let phys_h = (logical_h * sc).round() as i32;
        let _ = worker().send(WinCmd::ResizeAndDock { hwnd: hwnd_raw, dock, dock_frac, dock_mon_x, dock_mon_y, float_x, float_y, phys_w, phys_h });
    }

    pub fn move_window_async(hwnd_raw: isize, x: i32, y: i32) {
        let _ = worker().send(WinCmd::Move { hwnd: hwnd_raw, x, y });
    }

    /// Clip the collapsed HWND tightly around the active island shape (Right pill / Left pill /
    /// Top Dynamic Island notch / Floating Circle / Dragging Orb) so everything outside passes
    /// OS clicks 100% natively to apps beneath with ZERO invisible borders!
    pub fn set_island_clip_async(
        hwnd_raw: isize,
        dock: DockMode,
        dragging: bool,
        notch_mode: bool,
        auto_hide: bool,
        auto_hide_invisible: bool,
        orb_cx_logical: f32,
        orb_cy_logical: f32,
        pill_h_logical: f32,
        scale: f32,
    ) {
        if !dragging && auto_hide && auto_hide_invisible && dock != DockMode::Float {
            let _ = worker().send(WinCmd::SetEmptyRegion { hwnd: hwnd_raw });
            return;
        }
        let (wl, wt, wr, wb) = window_rect(hwnd_raw);
        let win_w = wr - wl;
        let win_h = wb - wt;
        if win_w <= 0 || win_h <= 0 {
            return;
        }
        let (il, it, ir, ib) = client_insets(hwnd_raw);
        let cl_w = win_w - il - ir;
        let cl_h = win_h - it - ib;
        let sc = scale.max(0.5);

        let (left, top, right, bottom, radius) = if dragging {
            let diam = (196.0 * sc).round() as i32;
            let rad = (36.0 * sc).round() as i32;
            let cx = il + cl_w / 2;
            let cy = it + cl_h / 2;
            (cx - diam / 2, cy - diam / 2, cx + diam / 2, cy + diam / 2, rad)
        } else if auto_hide && dock != DockMode::Float {
            // Sleek 4px trigger sliver flush on docked edge (multi-monitor safe, zero click blocking!)
            let sliver = (4.0 * sc).round().max(3.0) as i32;
            match dock {
                DockMode::Right => {
                    let ph_l = if notch_mode { 104.0 } else { pill_h_logical + 16.0 };
                    let ph = (ph_l * sc).round() as i32;
                    let cy = it + (orb_cy_logical * sc).round() as i32;
                    let top = (cy - ph / 2).max(0);
                    let bottom = (top + ph).min(win_h);
                    ((il + cl_w - sliver).max(0), top, win_w, bottom, 2)
                }
                DockMode::Left => {
                    let ph_l = if notch_mode { 104.0 } else { pill_h_logical + 16.0 };
                    let ph = (ph_l * sc).round() as i32;
                    let cy = it + (orb_cy_logical * sc).round() as i32;
                    let top = (cy - ph / 2).max(0);
                    let bottom = (top + ph).min(win_h);
                    (0, top, (il + sliver).min(win_w), bottom, 2)
                }
                DockMode::Top => {
                    let pw = ((if notch_mode { 136.0 } else { 196.0 }) * sc).round() as i32;
                    let cx = il + (orb_cx_logical * sc).round() as i32;
                    let left = (cx - pw / 2).max(0);
                    let right = (left + pw).min(win_w);
                    (left, 0, right, (it + sliver).min(win_h), 2)
                }
                DockMode::Float => unreachable!(),
            }
        } else {
            let pad = 6;
            match dock {
                DockMode::Right => {
                    let pw = ((if notch_mode { 36.0 } else { 48.0 }) * sc).round() as i32 + pad;
                    let ph_l = if notch_mode { 104.0 } else { pill_h_logical + 16.0 };
                    let ph = (ph_l * sc).round() as i32 + pad * 2;
                    let rad = ((if notch_mode { 14.0 } else { 18.0 }) * sc).round().max(8.0) as i32 + pad;
                    let cy = it + (orb_cy_logical * sc).round() as i32;
                    let top = (cy - ph / 2).max(0);
                    let bottom = (top + ph).min(win_h);
                    ((il + cl_w - pw).max(0), top, win_w + rad, bottom, rad)
                }
                DockMode::Left => {
                    let pw = ((if notch_mode { 36.0 } else { 48.0 }) * sc).round() as i32 + pad;
                    let ph_l = if notch_mode { 104.0 } else { pill_h_logical + 16.0 };
                    let ph = (ph_l * sc).round() as i32 + pad * 2;
                    let rad = ((if notch_mode { 14.0 } else { 18.0 }) * sc).round().max(8.0) as i32 + pad;
                    let cy = it + (orb_cy_logical * sc).round() as i32;
                    let top = (cy - ph / 2).max(0);
                    let bottom = (top + ph).min(win_h);
                    (-rad, top, (il + pw).min(win_w), bottom, rad)
                }
                DockMode::Top => {
                    let pw = ((if notch_mode { 136.0 } else { 196.0 }) * sc).round() as i32 + pad * 2;
                    let ph = ((if notch_mode { 38.0 } else { 48.0 }) * sc).round() as i32 + pad;
                    let rad = ((if notch_mode { 15.0 } else { 20.0 }) * sc).round().max(10.0) as i32 + pad;
                    let cx = il + (orb_cx_logical * sc).round() as i32;
                    let left = (cx - pw / 2).max(0);
                    let right = (left + pw).min(win_w);
                    (left, -rad, right, (it + ph).min(win_h), rad)
                }
                DockMode::Float => {
                    let diam = ((if notch_mode { 56.0 } else { 70.0 }) * sc).round() as i32 + pad * 2;
                    let rad = diam / 2;
                    let cx = il + (orb_cx_logical * sc).round() as i32;
                    let cy = it + (orb_cy_logical * sc).round() as i32;
                    ((cx - rad).max(0), (cy - rad).max(0), (cx + rad).min(win_w), (cy + rad).min(win_h), rad)
                }
            }
        };
        let _ = worker().send(WinCmd::SetRegion { hwnd: hwnd_raw, left, top, right, bottom, radius });
    }

    /// Clip a fixed max-canvas HWND tightly around the settled expanded capsule (+ shadow margin)
    /// while extending flush to the docked screen edge so clicks outside pass straight through and
    /// zero swapchain resize/flicker ever occurs when resizing panel width/height.
    pub fn set_expanded_clip_async(
        hwnd_raw: isize,
        dock: DockMode,
        cap_left: f32,
        cap_top: f32,
        cur_w: f32,
        cur_h: f32,
        scale: f32,
    ) {
        let (wl, wt, wr, wb) = window_rect(hwnd_raw);
        let win_w = wr - wl;
        let win_h = wb - wt;
        if win_w <= 0 || win_h <= 0 {
            return;
        }
        let (il, it, _, _) = client_insets(hwnd_raw);
        let sc = scale.max(0.5);
        let pad = (24.0 * sc).round() as i32;
        let rad = (26.0 * sc).round() as i32;
        let mut left = il + (cap_left * sc).round() as i32 - pad;
        let mut top = it + (cap_top * sc).round() as i32 - pad;
        let mut right = il + ((cap_left + cur_w) * sc).round() as i32 + pad;
        let mut bottom = it + ((cap_top + cur_h) * sc).round() as i32 + pad;
        match dock {
            DockMode::Right => right = win_w + rad,
            DockMode::Left => left = -rad,
            DockMode::Top => top = -rad,
            DockMode::Float => {}
        }
        left = left.max(-rad);
        top = top.max(-rad);
        right = right.min(win_w + rad);
        bottom = bottom.min(win_h + rad);
        let _ = worker().send(WinCmd::SetRegion { hwnd: hwnd_raw, left, top, right, bottom, radius: rad });
    }

    /// Expose the full transparent DirectComposition canvas during morph & expanded state (0ms, no hitch!).
    pub fn clear_clip_async(hwnd_raw: isize, activate: bool) {
        let _ = worker().send(WinCmd::ClearRegion { hwnd: hwnd_raw, activate });
    }

    pub fn cursor_pos() -> (i32, i32) {
        unsafe {
            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            (pt.x, pt.y)
        }
    }

    pub fn window_rect(hwnd_raw: isize) -> (i32, i32, i32, i32) {
        if hwnd_raw == 0 {
            return (0, 0, 0, 0);
        }
        unsafe {
            let mut r = RECT::default();
            let _ = GetWindowRect(HWND(hwnd_raw as *mut _), &mut r);
            (r.left, r.top, r.right, r.bottom)
        }
    }

    pub fn spawn_hotkey(stop: std::sync::Arc<AtomicBool>, on_toggle: impl Fn() + Send + 'static) {
        thread::spawn(move || unsafe {
            let id = 0x4847_i32; // 'HG'
            let vk_g = 0x47_u32;
            if RegisterHotKey(None, id, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, vk_g).is_err() {
                return;
            }
            let mut msg = MSG::default();
            while !stop.load(Ordering::Relaxed) {
                while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                    if msg.message == WM_HOTKEY && msg.wParam.0 as i32 == id {
                        on_toggle();
                    }
                    let _ = LPARAM(0);
                }
                thread::sleep(Duration::from_millis(16));
            }
            let _ = UnregisterHotKey(None, id);
        });
    }

    pub fn open_terminal(dir: &str) -> bool {
        if dir.is_empty() {
            return false;
        }
        if Command::new("wt.exe")
            .args(["-d", dir])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .is_ok()
        {
            return true;
        }
        Command::new("powershell.exe")
            .args(["-NoExit", "-Command", &format!("Set-Location -LiteralPath '{}'", dir.replace('\'', "''"))])
            .current_dir(dir)
            .spawn()
            .is_ok()
    }

    pub fn open_folder(dir: &str) -> bool {
        if dir.is_empty() {
            return false;
        }
        Command::new("explorer.exe").arg(dir).spawn().is_ok()
    }

    /// Launch an HTTP(S) URL in the default browser off the GPUI UI thread so `ShellExecuteW`'s
    /// internal COM/message pump can never re-enter GPUI's `WndProc` while an entity is borrowed.
    pub fn open_url(url: &str) -> bool {
        let u = url.trim();
        if !(u.starts_with("https://") || u.starts_with("http://")) {
            return false;
        }
        let owned = u.to_string();
        thread::spawn(move || {
            let verb: Vec<u16> = OsStr::new("open").encode_wide().chain(Some(0)).collect();
            let target: Vec<u16> = OsStr::new(&owned).encode_wide().chain(Some(0)).collect();
            unsafe {
                let _ = ShellExecuteW(
                    None,
                    PCWSTR(verb.as_ptr()),
                    PCWSTR(target.as_ptr()),
                    None,
                    None,
                    SW_SHOWNORMAL,
                );
            }
        });
        true
    }

    const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
    const RUN_VAL: &str = "HyperGitNative";

    pub fn is_autostart_enabled() -> bool {
        unsafe {
            let key_w: Vec<u16> = OsStr::new(RUN_KEY).encode_wide().chain(Some(0)).collect();
            let val_w: Vec<u16> = OsStr::new(RUN_VAL).encode_wide().chain(Some(0)).collect();
            let mut hkey = Default::default();
            if RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(key_w.as_ptr()), Some(0), KEY_READ, &mut hkey).is_err() {
                return false;
            }
            let mut sz = 0u32;
            let ok = RegQueryValueExW(hkey, PCWSTR(val_w.as_ptr()), None, None, None, Some(&mut sz)).is_ok() && sz > 0;
            let _ = RegCloseKey(hkey);
            ok
        }
    }

    pub fn set_autostart(enabled: bool) -> bool {
        unsafe {
            let key_w: Vec<u16> = OsStr::new(RUN_KEY).encode_wide().chain(Some(0)).collect();
            let val_w: Vec<u16> = OsStr::new(RUN_VAL).encode_wide().chain(Some(0)).collect();
            let mut hkey = Default::default();
            if RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(key_w.as_ptr()), Some(0), KEY_SET_VALUE, &mut hkey).is_err() {
                return false;
            }
            let ok = if enabled {
                if let Ok(exe) = std::env::current_exe() {
                    let cmd = format!("\"{}\" --hidden", exe.to_string_lossy());
                    let data: Vec<u16> = OsStr::new(&cmd).encode_wide().chain(Some(0)).collect();
                    let bytes = std::slice::from_raw_parts(data.as_ptr() as *const u8, data.len() * 2);
                    RegSetValueExW(hkey, PCWSTR(val_w.as_ptr()), Some(0), REG_SZ, Some(bytes)).is_ok()
                } else {
                    false
                }
            } else {
                let _ = RegDeleteValueW(hkey, PCWSTR(val_w.as_ptr()));
                true
            };
            let _ = RegCloseKey(hkey);
            ok
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use std::time::{SystemTime, UNIX_EPOCH};

        #[test]
        fn single_instance_releases_mutex_on_drop() {
            let nanos = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
            let name = format!("Local\\HyperGit_Test_Mutex_{nanos}");

            let first = SingleInstance::acquire(&name);
            assert!(first.is_first, "first acquire must succeed");

            let second = SingleInstance::acquire(&name);
            assert!(!second.is_first, "second concurrent acquire must report existing");
            drop(second);

            // Re-acquiring while `first` is alive must still report existing
            let third = SingleInstance::acquire(&name);
            assert!(!third.is_first);
            drop(third);

            // Once `first` drops, CloseHandle frees the mutex so re-acquire succeeds
            drop(first);
            let after_drop = SingleInstance::acquire(&name);
            assert!(after_drop.is_first, "acquire after all handles dropped must succeed");
        }
    }
}
