//! 240 Hz center-screen floating Hold-to-Preview & Interactive Diff Container.
//!
//! - Eye icon hold (`start_pinned = false`): opens non-activating (`WS_EX_NOACTIVATE`) centered
//!   popup; moving the pointer onto the popup auto-pins it in interactive mode.
//! - Clicking a file row (`start_pinned = true`): opens immediately pinned & focused.
//! - Interactive mode supports true character-level & multi-line drag selection, double-click
//!   word select, triple-click line select, Shift+click extend, `Ctrl+A`, `Ctrl+C` (copies active
//!   selection or full diff), and `Esc` / `×` close.

use std::ops::Range;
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
const GUTTER_W: f32 = 36.0;
const LINE_PAD_X: f32 = 12.0;

actions!(
    hypergit_diff_popup,
    [CloseDiffPopup, CopyDiffPopup, SelectAllDiffPopup]
);

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("escape", CloseDiffPopup, Some("HyperGitDiffPopup")),
        KeyBinding::new("ctrl-c", CopyDiffPopup, Some("HyperGitDiffPopup")),
        KeyBinding::new("ctrl-a", SelectAllDiffPopup, Some("HyperGitDiffPopup")),
    ]);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct DiffPos {
    pub line: usize,
    pub col: usize,
}

impl DiffPos {
    fn cmp_pos(self, other: Self) -> std::cmp::Ordering {
        self.line.cmp(&other.line).then_with(|| self.col.cmp(&other.col))
    }
}

pub(crate) fn clamp_char_boundary(s: &str, idx: usize) -> usize {
    let mut i = idx.min(s.len());
    while i > 0 && !s.is_char_boundary(i) {
        i -= 1;
    }
    i
}

pub(crate) fn ordered_selection(a: DiffPos, b: DiffPos) -> (DiffPos, DiffPos) {
    if a.cmp_pos(b) == std::cmp::Ordering::Greater {
        (b, a)
    } else {
        (a, b)
    }
}

pub(crate) fn line_sel_range(
    line_idx: usize,
    line_len: usize,
    start: DiffPos,
    end: DiffPos,
) -> Option<Range<usize>> {
    if start == end || line_idx < start.line || line_idx > end.line {
        return None;
    }
    let s = if line_idx == start.line {
        start.col.min(line_len)
    } else {
        0
    };
    let e = if line_idx == end.line {
        end.col.min(line_len)
    } else {
        line_len
    };
    if s < e || (line_idx > start.line && line_idx < end.line) {
        Some(s..e)
    } else if line_idx == start.line && line_idx < end.line && s == line_len {
        Some(line_len..line_len)
    } else {
        None
    }
}

pub(crate) fn extract_selected_text(lines: &[String], anchor: DiffPos, head: DiffPos) -> String {
    if lines.is_empty() || anchor == head {
        return String::new();
    }
    let (mut start, mut end) = ordered_selection(anchor, head);
    let last_line = lines.len() - 1;
    if start.line > last_line {
        return String::new();
    }
    if end.line > last_line {
        end.line = last_line;
        end.col = lines[last_line].len();
    }
    start.col = clamp_char_boundary(&lines[start.line], start.col);
    end.col = clamp_char_boundary(&lines[end.line], end.col);
    if start == end {
        return String::new();
    }
    if start.line == end.line {
        return lines[start.line][start.col..end.col].to_string();
    }
    let mut out = String::new();
    out.push_str(&lines[start.line][start.col..]);
    for i in (start.line + 1)..end.line {
        out.push('\n');
        out.push_str(&lines[i]);
    }
    out.push('\n');
    out.push_str(&lines[end.line][..end.col]);
    out
}

