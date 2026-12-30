//! 240 Hz center-screen floating Hold-to-Preview diff popup.
//!
//! Opens with a non-activating `WS_EX_NOACTIVATE` borderless popup centered on the active monitor
//! so holding a file's Diff button blooms open a crisp scrollable diff inspector. Moving the
//! cursor onto the popup automatically pins it in interactive mode so users can scroll, click
//! lines to copy, copy the full diff (`Ctrl+C`), or dismiss with `Esc` / unpin.

use std::time::{Duration, Instant};

use gpui_kit::assets::IconName;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::spring::{Motion, SpringSpec};
use crate::theme::{Palette, WindowMaterial};
use crate::win::platform;

pub const POPUP_W: f32 = 760.0;
pub const POPUP_H: f32 = 540.0;
const HEADER_H: f32 = 54.0;
const FOOTER_H: f32 = 30.0;
const LINE_H: f32 = 19.0;

actions!(hypergit_diff_popup, [CloseDiffPopup, CopyDiffPopup]);

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("escape", CloseDiffPopup, Some("HyperGitDiffPopup")),
        KeyBinding::new("ctrl-c", CopyDiffPopup, Some("HyperGitDiffPopup")),
    ]);
}

pub struct HoldDiffView {
    hwnd: isize,
    title: String,
    badge: String,
    subtitle: String,
    lines: Vec<String>,
    added: usize,
    removed: usize,
    loading: bool,
    palette: Palette,
    scroll_y: f32,
    scroll_target: f32,
    epoch: Instant,
    open_anim: Motion,
    closing: bool,
    reduced: bool,
    pinned: bool,
    focus_handle: FocusHandle,
    selected_line: Option<usize>,
    copied_banner: Option<(Instant, String)>,
}

impl HoldDiffView {
    pub fn new(
        hwnd: isize,
        title: String,
        badge: String,
        subtitle: String,
        palette: Palette,
        reduced: bool,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut open_anim = Motion::at(SpringSpec::new(32.0, 0.82), if reduced { 1.0 } else { 0.0 });
        if !reduced {
            open_anim.set_target_with(1.0, SpringSpec::new(32.0, 0.82), 0.0, true);
        }
        Self {
            hwnd,
            title,
            badge,
            subtitle,
            lines: Vec::new(),
            added: 0,
            removed: 0,
            loading: true,
            palette,
            scroll_y: 0.0,
            scroll_target: 0.0,
            epoch: Instant::now(),
            open_anim,
            closing: false,
            reduced,
            pinned: false,
            focus_handle: cx.focus_handle(),
            selected_line: None,
            copied_banner: None,
        }
    }

    pub fn hwnd(&self) -> isize {
        self.hwnd
    }

    pub fn is_pinned(&self) -> bool {
        self.pinned
    }

    pub fn is_closing(&self) -> bool {
        self.closing
    }

    pub fn set_pinned(&mut self, pinned: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.closing {
            return;
        }
        if pinned && !self.pinned {
            self.pinned = true;
            platform::set_popup_interactive(self.hwnd, true);
            window.focus(&self.focus_handle, cx);
            cx.notify();
        } else if !pinned && self.pinned {
            self.pinned = false;
            self.begin_close(cx);
        }
    }

    pub fn set_diff(&mut self, lines: Vec<String>, cx: &mut Context<Self>) {
        let mut added = 0usize;
        let mut removed = 0usize;
        for ln in &lines {
            if ln.starts_with('+') && !ln.starts_with("+++") {
                added += 1;
            } else if ln.starts_with('-') && !ln.starts_with("---") {
                removed += 1;
            }
        }
        self.lines = lines;
        self.added = added;
        self.removed = removed;
        self.loading = false;
        self.scroll_y = 0.0;
        self.scroll_target = 0.0;
        self.selected_line = None;
        cx.notify();
    }

    fn copy_text(&mut self, text: String, label: String, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.copied_banner = Some((Instant::now(), label));
        cx.notify();
    }

