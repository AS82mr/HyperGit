#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use futures::StreamExt as _;
use futures::channel::mpsc;
use gpui_kit::*;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

mod auth;
mod config;
mod diff_popup;
mod git;
mod hub_client;
mod look;
mod publish_popup;
mod spring;
mod theme;
mod tracker;
mod view;
mod win;

use config::DockMode;

const PANEL_LOGICAL_W: f32 = 452.0;
const PANEL_LOGICAL_H: f32 = 810.0;
const SNAP_THRESHOLD_PX: i32 = 54;

#[derive(Clone, Debug)]
pub enum HostCmd {
    Toggle,
    Expand(bool),
}

fn main() {
    std::panic::set_hook(Box::new(|info| {
        if let Some(dir) = dirs::config_dir() {
            let p = dir.join("hypergit").join("crash.log");
            if let Some(parent) = p.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let bt = std::backtrace::Backtrace::force_capture();
            use std::io::Write;
            if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&p) {
                let _ = writeln!(f, "=== HyperGit panic ===\n{info}\n{bt}\n");
            }
        }
    }));

    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!("hypergit {}", config::CURRENT_VERSION);
        return;
    }
    if args.iter().any(|a| a == "--uninstall") {
        let _ = win::platform::set_autostart(false);
        return;
    }
    // Parse --theme and --lang from rustyfiles (unknown args are silently ignored).
    look::init_cli(look::parse_cli_args(&args));

    let config_override = args
        .windows(2)
        .find(|w| w[0] == "--config")
        .map(|w| w[1].clone());
    if let Some(ref cfg_p) = config_override {
        config::set_override_path(std::path::PathBuf::from(cfg_p));
    }

    let wait_pid = args.iter().any(|a| a == "--wait-pid");
    let start_hidden = args.iter().any(|a| a == "--hidden");
    let start_expanded = !start_hidden || args.iter().any(|a| a == "--show" || a == "--accounts");
    let start_accounts = args.iter().any(|a| a == "--accounts");
    let initial_path = args
        .windows(2)
        .find(|w| w[0] == "--path")
        .map(|w| w[1].clone())
        .unwrap_or_default();

    let mutex_name = if let Some(ref cfg_p) = config_override {
        let h = config::sha256_bytes(cfg_p.as_bytes());
        format!("Local\\HyperGit_Cfg_{}", &h[..12])
    } else {
        "Local\\HyperGit_Native_GPUI".to_string()
    };

    let _instance = if wait_pid {
        let mut acquired = None;
        for _ in 0..60 {
            let inst = win::platform::SingleInstance::acquire(&mutex_name);
            if inst.is_first {
                acquired = Some(inst);
                break;
            }
            drop(inst);
            std::thread::sleep(Duration::from_millis(100));
        }
        match acquired {
            Some(inst) => inst,
            None => return,
        }
    } else {
        let inst = win::platform::SingleInstance::acquire(&mutex_name);
        if !inst.is_first {
            if !start_hidden {
                win::platform::signal_existing_show();
            }
            return;
        }
        inst
    };

    let initial_cfg = config::load();
    let initial_dock = initial_cfg.dock();
    let initial_frac = initial_cfg.dock_pos_frac;
    let initial_mx = initial_cfg.dock_mon_x;
    let initial_my = initial_cfg.dock_mon_y;
    let initial_fx = initial_cfg.float_x;
    let initial_fy = initial_cfg.float_y;

    let (cmd_tx, mut cmd_rx) = mpsc::unbounded::<HostCmd>();
    let stop = Arc::new(AtomicBool::new(false));

    let hk_tx = cmd_tx.clone();
    win::platform::spawn_hotkey(stop.clone(), move || {
        let _ = hk_tx.unbounded_send(HostCmd::Toggle);
    });
    let show_tx = cmd_tx.clone();
    win::platform::spawn_show_event_listener(stop.clone(), move || {
        let _ = show_tx.unbounded_send(HostCmd::Expand(true));
    });

    gpui_kit::application()
        .with_assets(gpui_kit::assets::AllAssets)
        .run(move |cx| {
            gpui_kit::init(cx);
            view::bind_keys(cx);

            let bounds = if let Some(d) = cx.displays().first() {
                let b = d.bounds();
                let w = px(PANEL_LOGICAL_W);
                let h = px(PANEL_LOGICAL_H.min(f32::from(b.size.height) - 40.0));
                let x = match initial_dock {
                    DockMode::Left => b.origin.x,
                    DockMode::Top | DockMode::Float => b.origin.x + (b.size.width - w) * 0.5,
                    DockMode::Right => b.origin.x + b.size.width - w,
                };
                let y = match initial_dock {
                    DockMode::Top => b.origin.y,
                    _ => b.origin.y + (b.size.height - h) * 0.5,
                };
                Bounds::new(point(x, y), size(w, h))
            } else {
                Bounds::new(point(px(1200.0), px(100.0)), size(px(PANEL_LOGICAL_W), px(PANEL_LOGICAL_H)))
            };

            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                kind: WindowKind::PopUp,
                window_background: WindowBackgroundAppearance::Transparent,
                titlebar: None,
                is_movable: false,
                is_resizable: false,
                is_minimizable: false,
                focus: start_expanded,
                show: true,
                // Disable GPUI's default 30 FPS inactive-window throttle so hover animations run at 240 Hz!
                inactive_frame_interval: None,
                low_power_frame_interval: None,
                thermal_frame_interval: None,
                app_id: Some("HyperGit".into()),
                ..Default::default()
            };

            let view_slot: std::rc::Rc<std::cell::RefCell<Option<Entity<view::HyperGitView>>>> =
                std::rc::Rc::new(std::cell::RefCell::new(None));
            let view_slot_open = view_slot.clone();
            let main_win_id: std::rc::Rc<std::cell::Cell<Option<WindowId>>> =
                std::rc::Rc::new(std::cell::Cell::new(None));
            let main_win_id_open = main_win_id.clone();
            let main_hwnd_slot: std::rc::Rc<std::cell::Cell<isize>> =
                std::rc::Rc::new(std::cell::Cell::new(0));
            let main_hwnd_open = main_hwnd_slot.clone();

            let opening = gpui_kit::open_window(options, cx, move |window, cx| {
                main_win_id_open.set(Some(Window::window_handle(window).window_id()));
                let hwnd_raw = window
                    .window_handle()
                    .ok()
                    .and_then(|h| match h.as_raw() {
                        RawWindowHandle::Win32(w) => Some(w.hwnd.get()),
                        _ => None,
                    })
                    .unwrap_or(0);
                main_hwnd_open.set(hwnd_raw);
                let scale = window.scale_factor();
                window.set_background_appearance(WindowBackgroundAppearance::Transparent);
                win::platform::init_island_async(hwnd_raw, initial_dock, initial_frac, initial_mx, initial_my, initial_fx, initial_fy);
                let ent = cx.new(|cx| {
                    view::HyperGitView::new(
                        hwnd_raw,
                        scale,
                        initial_path.clone(),
                        start_expanded,
                        start_accounts,
                        window,
                        cx,
                    )
                });
                *view_slot_open.borrow_mut() = Some(ent.clone());
                ent
            });

            let stop_bg = stop.clone();
            cx.spawn(async move |cx| {
                let (window, _) = opening.await.expect("open HyperGit overlay window");
                let Some(view_ent) = view_slot.borrow().clone() else {
                    return;
                };

                // Apply initial dock placement & tight clip region once the window has settled
                cx.background_executor().timer(Duration::from_millis(95)).await;
                let _ = window.update(cx, |_, window, cx| {
                    view_ent.update(cx, |v, cx| {
                        v.sync_dock_geometry(window.scale_factor(), !v.expanded, cx);
                    });
                });

                // Drain global hotkey commands cleanly
                let view_hk = view_ent.clone();
                let win_hk = window.clone();
                cx.spawn(async move |cx| {
                    while let Some(cmd) = cmd_rx.next().await {
                        let _ = win_hk.update(cx, |_, window, cx| {
                            view_hk.update(cx, |v, cx| match cmd {
                                HostCmd::Toggle => v.toggle_expanded(window, cx),
                                HostCmd::Expand(e) => v.set_expanded(e, e, window, cx),
                            });
                        });
                    }
                })
                .detach();

                // 125 Hz (8ms) loop: drag-and-drop with magnetic edge snapping + hover pull + auto-collapse
                let mut enter_since: Option<Instant> = None;
                let mut leave_since: Option<Instant> = None;
                let mut last_pull: f32 = 0.0;
                let mut last_orb_hov: f32 = 0.0;
                let mut last_drag_pt: (i32, i32) = (i32::MIN, i32::MIN);

                loop {
                    if stop_bg.load(Ordering::Relaxed) {
                        break;
                    }
                    let view_poll = view_ent.clone();
                    let _ = window.update(cx, |_, window, cx| {
                        view_poll.update(cx, |v, cx| {
                            v.flush_pending(window, cx);
                            let (cx_px, cy_px) = win::platform::cursor_pos();
                            let (l, t, r, b) = win::platform::window_rect(v.hwnd);
                            let win_w = r - l;
                            let win_h = b - t;
                            if win_w <= 0 || win_h <= 0 {
                                return;
                            }
                            let now = Instant::now();
                            let scale = window.scale_factor();
                            let lmb = win::platform::is_left_mouse_down();

                            // ---- 0. Active Hold-to-Preview diff popup: release LMB anywhere to dismiss! ----
                            if v.is_hold_preview_active() {
                                if !lmb {
                                    v.end_hold_preview(cx);
                                }
                                enter_since = None;
                                leave_since = None;
                                return;
                            }

                            // ---- 0b. Active Liquid Glass magnifier slider drag ----
                            if v.active_slider.is_some() {
                                if lmb {
                                    v.update_slider_from_cursor(cx_px, l, r, scale, window, cx);
                                } else {
                                    v.finish_slider(cx);
                                }
                                enter_since = None;
                                leave_since = None;
                                return;
                            }

                            // ---- 1. Handle armed drag (distinguishes click vs drag with 6px threshold) ----
                            if let Some((sx, sy)) = v.drag_armed {
                                if !lmb {
                                    v.drag_armed = None;
                                } else {
                                    let dist2 = (cx_px - sx).pow(2) + (cy_px - sy).pow(2);
                                    if dist2 >= 36 {
                                        v.drag_armed = None;
                                        v.begin_drag(cx);
                                        last_drag_pt = (i32::MIN, i32::MIN);
                                        enter_since = None;
                                        leave_since = None;
                                    }
                                }
                            }

                            // ---- 2. Active drag-and-drop with live magnetic edge snapping ----
                            if v.dragging {
                                if lmb {
                                    let wa = win::platform::work_area_for_point(cx_px, cy_px);
                                    let snap = if (cx_px - wa.0).abs() <= SNAP_THRESHOLD_PX {
                                        Some(DockMode::Left)
                                    } else if (wa.2 - cx_px).abs() <= SNAP_THRESHOLD_PX {
                                        Some(DockMode::Right)
                                    } else if (cy_px - wa.1).abs() <= SNAP_THRESHOLD_PX {
                                        Some(DockMode::Top)
                                    } else {
                                        None
                                    };
                                    if v.snap_hint != snap {
                                        v.snap_hint = snap;
                                        cx.notify();
                                    }
                                    if (cx_px - last_drag_pt.0).abs() >= 1 || (cy_px - last_drag_pt.1).abs() >= 1 {
                                        last_drag_pt = (cx_px, cy_px);
                                        win::platform::move_window_async(v.hwnd, cx_px - win_w / 2, cy_px - win_h / 2);
                                    }
                                } else {
                                    // Drop! Snap to hovered edge or float as a mini circle right here
                                    let wa = win::platform::work_area_for_point(cx_px, cy_px);
                                    let target = v.snap_hint.unwrap_or(DockMode::Float);
                                    let frac = match target {
                                        DockMode::Left | DockMode::Right => {
                                            ((cy_px - wa.1) as f32 / (wa.3 - wa.1).max(1) as f32).clamp(0.06, 0.94)
                                        }
                                        DockMode::Top => {
                                            ((cx_px - wa.0) as f32 / (wa.2 - wa.0).max(1) as f32).clamp(0.08, 0.92)
                                        }
                                        DockMode::Float => v.cfg.dock_pos_frac,
                                    };
                                    v.finish_drag(target, frac, cx_px, cy_px, wa, scale, cx);
                                    last_drag_pt = (i32::MIN, i32::MIN);
                                }
                                return;
                            }

                            // Don't trigger hover expand while mouse button is held down
                            if lmb {
                                enter_since = None;
                                return;
                            }

                            let dock = v.cfg.dock();

                            // ---- 3. Collapsed hover anticipation, multi-monitor safe auto-hide & edge auto-expand ----
                            if !v.expanded {
                                leave_since = None;
                                let orb_screen_x = l as f32 + v.orb_cx * scale;
                                let orb_screen_y = t as f32 + v.orb_cy * scale;
                                let (wa_l, wa_t, wa_r, wa_b) = win::platform::work_area_for_point((l + r) / 2, (t + b) / 2);
                                let on_this_mon = cx_px >= wa_l && cx_px < wa_r && cy_px >= wa_t && cy_px < wa_b;
                                let auto_hide = v.cfg.auto_hide_pill && dock != DockMode::Float;
                                let auto_hide_invis = auto_hide && v.cfg.auto_hide_invisible;
                                let dwell_ms = if auto_hide { v.cfg.hover_dwell_ms.max(60) } else { v.cfg.hover_dwell_ms };

                                match dock {
                                    DockMode::Right => {
                                        let pill_half = (((v.cfg.pill_height_px * 0.5) + 42.0) * scale) as f32;
                                        let in_y = (cy_px as f32 - orb_screen_y).abs() <= pill_half;
                                        let dist_edge = (r - cx_px) as f32 / scale;
                                        let in_zone = on_this_mon && in_y && dist_edge >= 0.0;
                                        if auto_hide_invis {
                                            v.set_pill_reveal(0.0, cx);
                                        } else {
                                            let peek_dist = if auto_hide { 14.0 } else { 56.0 };
                                            let target_pull = if in_zone && dist_edge <= peek_dist {
                                                ((peek_dist - dist_edge.max(0.0)) / peek_dist.max(1.0)).clamp(0.0, 1.0)
                                            } else {
                                                0.0
                                            };
                                            if auto_hide {
                                                v.set_pill_reveal(if in_zone && dist_edge <= 20.0 { 1.0 } else { 0.0 }, cx);
                                            }
                                            if (target_pull - last_pull).abs() > 0.04 {
                                                last_pull = target_pull;
                                                v.set_pill_pull(target_pull, cx);
                                            }
                                        }
                                        let trigger_dist = if auto_hide_invis { 8.0 } else if auto_hide { 10.0 } else { v.cfg.edge_hotzone_px + 6.0 };
                                        let trigger = in_zone && dist_edge <= trigger_dist;
                                        if trigger {
                                            let start = *enter_since.get_or_insert(now);
                                            if now.duration_since(start) >= Duration::from_millis(dwell_ms) {
                                                enter_since = None;
                                                last_pull = 0.0;
                                                v.set_pill_reveal(1.0, cx);
                                                v.set_expanded(true, false, window, cx);
                                            }
                                        } else {
                                            enter_since = None;
                                        }
                                    }
                                    DockMode::Left => {
                                        let pill_half = (((v.cfg.pill_height_px * 0.5) + 42.0) * scale) as f32;
                                        let in_y = (cy_px as f32 - orb_screen_y).abs() <= pill_half;
                                        let dist_edge = (cx_px - l) as f32 / scale;
                                        let in_zone = on_this_mon && in_y && dist_edge >= 0.0;
                                        if auto_hide_invis {
                                            v.set_pill_reveal(0.0, cx);
                                        } else {
                                            let peek_dist = if auto_hide { 14.0 } else { 56.0 };
                                            let target_pull = if in_zone && dist_edge <= peek_dist {
                                                ((peek_dist - dist_edge.max(0.0)) / peek_dist.max(1.0)).clamp(0.0, 1.0)
                                            } else {
                                                0.0
                                            };
                                            if auto_hide {
                                                v.set_pill_reveal(if in_zone && dist_edge <= 20.0 { 1.0 } else { 0.0 }, cx);
                                            }
                                            if (target_pull - last_pull).abs() > 0.04 {
                                                last_pull = target_pull;
                                                v.set_pill_pull(target_pull, cx);
                                            }
                                        }
                                        let trigger_dist = if auto_hide_invis { 8.0 } else if auto_hide { 10.0 } else { v.cfg.edge_hotzone_px + 6.0 };
                                        let trigger = in_zone && dist_edge <= trigger_dist;
                                        if trigger {
                                            let start = *enter_since.get_or_insert(now);
                                            if now.duration_since(start) >= Duration::from_millis(dwell_ms) {
                                                enter_since = None;
                                                last_pull = 0.0;
                                                v.set_pill_reveal(1.0, cx);
                                                v.set_expanded(true, false, window, cx);
                                            }
                                        } else {
                                            enter_since = None;
                                        }
                                    }
                                    DockMode::Top => {
                                        let pill_half = 112.0 * scale;
                                        let in_x = (cx_px as f32 - orb_screen_x).abs() <= pill_half;
                                        let dist_edge = (cy_px - t) as f32 / scale;
                                        let in_zone = on_this_mon && in_x && dist_edge >= 0.0;
                                        if auto_hide_invis {
                                            v.set_pill_reveal(0.0, cx);
                                        } else {
                                            let peek_dist = if auto_hide { 14.0 } else { 60.0 };
                                            let target_pull = if in_zone && dist_edge <= peek_dist {
                                                ((peek_dist - dist_edge.max(0.0)) / peek_dist.max(1.0)).clamp(0.0, 1.0)
                                            } else {
                                                0.0
                                            };
                                            if auto_hide {
                                                v.set_pill_reveal(if in_zone && dist_edge <= 20.0 { 1.0 } else { 0.0 }, cx);
                                            }
                                            if (target_pull - last_pull).abs() > 0.04 {
                                                last_pull = target_pull;
                                                v.set_pill_pull(target_pull, cx);
                                            }
                                        }
                                        let trigger_dist = if auto_hide_invis { 8.0 } else if auto_hide { 10.0 } else { v.cfg.edge_hotzone_px + 12.0 };
                                        let trigger = in_zone && dist_edge <= trigger_dist;
                                        if trigger {
                                            let start = *enter_since.get_or_insert(now);
                                            if now.duration_since(start) >= Duration::from_millis(dwell_ms) {
                                                enter_since = None;
                                                last_pull = 0.0;
                                                v.set_pill_reveal(1.0, cx);
                                                v.set_expanded(true, false, window, cx);
                                            }
                                        } else {
                                            enter_since = None;
                                        }
                                    }
                                    DockMode::Float => {
                                        // On the floating mini circle: smooth hover glow & scale (click expands, drag moves!)
                                        let dx = (cx_px as f32 - orb_screen_x) / scale;
                                        let dy = (cy_px as f32 - orb_screen_y) / scale;
                                        let dist = (dx * dx + dy * dy).sqrt();
                                        let target_hov = if dist <= 38.0 { 1.0 } else { 0.0 };
                                        if (target_hov - last_orb_hov).abs() > 0.05 {
                                            last_orb_hov = target_hov;
                                            v.set_orb_hover(target_hov, cx);
                                        }
                                    }
                                }
                            } else {
                                // ---- 4. Expanded auto-collapse when cursor leaves ----
                                enter_since = None;
                                if v.cfg.pinned_open || v.interaction_locked(window, cx) || now < v.grace_until {
                                    leave_since = None;
                                } else {
                                    let pad = (18.0 * scale) as i32;
                                    let inside = cx_px >= l - pad
                                        && cx_px <= r + pad
                                        && cy_px >= t - pad
                                        && cy_px <= b + pad;
                                    if inside {
                                        leave_since = None;
                                    } else {
                                        let start = *leave_since.get_or_insert(now);
                                        if now.duration_since(start) >= Duration::from_millis(v.cfg.collapse_delay_ms) {
                                            leave_since = None;
                                            v.set_expanded(false, false, window, cx);
                                        }
                                    }
                                }
                            }
                        });
                    });
                    cx.background_executor().timer(Duration::from_millis(8)).await;
                }
            })
            .detach();

            let main_win_id_close = main_win_id.clone();
            let main_hwnd_close = main_hwnd_slot.clone();
            cx.on_window_closed(move |cx, closed_id| {
                if main_win_id_close.get() == Some(closed_id) {
                    win::platform::detach_glass(main_hwnd_close.get());
                    stop.store(true, Ordering::Relaxed);
                    cx.quit();
                }
            })
            .detach();
        });
}