pub(crate) fn word_bounds_at(line: &str, byte_idx: usize) -> (usize, usize) {
    if line.is_empty() {
        return (0, 0);
    }
    let idx = clamp_char_boundary(line, byte_idx);
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    let mut chars: Vec<(usize, char)> = line.char_indices().collect();
    if chars.is_empty() {
        return (0, 0);
    }
    let pos = chars
        .iter()
        .position(|(bi, _)| *bi >= idx)
        .unwrap_or(chars.len() - 1);
    let target_word = is_word(chars[pos].1);
    let mut s = pos;
    while s > 0 && is_word(chars[s - 1].1) == target_word {
        s -= 1;
    }
    let mut e = pos + 1;
    while e < chars.len() && is_word(chars[e].1) == target_word {
        e += 1;
    }
    let start_b = chars[s].0;
    let end_b = if e < chars.len() {
        chars[e].0
    } else {
        line.len()
    };
    let _ = chars.pop();
    (start_b, end_b)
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
    scroll_x: f32,
    scroll_x_target: f32,
    max_line_chars: usize,
    epoch: Instant,
    open_anim: Motion,
    closing: bool,
    reduced: bool,
    pinned: bool,
    focus_handle: FocusHandle,
    sel_anchor: Option<DiffPos>,
    sel_head: Option<DiffPos>,
    selecting: bool,
    visible_layouts: Vec<(usize, TextLayout)>,
    viewport_top_y: f32,
    viewport_bottom_y: f32,
    viewport_left_x: f32,
    viewport_right_x: f32,
    last_card_w: f32,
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
        start_pinned: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut open_anim =
            Motion::at(SpringSpec::new(32.0, 0.82), if reduced { 1.0 } else { 0.0 });
        if !reduced {
            open_anim.set_target_with(1.0, SpringSpec::new(32.0, 0.82), 0.0, true);
        }
        let focus_handle = cx.focus_handle();
        if start_pinned {
            window.focus(&focus_handle, cx);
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
            scroll_x: 0.0,
            scroll_x_target: 0.0,
            max_line_chars: 0,
            epoch: Instant::now(),
            open_anim,
            closing: false,
            reduced,
            pinned: start_pinned,
            focus_handle,
            sel_anchor: None,
            sel_head: None,
            selecting: false,
            visible_layouts: Vec::new(),
            viewport_top_y: HEADER_H + 8.0,
            viewport_bottom_y: POPUP_H - FOOTER_H - 8.0,
            viewport_left_x: LINE_PAD_X + GUTTER_W + 10.0,
            viewport_right_x: POPUP_W - LINE_PAD_X - 18.0,
            last_card_w: POPUP_W - 16.0,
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
        self.max_line_chars = lines.iter().map(|l| l.chars().count()).max().unwrap_or(0);
        self.lines = lines;
        self.added = added;
        self.removed = removed;
        self.loading = false;
        self.scroll_y = 0.0;
        self.scroll_target = 0.0;
        self.scroll_x = 0.0;
        self.scroll_x_target = 0.0;
        self.sel_anchor = None;
        self.sel_head = None;
        self.selecting = false;
        self.visible_layouts.clear();
        cx.notify();
    }

    fn has_non_empty_selection(&self) -> bool {
        match (self.sel_anchor, self.sel_head) {
            (Some(a), Some(b)) => a != b && !self.lines.is_empty(),
            _ => false,
        }
    }

    fn active_ordered_sel(&self) -> Option<(DiffPos, DiffPos)> {
        let (a, b) = (self.sel_anchor?, self.sel_head?);
        if a == b || self.lines.is_empty() {
            return None;
        }
        Some(ordered_selection(a, b))
    }

    fn copy_text(&mut self, text: String, label: String, cx: &mut Context<Self>) {
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.copied_banner = Some((Instant::now(), label));
        cx.notify();
    }

    fn copy_selection_or_all(&mut self, cx: &mut Context<Self>) {
        if self.lines.is_empty() {
            return;
        }
        if let (Some(a), Some(b)) = (self.sel_anchor, self.sel_head) {
            if a != b {
                let sel = extract_selected_text(&self.lines, a, b);
                if !sel.is_empty() {
                    let lbl = self.palette.tr("Selection copied").to_string();
                    self.copy_text(sel, lbl, cx);
                    return;
                }
            }
        }
        let all = self.lines.join("\n");
        let lbl = self.palette.tr("Copied!").to_string();
        self.copy_text(all, lbl, cx);
    }

    fn line_h(&self) -> f32 {
        (LINE_H * self.palette.text_scale).round().max(17.0)
    }

    fn max_scroll(&self, viewport_h: f32) -> f32 {
        let body_h = (viewport_h - HEADER_H - FOOTER_H - 12.0).max(100.0);
        let content_h = self.lines.len() as f32 * self.line_h();
        (content_h - body_h).max(0.0)
    }

    fn max_scroll_x(&self, card_w: f32) -> f32 {
        let code_view_w = (card_w - LINE_PAD_X * 2.0 - GUTTER_W - 22.0).max(120.0);
        let content_w = self.max_line_chars as f32 * 7.6 + 48.0;
        (content_w - code_view_w).max(0.0)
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

    pub fn scroll_x_by(&mut self, delta_px: f32, card_w: f32, cx: &mut Context<Self>) {
        if self.loading || self.lines.is_empty() {
            return;
        }
        let max_sx = self.max_scroll_x(card_w);
        if max_sx <= 0.5 {
            self.scroll_x = 0.0;
            self.scroll_x_target = 0.0;
            return;
        }
        self.scroll_x_target = (self.scroll_x_target + delta_px).clamp(0.0, max_sx);
        if self.reduced {
            self.scroll_x = self.scroll_x_target;
        }
        cx.notify();
    }

    pub fn begin_close(&mut self, cx: &mut Context<Self>) {
        if self.closing {
            return;
        }
        self.closing = true;
        self.pinned = false;
        self.selecting = false;
        let now = self.epoch.elapsed().as_secs_f64();
        self.open_anim
            .set_target_with(0.0, SpringSpec::critical(52.0), now, !self.reduced);
        cx.notify();
    }

    fn hit_test_diff_pos(&self, pos: Point<Pixels>) -> DiffPos {
        if self.lines.is_empty() {
            return DiffPos { line: 0, col: 0 };
        }
        let py = f32::from(pos.y);
        let rel_y = py - self.viewport_top_y + self.scroll_y;
        let max_line = self.lines.len() - 1;
        let lh = self.line_h();
        let line_idx = (rel_y / lh).floor().max(0.0) as usize;
        let line = line_idx.min(max_line);
        let line_len = self.lines[line].len();

        if let Some((_, layout)) = self.visible_layouts.iter().find(|(i, _)| *i == line) {
            let sample_pt = Point {
                x: pos.x,
                y: layout.bounds().center().y,
            };
            let raw_ix = match layout.index_for_position(sample_pt) {
                Ok(i) | Err(i) => i,
            };
            return DiffPos {
                line,
                col: clamp_char_boundary(&self.lines[line], raw_ix),
            };
        }

        let col = if py < self.viewport_top_y {
            0
        } else {
            line_len
        };
        DiffPos { line, col }
    }
}

impl Render for HoldDiffView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.selecting && !platform::is_left_mouse_down() {
            self.selecting = false;
        }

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

        let scroll_x_diff = self.scroll_x_target - self.scroll_x;
        let scrolling_x = if scroll_x_diff.abs() > 0.4 {
            self.scroll_x += scroll_x_diff * 0.36;
            true
        } else {
            self.scroll_x = self.scroll_x_target;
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

        if self.open_anim.is_moving() || scrolling || scrolling_x || copied_msg.is_some() {
            window.request_animation_frame();
        }

        let vp = window.viewport_size();
        let win_w = f32::from(vp.width).max(320.0);
        let win_h = f32::from(vp.height).max(240.0);
        let card_w = (win_w - 16.0).min(POPUP_W - 16.0).max(280.0);
        let full_h = (win_h - 16.0).min(POPUP_H - 16.0).max(200.0);
        let card_h = full_h * (0.93 + 0.07 * open_t);
        let body_h = (card_h - HEADER_H - FOOTER_H).max(80.0);
        let card_top = (win_h - card_h) * 0.5;
        self.viewport_top_y = card_top + HEADER_H;
        self.viewport_bottom_y = self.viewport_top_y + body_h;
        self.viewport_left_x = (win_w - card_w) * 0.5 + LINE_PAD_X + GUTTER_W + 10.0;
        self.viewport_right_x = (win_w + card_w) * 0.5 - LINE_PAD_X - 10.0;
        self.last_card_w = card_w;

        let max_s = self.max_scroll(win_h);
        let clamped_scroll = self.scroll_y.clamp(0.0, max_s);
        let max_s_x = self.max_scroll_x(card_w);
        let clamped_scroll_x = self.scroll_x.clamp(0.0, max_s_x);
        let h_code_view_w = (card_w - LINE_PAD_X * 2.0 - GUTTER_W - 22.0).max(120.0);
        let h_content_w = (self.max_line_chars as f32 * 7.6 + 48.0).max(h_code_view_w);
        let h_thumb_ratio = (h_code_view_w / h_content_w).clamp(0.10, 1.0);
        let h_track_w = (h_code_view_w - 8.0).max(24.0);
        let h_thumb_w = (h_track_w * h_thumb_ratio).max(26.0);
        let h_scroll_frac = if max_s_x > 0.5 {
            (clamped_scroll_x / max_s_x).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let h_thumb_left = LINE_PAD_X + GUTTER_W + 10.0 + (h_track_w - h_thumb_w) * h_scroll_frac;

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
        let lh = self.line_h();
        let start_idx = (clamped_scroll / lh).floor().max(0.0) as usize;
        let y_rem = -(clamped_scroll % lh);
        let vis_count = (body_h / lh).ceil() as usize + 2;
        let end_idx = (start_idx + vis_count).min(self.lines.len());

        let total_lines = self.lines.len();
        let thumb_ratio = if total_lines == 0 {
            1.0
        } else {
            (body_h / (total_lines as f32 * lh).max(body_h)).clamp(0.08, 1.0)
        };
        let track_h = (body_h - 10.0).max(20.0);
        let thumb_h = (track_h * thumb_ratio).max(22.0);
        let scroll_frac = if max_s > 0.5 {
            (clamped_scroll / max_s).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let thumb_top = 5.0 + (track_h - thumb_h) * scroll_frac;
        let pinned = self.pinned;
        let has_lines = !self.loading && !self.lines.is_empty();
        let has_sel = self.has_non_empty_selection();
        let ordered_sel = self.active_ordered_sel();
        let sel_bg = with_alpha_hsla(p.accent, 0.34);

        self.visible_layouts.clear();

        let mut line_rows = Vec::with_capacity(end_idx.saturating_sub(start_idx));
        for i in start_idx..end_idx {
            let ln = &self.lines[i];
            let (bg, fg) = if ln.starts_with("@@") {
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

            let display_str: SharedString = if ln.is_empty() {
                " ".into()
            } else {
                ln.clone().into()
            };
            let display_len = display_str.len();
            let mut styled = StyledText::new(display_str.clone());
            if let Some((start, end)) = ordered_sel {
                if let Some(r) = line_sel_range(i, ln.len(), start, end) {
                    let hl_range = if ln.is_empty() && i > start.line && i < end.line {
                        Some(0..1.min(display_len))
                    } else if r.start < r.end {
                        let s = clamp_char_boundary(&display_str, r.start);
                        let e = clamp_char_boundary(&display_str, r.end);
                        if s < e && e <= display_len {
                            Some(s..e)
                        } else {
                            None
                        }
                    } else {
                        None
                    };
                    if let Some(valid_r) = hl_range {
                        styled = styled.with_highlights([(
                            valid_r,
                            HighlightStyle {
                                background_color: Some(sel_bg),
                                ..Default::default()
                            },
                        )]);
                    }
                }
            }
            let layout = styled.layout().clone();
            self.visible_layouts.push((i, layout));

            let line_has_sel = ordered_sel
                .and_then(|(s, e)| line_sel_range(i, ln.len(), s, e))
                .is_some();

            line_rows.push(
                div()
                    .w_full()
                    .h(px(lh))
                    .px(px(LINE_PAD_X))
                    .bg(bg)
                    .flex()
                    .items_center()
                    .gap(px(10.0))
                    .child(
                        div()
                            .w(px(GUTTER_W))
                            .flex_shrink_0()
                            .text_size(p.fs(10.0))
                            .text_color(if line_has_sel { p.accent } else { p.text_muted })
                            .child(format!("{:>4}", i + 1)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .overflow_hidden()
                            .relative()
                            .child(
                                div()
                                    .absolute()
                                    .top_0()
                                    .bottom_0()
                                    .left(px(-clamped_scroll_x))
                                    .flex()
                                    .items_center()
                                    .whitespace_nowrap()
                                    .text_size(p.fs(11.3))
                                    .text_color(fg)
                                    .child(styled),
                            ),
                    ),
            );
        }

        let mut root = div()
            .key_context("HyperGitDiffPopup")
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(|this, _: &CloseDiffPopup, _, cx| {
                this.begin_close(cx);
            }))
            .on_action(cx.listener(|this, _: &CopyDiffPopup, _, cx| {
                this.copy_selection_or_all(cx);
            }))
            .on_action(cx.listener(|this, _: &SelectAllDiffPopup, _, cx| {
                if !this.lines.is_empty() {
                    let last = this.lines.len() - 1;
                    this.sel_anchor = Some(DiffPos { line: 0, col: 0 });
                    this.sel_head = Some(DiffPos {
                        line: last,
                        col: this.lines[last].len(),
                    });
                    cx.notify();
                }
            }))
            .size_full()
            .bg(Hsla::from(rgba(0)))
            .flex()
            .items_center()
            .justify_center()
            .on_scroll(cx.listener(|this, ev: &ScrollEvent, _, cx| {
                let d = ev.delta.pixel_delta(px(38.0));
                let dy = f32::from(d.y);
                let dx = f32::from(d.x);
                let cw = this.last_card_w;
                if ev.modifiers.shift && dx.abs() < 0.1 {
                    this.scroll_x_by(-dy, cw, cx);
                } else {
                    if dy.abs() > 0.01 {
                        this.scroll_by(-dy, cx);
                    }
                    if dx.abs() > 0.01 {
                        this.scroll_x_by(-dx, cw, cx);
                    }
                }
            }))
            .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, _, cx| {
                if !this.selecting {
                    return;
                }
                if !platform::is_left_mouse_down() {
                    this.selecting = false;
                    cx.notify();
                    return;
                }
                let py = f32::from(ev.position.y);
                let px_x = f32::from(ev.position.x);
                if py < this.viewport_top_y + 18.0 {
                    this.scroll_by(-14.0, cx);
                } else if py > this.viewport_bottom_y - 18.0 {
                    this.scroll_by(14.0, cx);
                }
                let cw = this.last_card_w;
                if px_x < this.viewport_left_x + 24.0 {
                    this.scroll_x_by(-18.0, cw, cx);
                } else if px_x > this.viewport_right_x - 24.0 {
                    this.scroll_x_by(18.0, cw, cx);
                }
                let pos = this.hit_test_diff_pos(ev.position);
                if this.sel_head != Some(pos) {
                    this.sel_head = Some(pos);
                    cx.notify();
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    if this.selecting {
                        this.selecting = false;
                        cx.notify();
                    }
                }),
            );

        if let Some(ref font) = p.font_family {
            root = root.font_family(font.clone());
        }

        let copy_btn_label = if copied_msg.is_some() {
            p.tr("Copied!")
        } else if has_sel {
            p.tr("Copy Sel")
        } else {
            p.tr("Copy")
        };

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
                // Inset rounded header wash & top rim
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
                                                        .text_size(p.fs(10.0))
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
                                            .text_size(p.fs(10.2))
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
                                            .text_size(p.fs(10.2))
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
                                                this.copy_selection_or_all(cx);
                                            }))
                                            .child(
                                                svg()
                                                    .path(if is_copied {
                                                        IconName::Check.path()
                                                    } else {
                                                        IconName::Copy.path()
                                                    })
                                                    .size(px(11.0))
                                                    .text_color(if is_copied {
                                                        p.ok
                                                    } else {
                                                        p.text_dim
                                                    }),
                                            )
                                            .child(
                                                div()
                                                    .text_size(p.fs(10.0))
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(if is_copied {
                                                        p.ok
                                                    } else {
                                                        p.text_dim
                                                    })
                                                    .child(copy_btn_label),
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
                                                .path(if pinned {
                                                    IconName::Pin.path()
                                                } else {
                                                    IconName::PinOff.path()
                                                })
                                                .size(px(11.0))
                                                .text_color(if pinned {
                                                    p.accent
                                                } else {
                                                    p.text_dim
                                                }),
                                        )
                                        .child(
                                            div()
                                                .text_size(p.fs(10.0))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(if pinned {
                                                    p.accent
                                                } else {
                                                    p.text_dim
                                                })
                                                .child(if pinned {
                                                    p.tr("Pinned")
                                                } else {
                                                    p.tr("Pin")
                                                }),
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
                // Virtualized Scrollable & Selectable Diff Viewport
                .child(
                    div()
                        .id("dp-code-viewport")
                        .flex_1()
                        .min_h_0()
                        .relative()
                        .overflow_hidden()
                        .bg(p.input_bg)
                        .cursor_text()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, ev: &MouseDownEvent, window, cx| {
                                if this.loading || this.lines.is_empty() {
                                    return;
                                }
                                if this.pinned {
                                    window.focus(&this.focus_handle, cx);
                                }
                                let pos = this.hit_test_diff_pos(ev.position);
                                if ev.click_count >= 3 {
                                    let line_len = this.lines[pos.line].len();
                                    this.sel_anchor = Some(DiffPos { line: pos.line, col: 0 });
                                    this.sel_head = Some(DiffPos {
                                        line: pos.line,
                                        col: line_len,
                                    });
                                    this.selecting = false;
                                } else if ev.click_count == 2 {
                                    let (ws, we) =
                                        word_bounds_at(&this.lines[pos.line], pos.col);
                                    this.sel_anchor = Some(DiffPos {
                                        line: pos.line,
                                        col: ws,
                                    });
                                    this.sel_head = Some(DiffPos {
                                        line: pos.line,
                                        col: we,
                                    });
                                    this.selecting = false;
                                } else if ev.modifiers.shift && this.sel_anchor.is_some() {
                                    this.sel_head = Some(pos);
                                    this.selecting = true;
                                } else {
                                    this.sel_anchor = Some(pos);
                                    this.sel_head = Some(pos);
                                    this.selecting = true;
                                }
                                cx.notify();
                            }),
                        )
                        .when(self.loading, |el| {
                            el.flex().items_center().justify_center().child(
                                div()
                                    .text_size(p.fs(12.0))
                                    .text_color(p.text_dim)
                                    .child(p.tr("Loading diff preview…")),
                            )
                        })
                        .when(!self.loading && self.lines.is_empty(), |el| {
                            el.flex().items_center().justify_center().child(
                                div()
                                    .text_size(p.fs(12.0))
                                    .text_color(p.text_muted)
                                    .child(p.tr("No diff content.")),
                            )
                        })
                        .when(!self.loading && !self.lines.is_empty(), |el| {
                            el.child(
                                div()
                                    .absolute()
                                    .top(px(y_rem))
                                    .left_0()
                                    .right(px(10.0))
                                    .flex()
                                    .flex_col()
                                    .children(line_rows),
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
                            .when(max_s_x > 0.5, |el2| {
                                el2.child(
                                    div()
                                        .absolute()
                                        .bottom(px(4.0))
                                        .left(px(h_thumb_left))
                                        .w(px(h_thumb_w))
                                        .h(px(4.0))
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
                        .text_size(p.fs(10.4))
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
                                    p.tr("Pinned · Drag to select · Ctrl+C copies · Ctrl+A all · Esc to close")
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

#[cfg(test)]
mod tests {
    use super::{
        clamp_char_boundary, extract_selected_text, line_sel_range, ordered_selection,
        word_bounds_at, DiffPos,
    };

    #[test]
    fn single_line_and_reversed_partial_selection() {
        let lines = vec!["+import { foo } from 'bar';".to_string()];
        let a = DiffPos { line: 0, col: 10 };
        let b = DiffPos { line: 0, col: 13 };
        assert_eq!(extract_selected_text(&lines, a, b), "foo");
        assert_eq!(extract_selected_text(&lines, b, a), "foo");
        assert_eq!(extract_selected_text(&lines, a, a), "");
    }

    #[test]
    fn multiline_selection_across_empty_lines() {
        let lines = vec![
            "alpha one".to_string(),
            "".to_string(),
            "gamma three".to_string(),
        ];
        let start = DiffPos { line: 0, col: 6 };
        let end = DiffPos { line: 2, col: 5 };
        assert_eq!(extract_selected_text(&lines, start, end), "one\n\ngamma");
        assert_eq!(extract_selected_text(&lines, end, start), "one\n\ngamma");
        let (s, e) = ordered_selection(end, start);
        assert_eq!(line_sel_range(0, 9, s, e), Some(6..9));
        assert_eq!(line_sel_range(1, 0, s, e), Some(0..0));
        assert_eq!(line_sel_range(2, 11, s, e), Some(0..5));
    }

    #[test]
    fn utf8_boundary_clamp_and_word_bounds() {
        let s = "+const msg = \"héllo_world\";";
        assert!(s.is_char_boundary(clamp_char_boundary(s, 16)));
        let (ws, we) = word_bounds_at("fn quick_update(x: i32)", 6);
        assert_eq!(&"fn quick_update(x: i32)"[ws..we], "quick_update");
        let (ws2, we2) = word_bounds_at("hello", 99);
        assert_eq!(&"hello"[ws2..we2], "hello");
    }
}