    fn max_scroll(&self, viewport_h: f32) -> f32 {
        let body_h = (viewport_h - HEADER_H - FOOTER_H - 12.0).max(100.0);
        let content_h = self.lines.len() as f32 * LINE_H;
        (content_h - body_h).max(0.0)
    }

    pub fn scroll_by(&mut self, delta_px: f32, cx: &mut Context<Self>) {
        if self.loading || self.lines.is_empty() {
            return;
        }
        let max_s = self.max_scroll(POPUP_H);
        self.scroll_target = (self.scroll_target + delta_px).clamp(0.0, max_s);
        if self.reduced {
            self.scroll_y = self.scroll_target;
        }
        cx.notify();
    }

    pub fn begin_close(&mut self, cx: &mut Context<Self>) {
        if self.closing {
            return;
        }
        self.closing = true;
        self.pinned = false;
        let now = self.epoch.elapsed().as_secs_f64();
        self.open_anim.set_target_with(0.0, SpringSpec::critical(52.0), now, !self.reduced);
        cx.notify();
    }
}

impl Render for HoldDiffView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let now = self.epoch.elapsed().as_secs_f64();
        let open_t = self.open_anim.sample(now).clamp(0.0, 1.0);

        if self.closing && open_t <= 0.02 && !self.open_anim.is_moving() {
            platform::detach_glass(self.hwnd);
            window.remove_window();
            return div().into_any_element();
        }

        let scroll_diff = self.scroll_target - self.scroll_y;
        let scrolling = if scroll_diff.abs() > 0.4 {
            self.scroll_y += scroll_diff * 0.36;
            true
        } else {
            self.scroll_y = self.scroll_target;
            false
        };

        let copied_msg = if let Some((ts, ref msg)) = self.copied_banner {
            if ts.elapsed() < Duration::from_millis(1600) {
                Some(msg.clone())
            } else {
                self.copied_banner = None;
                None
            }
        } else {
            None
        };

        if self.open_anim.is_moving() || scrolling || copied_msg.is_some() {
            window.request_animation_frame();
        }

        let vp = window.viewport_size();
        let win_w = f32::from(vp.width).max(320.0);
        let win_h = f32::from(vp.height).max(240.0);
        let card_w = (win_w - 16.0).min(POPUP_W - 16.0).max(280.0);
        let full_h = (win_h - 16.0).min(POPUP_H - 16.0).max(200.0);
        let card_h = full_h * (0.93 + 0.07 * open_t);
        let body_h = (card_h - HEADER_H - FOOTER_H).max(80.0);
        let max_s = self.max_scroll(win_h);
        let clamped_scroll = self.scroll_y.clamp(0.0, max_s);

        let p = self.palette.clone();
        let scale = window.scale_factor();
        let glass_active = if matches!(p.material, WindowMaterial::Glass | WindowMaterial::Acrylic) {
            let cx_off = (win_w - card_w) * 0.5;
            let cy_off = (win_h - card_h) * 0.5;
            platform::sync_glass(
                self.hwnd,
                p.material,
                p.dark,
                p.glass_params,
                Some([cx_off * scale, cy_off * scale, card_w * scale, card_h * scale]),
                22.0 * scale,
                open_t > 0.1,
            )
        } else {
            platform::detach_glass(self.hwnd);
            false
        };
        let card_bg = if glass_active {
            p.panel_bg
        } else {
            with_alpha_hsla(p.popover_bg, 0.97)
        };
        let start_idx = (clamped_scroll / LINE_H).floor().max(0.0) as usize;
        let y_rem = -(clamped_scroll % LINE_H);
        let vis_count = (body_h / LINE_H).ceil() as usize + 2;
        let end_idx = (start_idx + vis_count).min(self.lines.len());

        let total_lines = self.lines.len();
        let thumb_ratio = if total_lines == 0 {
            1.0
        } else {
            (body_h / (total_lines as f32 * LINE_H).max(body_h)).clamp(0.08, 1.0)
        };
        let track_h = (body_h - 10.0).max(20.0);
        let thumb_h = (track_h * thumb_ratio).max(22.0);
        let scroll_frac = if max_s > 0.5 { (clamped_scroll / max_s).clamp(0.0, 1.0) } else { 0.0 };
        let thumb_top = 5.0 + (track_h - thumb_h) * scroll_frac;
        let pinned = self.pinned;
        let has_lines = !self.loading && !self.lines.is_empty();

        let mut root = div()
            .key_context("HyperGitDiffPopup")
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(|this, _: &CloseDiffPopup, _, cx| {
                this.begin_close(cx);
            }))
            .on_action(cx.listener(|this, _: &CopyDiffPopup, _, cx| {
                if !this.lines.is_empty() {
                    let (txt, lbl) = if let Some(idx) = this.selected_line {
                        if let Some(ln) = this.lines.get(idx) {
                            (ln.clone(), this.palette.tr("Line copied").to_string())
                        } else {
                            (this.lines.join("\n"), this.palette.tr("Copied!").to_string())
                        }
                    } else {
                        (this.lines.join("\n"), this.palette.tr("Copied!").to_string())
                    };
                    this.copy_text(txt, lbl, cx);
                }
            }))
            .size_full()
            .bg(Hsla::from(rgba(0)))
            .flex()
            .items_center()
            .justify_center()
            .on_scroll(cx.listener(|this, ev: &ScrollEvent, _, cx| {
                let dy = f32::from(ev.delta.pixel_delta(px(38.0)).y);
                this.scroll_by(-dy, cx);
            }));

        if let Some(ref font) = p.font_family {
            root = root.font_family(font.clone());
        }

        root.child(
            div()
                .w(px(card_w))
                .h(px(card_h))
                .opacity(open_t)
                .rounded(px(22.0))
                .bg(card_bg)
                .border_1()
                .border_color(if pinned { p.accent_border } else { p.border_strong })
                .shadow_lg()
                .overflow_hidden()
                .relative()
                .flex()
                .flex_col()
                // Inset rounded header wash & top rim (zero corner bleed!)
                .child(
                    div()
                        .absolute()
                        .top(px(1.0))
                        .left(px(1.0))
                        .right(px(1.0))
                        .h(px(HEADER_H))
                        .rounded_t(px(21.0))
                        .bg(p.panel_header_tint),
                )
                .child(
                    div()
                        .absolute()
                        .top(px(1.0))
                        .left(px(26.0))
                        .right(px(26.0))
                        .h(px(1.0))
                        .bg(p.specular_rim),
                )
                // Header
                .child(
                    div()
                        .flex_shrink_0()
                        .h(px(HEADER_H))
                        .px(px(16.0))
                        .border_b_1()
                        .border_color(p.border)
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(10.0))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .items_center()
                                .gap(px(10.0))
                                .child(
                                    div()
                                        .w(px(30.0))
                                        .h(px(30.0))
                                        .flex_shrink_0()
                                        .rounded(px(9.0))
                                        .bg(p.accent_soft)
                                        .border_1()
                                        .border_color(p.accent_border)
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .child(
                                            svg()
                                                .path(IconName::FileDiff.path())
                                                .size(px(15.0))
                                                .text_color(p.accent),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .flex_col()
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap(px(7.0))
                                                .child(
                                                    div()
                                                        .text_size(p.fs(13.0))
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_color(p.text)
                                                        .truncate()
                                                        .child(self.title.clone()),
                                                )
                                                .child(
                                                    div()
                                                        .px(px(6.0))
                                                        .py(px(1.0))
                                                        .rounded(px(6.0))
                                                        .bg(p.accent_soft)
                                                        .text_color(p.accent)
                                                        .text_size(px(10.0))
                                                        .font_weight(FontWeight::BOLD)
                                                        .child(self.badge.clone()),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .text_size(p.fs(10.5))
                                                .text_color(p.text_muted)
                                                .truncate()
                                                .child(self.subtitle.clone()),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .flex_shrink_0()
                                .flex()
                                .items_center()
                                .gap(px(5.0))
                                .when(!self.loading && (self.added > 0 || self.removed > 0), |el| {
                                    el.child(
                                        div()
                                            .px(px(6.5))
                                            .py(px(2.0))
                                            .rounded(px(99.0))
                                            .bg(p.ok_bg)
                                            .text_color(p.ok)
                                            .text_size(px(10.2))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(format!("+{}", self.added)),
                                    )
                                    .child(
                                        div()
                                            .px(px(6.5))
                                            .py(px(2.0))
                                            .rounded(px(99.0))
                                            .bg(p.danger_bg)
                                            .text_color(p.danger)
                                            .text_size(px(10.2))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(format!("-{}", self.removed)),
                                    )
                                })
                                .when(has_lines, |el| {
                                    let is_copied = copied_msg.is_some();
                                    let hov = p.surface_hover;
                                    el.child(
                                        div()
                                            .id("dp-copy-all")
                                            .h(px(24.0))
                                            .px(px(8.0))
                                            .rounded(px(7.5))
                                            .bg(if is_copied { p.ok_bg } else { p.surface })
                                            .border_1()
                                            .border_color(if is_copied { p.ok } else { p.border })
                                            .flex()
                                            .items_center()
                                            .gap(px(4.5))
                                            .cursor_pointer()
                                            .hover(move |s| if is_copied { s } else { s.bg(hov) })
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                let all = this.lines.join("\n");
                                                let lbl = this.palette.tr("Copied!").to_string();
                                                this.copy_text(all, lbl, cx);
                                            }))
                                            .child(
                                                svg()
                                                    .path(if is_copied { IconName::Check.path() } else { IconName::Copy.path() })
                                                    .size(px(11.0))
                                                    .text_color(if is_copied { p.ok } else { p.text_dim }),
                                            )
                                            .child(
                                                div()
                                                    .text_size(p.fs(10.0))
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(if is_copied { p.ok } else { p.text_dim })
                                                    .child(if is_copied { p.tr("Copied!") } else { p.tr("Copy") }),
                                            ),
                                    )
                                })
                                .child({
                                    let hov = p.surface_hover;
                                    div()
                                        .id("dp-pin")
                                        .h(px(24.0))
                                        .px(px(8.5))
                                        .rounded(px(7.5))
                                        .bg(if pinned { p.accent_soft } else { p.surface })
                                        .border_1()
                                        .border_color(if pinned { p.accent } else { p.border })
                                        .flex()
                                        .items_center()
                                        .gap(px(4.5))
                                        .cursor_pointer()
                                        .hover(move |s| if pinned { s } else { s.bg(hov) })
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.set_pinned(!this.pinned, window, cx);
                                        }))
                                        .child(
                                            svg()
                                                .path(if pinned { IconName::Pin.path() } else { IconName::PinOff.path() })
                                                .size(px(11.0))
                                                .text_color(if pinned { p.accent } else { p.text_dim }),
                                        )
                                        .child(
                                            div()
                                                .text_size(p.fs(10.0))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(if pinned { p.accent } else { p.text_dim })
                                                .child(if pinned { p.tr("Pinned") } else { p.tr("Pin") }),
                                        )
                                })
                                .when(pinned, |el| {
                                    let hov = p.surface_hover;
                                    el.child(
                                        div()
                                            .id("dp-close")
                                            .w(px(24.0))
                                            .h(px(24.0))
                                            .rounded(px(7.5))
                                            .bg(p.surface)
                                            .border_1()
                                            .border_color(p.border)
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .cursor_pointer()
                                            .hover(move |s| s.bg(hov))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.begin_close(cx);
                                            }))
                                            .child(
                                                svg()
                                                    .path(IconName::X.path())
                                                    .size(px(12.0))
                                                    .text_color(p.text_dim),
                                            ),
                                    )
                                }),
                        ),
                )
                // Virtualized Scrollable Diff Viewport (click any line to select & copy!)
                .child(
                    div()
                        .flex_1()
                        .min_h_0()
                        .relative()
                        .overflow_hidden()
                        .bg(p.input_bg)
                        .when(self.loading, |el| {
                            el.flex().items_center().justify_center().child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(p.text_dim)
                                    .child(p.tr("Loading diff preview…")),
                            )
                        })
                        .when(!self.loading && self.lines.is_empty(), |el| {
                            el.flex().items_center().justify_center().child(
                                div()
                                    .text_size(px(12.0))
                                    .text_color(p.text_muted)
                                    .child(p.tr("No diff content.")),
                            )
                        })
                        .when(!self.loading && !self.lines.is_empty(), |el| {
                            let hov_line = p.surface_hover;
                            let sel_line = self.selected_line;
                            el.child(
                                div()
                                    .absolute()
                                    .top(px(y_rem))
                                    .left_0()
                                    .right(px(10.0))
                                    .flex()
                                    .flex_col()
                                    .children((start_idx..end_idx).map(|i| {
                                        let ln = &self.lines[i];
                                        let is_sel = sel_line == Some(i);
                                        let (bg, fg) = if is_sel {
                                            (p.accent_soft, p.text)
                                        } else if ln.starts_with("@@") {
                                            (with_alpha_hsla(p.hunk, 0.10), p.hunk)
                                        } else if ln.starts_with("+++")
                                            || ln.starts_with("---")
                                            || ln.starts_with("diff ")
                                            || ln.starts_with("index ")
                                            || ln.starts_with("new file")
                                            || ln.starts_with("deleted file")
                                        {
                                            (Hsla::from(rgba(0)), p.text_muted)
                                        } else if ln.starts_with('+') {
                                            (p.ok_bg, p.ok)
                                        } else if ln.starts_with('-') {
                                            (p.danger_bg, p.danger)
                                        } else {
                                            (Hsla::from(rgba(0)), p.text_dim)
                                        };
                                        let ln_copy = ln.clone();
                                        div()
                                            .id(ElementId::Name(format!("dp-ln-{i}").into()))
                                            .w_full()
                                            .h(px(LINE_H))
                                            .px(px(12.0))
                                            .bg(bg)
                                            .cursor_pointer()
                                            .hover(move |s| if is_sel { s } else { s.bg(hov_line) })
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.selected_line = Some(i);
                                                let lbl = this.palette.tr("Line copied").to_string();
                                                this.copy_text(ln_copy.clone(), lbl, cx);
                                            }))
                                            .flex()
                                            .items_center()
                                            .gap(px(10.0))
                                            .child(
                                                div()
                                                    .w(px(34.0))
                                                    .flex_shrink_0()
                                                    .text_size(px(10.0))
                                                    .text_color(if is_sel { p.accent } else { p.text_muted })
                                                    .child(format!("{:>4}", i + 1)),
                                            )
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .truncate()
                                                    .text_size(p.fs(11.3))
                                                    .text_color(fg)
                                                    .child(if ln.is_empty() { " ".to_string() } else { ln.clone() }),
                                            )
                                    })),
                            )
                            .when(max_s > 0.5, |el2| {
                                el2.child(
                                    div()
                                        .absolute()
                                        .top(px(thumb_top))
                                        .right(px(4.0))
                                        .w(px(4.0))
                                        .h(px(thumb_h))
                                        .rounded(px(99.0))
                                        .bg(p.border_strong),
                                )
                            })
                        }),
                )
                // Footer hint bar
                .child(
                    div()
                        .flex_shrink_0()
                        .h(px(FOOTER_H))
                        .px(px(16.0))
                        .rounded_b(px(21.0))
                        .border_t_1()
                        .border_color(p.border)
                        .flex()
                        .items_center()
                        .justify_between()
                        .text_size(px(10.4))
                        .text_color(p.text_muted)
                        .child(if self.loading {
                            p.tr("Preparing diff…").to_string()
                        } else if let Some(msg) = copied_msg {
                            msg
                        } else {
                            p.tr_format("{} lines", &[&self.lines.len().to_string()])
                        })
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .text_color(p.text_dim)
                                .child(if pinned {
                                    p.tr("Pinned · Click any line to copy · Ctrl+C copies diff · Esc to close")
                                } else {
                                    p.tr("Hover popup to pin · Scroll wheel · Release to close")
                                }),
                        ),
                ),
        )
        .into_any_element()
    }
}

fn with_alpha_hsla(mut c: Hsla, a: f32) -> Hsla {
    c.a = a.clamp(0.0, 1.0);
    c
}
