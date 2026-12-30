//! 240 Hz Liquid Glass guided "Publish / Link Folder to GitHub" modal window.
//!
//! Opens centered on the active monitor with full keyboard/paste focus so users can
//! create an empty repo on GitHub in 1 click, paste its URL, inspect pre-flight safety
//! warnings (`.env`, keys, `>50 MB` files), auto-scaffold `.gitignore` / `README.md` /
//! `LICENSE` without overwriting existing files, and push in one atomic flow.

use std::collections::HashMap;
use std::path::Path;
use std::time::Instant;

use gpui_kit::assets::IconName;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::git::{self, GitignoreTemplate, PreflightReport};
use crate::spring::{Motion, SpringSpec};
use crate::theme::{Palette, WindowMaterial};
use crate::view::{HyperGitView, display_path, lerp_hsla, vec_icon};
use crate::win::platform;

pub const PUBLISH_W: f32 = 660.0;
pub const PUBLISH_H: f32 = 710.0;
const HEADER_H: f32 = 54.0;
const FOOTER_H: f32 = 52.0;

pub struct PublishRepoView {
    hwnd: isize,
    dir: String,
    folder_name: String,
    palette: Palette,
    reduced: bool,
    parent: WeakEntity<HyperGitView>,

    epoch: Instant,
    open_anim: Motion,
    toggle_springs: HashMap<String, Motion>,
    closing: bool,
    notified_close: bool,

    preflight: PreflightReport,
    scanning: bool,
    busy: bool,
    status_err: Option<(String, bool)>,

    template: GitignoreTemplate,
    create_gitignore: bool,
    create_readme: bool,
    create_license: bool,

    remote_input: Entity<InputState>,
    branch_input: Entity<InputState>,
    commit_input: Entity<InputState>,
    focus_handle: FocusHandle,
    _subs: Vec<Subscription>,
}

impl PublishRepoView {
    pub fn new(
        hwnd: isize,
        dir: String,
        palette: Palette,
        reduced: bool,
        parent: WeakEntity<HyperGitView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let folder_name = Path::new(&dir)
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("my-project")
            .to_string();

        let mut open_anim = Motion::at(SpringSpec::new(28.0, 0.80), if reduced { 1.0 } else { 0.0 });
        if !reduced {
            open_anim.set_target_with(1.0, SpringSpec::new(28.0, 0.80), 0.0, true);
        }

        let remote_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("https://github.com/you/repo.git  or  git@github.com:…")
        });
        let branch_input = cx.new(|cx| {
            let mut s = InputState::new(window, cx).placeholder("main");
            s.set_value("main", window, cx);
            s
        });
        let commit_input = cx.new(|cx| {
            let mut s = InputState::new(window, cx).placeholder(palette.tr("Initial commit"));
            s.set_value("Initial commit", window, cx);
            s
        });

        let subs = vec![
            cx.subscribe(&remote_input, |this, _, _ev: &InputEvent, cx| {
                this.status_err = None;
                cx.notify();
            }),
            cx.subscribe(&branch_input, |_this, _, _ev: &InputEvent, cx| {
                cx.notify();
            }),
            cx.subscribe(&commit_input, |_this, _, _ev: &InputEvent, cx| {
                cx.notify();
            }),
        ];

        // Focus remote URL immediately for zero-friction Ctrl+V pasting!
        remote_input.update(cx, |inp, cx| inp.focus(window, cx));

        let mut this = Self {
            hwnd,
            dir: dir.clone(),
            folder_name,
            palette,
            reduced,
            parent,
            epoch: Instant::now(),
            open_anim,
            toggle_springs: HashMap::new(),
            closing: false,
            notified_close: false,
            preflight: PreflightReport::default(),
            scanning: true,
            busy: false,
            status_err: None,
            template: GitignoreTemplate::Auto,
            create_gitignore: true,
            create_readme: true,
            create_license: false,
            remote_input,
            branch_input,
            commit_input,
            focus_handle: cx.focus_handle(),
            _subs: subs,
        };

        cx.spawn(async move |this, cx| {
            let rep = cx
                .background_executor()
                .spawn(async move { git::scan_workspace_preflight(&dir) })
                .await;
            let _ = this.update(cx, |v, cx| {
                v.create_gitignore = !rep.has_gitignore;
                v.create_readme = !rep.has_readme;
                v.create_license = false;
                v.preflight = rep;
                v.scanning = false;
                cx.notify();
            });
        })
        .detach();

        this.sample_toggle("tog-gi", true, 0.0);
        this.sample_toggle("tog-rm", true, 0.0);
        this.sample_toggle("tog-lic", false, 0.0);
        this
    }

    fn sample_toggle(&mut self, id: &str, on: bool, now: f64) -> f32 {
        let target = if on { 1.0 } else { 0.0 };
        let spec = if self.reduced {
            SpringSpec::critical(80.0)
        } else {
            SpringSpec::new(34.0, 0.72)
        };
        let m = self
            .toggle_springs
            .entry(id.to_string())
            .or_insert_with(|| Motion::at(spec, target));
        if (m.target() - target).abs() > 0.001 {
            m.set_target_with(target, spec, now, !self.reduced);
        }
        m.sample(now).clamp(0.0, 1.0)
    }

    fn begin_close(&mut self, cx: &mut Context<Self>) {
        if self.closing {
            return;
        }
        self.closing = true;
        if !self.notified_close {
            self.notified_close = true;
            let _ = self.parent.update(cx, |v, cx| v.on_publish_closed(cx));
        }
        let now = self.epoch.elapsed().as_secs_f64();
        self.open_anim
            .set_target_with(0.0, SpringSpec::critical(48.0), now, !self.reduced);
        cx.notify();
    }

    fn folder_slug(&self) -> String {
        self.folder_name
            .chars()
            .map(|c| {
                if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' {
                    c
                } else {
                    '-'
                }
            })
            .collect()
    }

    fn submit_publish(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let url = self.remote_input.read(cx).value().to_string();
        if !git::is_valid_remote_url(&url) {
            self.status_err = Some((
                self.palette.tr("Paste a valid Git remote URL (https://…, git@…, ssh://…) or local bare repo path.").into(),
                false,
            ));
            cx.notify();
            return;
        }
        let branch = self.branch_input.read(cx).value().to_string();
        let msg = self.commit_input.read(cx).value().to_string();
        let dir = self.dir.clone();
        let tpl = self.template;
        let mk_gi = self.create_gitignore;
        let mk_rm = self.create_readme;
        let mk_lic = self.create_license;

        self.busy = true;
        self.status_err = None;
        cx.notify();

        cx.spawn(async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move {
                    git::publish_folder_to_remote(&dir, &url, &branch, &msg, tpl, mk_gi, mk_rm, mk_lic)
                })
                .await;
            let _ = this.update(cx, |v, cx| {
                v.busy = false;
                if res.ok {
                    let published_dir = v.dir.clone();
                    let _ = v.parent.update(cx, |parent, cx| {
                        parent.on_repo_published(published_dir, cx);
                    });
                    v.begin_close(cx);
                } else {
                    v.status_err = Some((res.message, res.auth_error));
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn render_toggle_row(
        &mut self,
        id: &'static str,
        label: &'static str,
        badge: Option<&'static str>,
        checked: bool,
        now: f64,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Stateful<Div> {
        let slide_t = self.sample_toggle(id, checked, now);
        let p = &self.palette;
        let hov = p.surface_hover;
        let squish = 2.6 * (std::f32::consts::PI * slide_t).sin().max(0.0);
        let thumb_w = 14.0 + squish;
        let thumb_left = 2.0 + (16.0 - squish) * slide_t;
        let track_bg = lerp_hsla(p.surface_active, p.accent, slide_t);
        let track_rim = if p.is_liquid {
            p.liquid_lens_rim
        } else {
            lerp_hsla(p.border, p.accent_border, slide_t)
        };

        div()
            .id(ElementId::Name(id.into()))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(10.0))
            .px(px(7.0))
            .py(px(5.0))
            .rounded(px(9.0))
            .cursor_pointer()
            .hover(move |s| s.bg(hov))
            .on_click(on_click)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(7.0))
                    .child(div().text_size(px(11.6)).text_color(p.text).child(p.tr(label)))
                    .when_some(badge, |el, b| {
                        el.child(
                            div()
                                .px(px(5.5))
                                .py(px(1.0))
                                .rounded(px(5.0))
                                .bg(p.ok_bg)
                                .text_color(p.ok)
                                .text_size(px(9.2))
                                .font_weight(FontWeight::MEDIUM)
                                .child(p.tr(b)),
                        )
                    }),
            )
            .child(
                div()
                    .relative()
                    .w(px(36.0))
                    .h(px(20.0))
                    .flex_shrink_0()
                    .rounded(px(99.0))
                    .bg(track_bg)
                    .border_1()
                    .border_color(track_rim)
                    .child(
                        div()
                            .absolute()
                            .top(px(2.0))
                            .left(px(thumb_left))
                            .w(px(thumb_w))
                            .h(px(14.0))
                            .rounded(px(99.0))
                            .bg(rgb(0xFFFFFF))
                            .shadow_sm(),
                    ),
            )
    }

    fn host_chip(
        &self,
        id: &'static str,
        label: &'static str,
        url: String,
    ) -> Stateful<Div> {
        let p = &self.palette;
        let hov = p.surface_hover;
        let hov_bdr = p.border_strong;
        div()
            .id(ElementId::Name(id.into()))
            .px(px(9.0))
            .py(px(5.5))
            .rounded(px(9.0))
            .bg(p.input_bg)
            .border_1()
            .border_color(p.border)
            .flex()
            .items_center()
            .gap(px(5.0))
            .text_size(px(11.0))
            .font_weight(FontWeight::MEDIUM)
            .text_color(p.text_dim)
            .cursor_pointer()
            .hover(move |s| s.bg(hov).border_color(hov_bdr))
            .on_click(move |_, _, _| {
                platform::open_url(&url);
            })
            .child(label)
            .child(vec_icon(IconName::ExternalLink, 10.5, p.text_muted))
    }
}

impl Render for PublishRepoView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let now = self.epoch.elapsed().as_secs_f64();
        let open_t = self.open_anim.sample(now).clamp(0.0, 1.0);

        if self.closing && open_t <= 0.02 && !self.open_anim.is_moving() {
            platform::detach_glass(self.hwnd);
            window.remove_window();
            return div().into_any_element();
        }

        let vp = window.viewport_size();
        let win_w = f32::from(vp.width).max(320.0);
        let win_h = f32::from(vp.height).max(260.0);
        let card_w = (win_w - 16.0).min(PUBLISH_W - 16.0).max(300.0);
        let full_h = (win_h - 16.0).min(PUBLISH_H - 16.0).max(240.0);
        let card_h = full_h * (0.94 + 0.06 * open_t);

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
            with_alpha(p.popover_bg, 0.97)
        };
        let slug = self.folder_slug();
        let gh_url = format!("https://github.com/new?name={slug}");
        let remote_val = self.remote_input.read(cx).value().to_string();
        let url_trimmed = remote_val.trim().to_string();
        let url_valid = git::is_valid_remote_url(&url_trimmed);
        let remote_focused = self.remote_input.read(cx).focus_handle(cx).is_focused(window);
        let branch_focused = self.branch_input.read(cx).focus_handle(cx).is_focused(window);
        let commit_focused = self.commit_input.read(cx).focus_handle(cx).is_focused(window);
        let has_git = self.preflight.has_git;
        let has_origin = self.preflight.has_origin;
        let detected = self.preflight.detected;
        let warnings = self.preflight.warnings.clone();
        let has_gi = self.preflight.has_gitignore;
        let has_rm = self.preflight.has_readme;
        let has_lic = self.preflight.has_license;
        let mk_gi = self.create_gitignore;
        let mk_rm = self.create_readme;
        let mk_lic = self.create_license;
        let busy = self.busy;
        let scanning = self.scanning;
        let status_err = self.status_err.clone();
        let cur_tpl = self.template;

        let t_gi_row = self.render_toggle_row(
            "tog-gi",
            "Starter .gitignore",
            if has_gi { Some("Exists · won't overwrite") } else { None },
            mk_gi,
            now,
            cx.listener(|this, _, _, cx| {
                this.create_gitignore = !this.create_gitignore;
                cx.notify();
            }),
        );
        let t_rm_row = self.render_toggle_row(
            "tog-rm",
            "Starter README.md",
            if has_rm { Some("Exists") } else { None },
            mk_rm,
            now,
            cx.listener(|this, _, _, cx| {
                this.create_readme = !this.create_readme;
                cx.notify();
            }),
        );
        let t_lic_row = self.render_toggle_row(
            "tog-lic",
            "MIT LICENSE",
            if has_lic { Some("Exists") } else { None },
            mk_lic,
            now,
            cx.listener(|this, _, _, cx| {
                this.create_license = !this.create_license;
                cx.notify();
            }),
        );

        let mut root = div()
            .track_focus(&self.focus_handle)
            .size_full()
            .bg(Hsla::from(rgba(0)))
            .flex()
            .items_center()
            .justify_center();

        if let Some(ref font) = p.font_family {
            root = root.font_family(font.clone());
        }

        let out = root.child(
            div()
                .w(px(card_w))
                .h(px(card_h))
                .opacity(open_t)
                .rounded(px(22.0))
                .bg(card_bg)
                .border_1()
                .border_color(p.border_strong)
                .shadow_lg()
                .overflow_hidden()
                .relative()
                .flex()
                .flex_col()
                // Inset rounded header wash & top specular rim (zero corner bleed!)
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
                                        .w(px(32.0))
                                        .h(px(32.0))
                                        .flex_shrink_0()
                                        .rounded(px(10.0))
                                        .bg(p.accent_soft)
                                        .border_1()
                                        .border_color(p.accent_border)
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .child(vec_icon(IconName::FolderGit2, 16.0, p.accent)),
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
                                                        .text_size(px(13.6))
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_color(p.text)
                                                        .child(p.tr("Publish to GitHub")),
                                                )
                                                .child(
                                                    div()
                                                        .px(px(6.0))
                                                        .py(px(1.0))
                                                        .rounded(px(6.0))
                                                        .bg(if has_origin { p.ok_bg } else if has_git { p.warn_bg } else { p.accent_soft })
                                                        .text_color(if has_origin { p.ok } else if has_git { p.warn } else { p.accent })
                                                        .text_size(px(9.5))
                                                        .font_weight(FontWeight::BOLD)
                                                        .child(if has_origin { p.tr("HAS ORIGIN") } else if has_git { p.tr("EXISTING GIT") } else { p.tr("NEW REPO") }),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(10.5))
                                                .text_color(p.text_muted)
                                                .truncate()
                                                .child(format!("{}  ·  {}", self.folder_name, display_path(&self.dir))),
                                        ),
                                ),
                        )
                        .child(
                            div()
                                .id("pub-close-x")
                                .w(px(28.0))
                                .h(px(28.0))
                                .rounded(px(9.0))
                                .border_1()
                                .border_color(Hsla::from(rgba(0)))
                                .flex()
                                .items_center()
                                .justify_center()
                                .cursor_pointer()
                                .hover(|s| s.bg(p.surface_hover).border_color(p.border_strong))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.begin_close(cx);
                                }))
                                .child(vec_icon(IconName::X, 14.0, p.text_dim)),
                        ),
                )
                // Scrollable Body
                .child(
                    div()
                        .id("pub-body-scroll")
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .p(px(12.0))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(8.0))
                                // ---- STEP 1: Create Remote Repo ----
                                .child(
                                    div()
                                        .p(px(10.0))
                                        .rounded(px(14.0))
                                        .bg(p.surface)
                                        .border_1()
                                        .border_color(p.border)
                                        .flex()
                                        .flex_col()
                                        .gap(px(8.0))
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap(px(7.0))
                                                .child(step_badge("1", &p))
                                                .child(
                                                    div()
                                                        .text_size(px(12.0))
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .text_color(p.text)
                                                        .child(p.tr("Create an empty remote repository")),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .text_size(px(10.8))
                                                .text_color(p.text_dim)
                                                .child(p.tr("Leave README, .gitignore, and License unchecked on GitHub so HyperGit can push cleanly with zero merge conflicts.")),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap(px(6.0))
                                                .child(
                                                    div()
                                                        .id("pub-open-gh")
                                                        .px(px(11.5))
                                                        .py(px(6.0))
                                                        .rounded(px(9.5))
                                                        .bg(p.accent)
                                                        .text_color(p.accent_fg)
                                                        .flex()
                                                        .items_center()
                                                        .gap(px(6.0))
                                                        .text_size(px(11.2))
                                                        .font_weight(FontWeight::SEMIBOLD)
                                                        .cursor_pointer()
                                                        .hover(|s| s.opacity(0.92))
                                                        .active(|s| s.opacity(0.84))
                                                        .on_click(move |_, _, _| {
                                                            platform::open_url(&gh_url);
                                                        })
                                                        .child(p.tr("Open GitHub New Repo"))
                                                        .child(vec_icon(IconName::ExternalLink, 11.5, p.accent_fg)),
                                                )
                                                .child(self.host_chip("pub-open-gl", "GitLab", "https://gitlab.com/projects/new".into()))
                                                .child(self.host_chip("pub-open-bb", "Bitbucket", "https://bitbucket.org/repo/create".into())),
                                        ),
                                )
                                // ---- STEP 2: Paste Remote URL & Branch ----
                                .child(
                                    div()
                                        .p(px(10.0))
                                        .rounded(px(14.0))
                                        .bg(p.surface)
                                        .border_1()
                                        .border_color(p.border)
                                        .flex()
                                        .flex_col()
                                        .gap(px(8.0))
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .gap(px(7.0))
                                                        .child(step_badge("2", &p))
                                                        .child(
                                                            div()
                                                                .text_size(px(12.0))
                                                                .font_weight(FontWeight::SEMIBOLD)
                                                                .text_color(p.text)
                                                                .child(p.tr("Paste the repository URL")),
                                                        ),
                                                )
                                                .when(!url_trimmed.is_empty(), |el| {
                                                    el.child(
                                                        div()
                                                            .px(px(6.5))
                                                            .py(px(1.5))
                                                            .rounded(px(99.0))
                                                            .bg(if url_valid { p.ok_bg } else { p.danger_bg })
                                                            .text_color(if url_valid { p.ok } else { p.danger })
                                                            .text_size(px(9.6))
                                                            .font_weight(FontWeight::SEMIBOLD)
                                                            .child(if url_valid { p.tr("Valid URL") } else { p.tr("Check URL") }),
                                                    )
                                                }),
                                        )
                                        .child(
                                            div()
                                                .rounded(px(10.0))
                                                .border_1()
                                                .border_color(if remote_focused {
                                                    p.accent
                                                } else if !url_trimmed.is_empty() && !url_valid {
                                                    p.danger
                                                } else {
                                                    p.border
                                                })
                                                .bg(p.input_bg)
                                                .px(px(2.0))
                                                .py(px(2.0))
                                                .child(Input::new(&self.remote_input).appearance(false)),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .gap(px(8.0))
                                                .child(
                                                    div()
                                                        .w(px(155.0))
                                                        .flex_shrink_0()
                                                        .flex()
                                                        .flex_col()
                                                        .gap(px(3.5))
                                                        .child(div().text_size(px(9.8)).font_weight(FontWeight::MEDIUM).text_color(p.text_muted).child(p.tr("BRANCH")))
                                                        .child(
                                                            div()
                                                                .rounded(px(9.0))
                                                                .border_1()
                                                                .border_color(if branch_focused { p.accent } else { p.border })
                                                                .bg(p.input_bg)
                                                                .child(Input::new(&self.branch_input).appearance(false)),
                                                        ),
                                                )
                                                .child(
                                                    div()
                                                        .flex_1()
                                                        .min_w_0()
                                                        .flex()
                                                        .flex_col()
                                                        .gap(px(3.5))
                                                        .child(div().text_size(px(9.8)).font_weight(FontWeight::MEDIUM).text_color(p.text_muted).child(p.tr("INITIAL COMMIT MESSAGE")))
                                                        .child(
                                                            div()
                                                                .rounded(px(9.0))
                                                                .border_1()
                                                                .border_color(if commit_focused { p.accent } else { p.border })
                                                                .bg(p.input_bg)
                                                                .child(Input::new(&self.commit_input).appearance(false)),
                                                        ),
                                                ),
                                        ),
                                )
                                // ---- STEP 3: Essentials & Guardrails ----
                                .child(
                                    div()
                                        .p(px(10.0))
                                        .rounded(px(14.0))
                                        .bg(p.surface)
                                        .border_1()
                                        .border_color(p.border)
                                        .flex()
                                        .flex_col()
                                        .gap(px(7.0))
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .gap(px(7.0))
                                                        .child(step_badge("3", &p))
                                                        .child(
                                                            div()
                                                                .text_size(px(12.0))
                                                                .font_weight(FontWeight::SEMIBOLD)
                                                                .text_color(p.text)
                                                                .child(p.tr("Repo essentials & safety check")),
                                                        ),
                                                )
                                                .child(
                                                    div()
                                                        .text_size(px(9.8))
                                                        .text_color(p.text_muted)
                                                        .child(if scanning {
                                                            p.tr("Scanning…").to_string()
                                                        } else {
                                                            p.tr_format("Detected: {} · {} files", &[detected.label(), &self.preflight.file_count.to_string()])
                                                        }),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .flex_wrap()
                                                .gap(px(4.5))
                                                .children(GitignoreTemplate::ALL.into_iter().map(|tpl| {
                                                    let active = cur_tpl == tpl;
                                                    let lbl = if tpl == GitignoreTemplate::Auto {
                                                        p.tr_format("Auto ({})", &[detected.label()])
                                                    } else {
                                                        p.tr(tpl.label()).to_string()
                                                    };
                                                    let hov = p.surface_hover;
                                                    let hov_bdr = p.border_strong;
                                                    div()
                                                        .id(ElementId::Name(format!("pub-tpl-{}", tpl.label()).into()))
                                                        .px(px(8.0))
                                                        .py(px(3.5))
                                                        .rounded(px(8.0))
                                                        .bg(if active {
                                                            if p.is_liquid { p.liquid_lens_bg } else { p.accent_soft }
                                                        } else {
                                                            p.input_bg
                                                        })
                                                        .border_1()
                                                        .border_color(if active {
                                                            if p.is_liquid { p.liquid_lens_rim } else { p.accent_border }
                                                        } else {
                                                            p.border
                                                        })
                                                        .text_size(px(10.3))
                                                        .font_weight(if active { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM })
                                                        .text_color(if active {
                                                            if p.is_liquid { p.text } else { p.accent }
                                                        } else {
                                                            p.text_dim
                                                        })
                                                        .cursor_pointer()
                                                        .hover(move |s| if active { s } else { s.bg(hov).border_color(hov_bdr) })
                                                        .on_click(cx.listener(move |this, _, _, cx| {
                                                            this.template = tpl;
                                                            if tpl != GitignoreTemplate::None && !this.preflight.has_gitignore {
                                                                this.create_gitignore = true;
                                                            }
                                                            cx.notify();
                                                        }))
                                                        .child(lbl)
                                                })),
                                        )
                                        .child(div().flex().flex_col().gap(px(1.0)).child(t_gi_row).child(t_rm_row).child(t_lic_row))
                                        // Pre-flight Safety Warning Banner
                                        .when(!warnings.is_empty(), |el| {
                                            el.child(
                                                div()
                                                    .mt(px(2.0))
                                                    .p(px(9.0))
                                                    .rounded(px(10.0))
                                                    .bg(p.warn_bg)
                                                    .border_1()
                                                    .border_color(p.warn)
                                                    .flex()
                                                    .flex_col()
                                                    .gap(px(3.5))
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .items_center()
                                                            .gap(px(6.0))
                                                            .child(vec_icon(IconName::TriangleAlert, 13.0, p.warn))
                                                            .child(
                                                                div()
                                                                    .text_size(px(10.8))
                                                                    .font_weight(FontWeight::BOLD)
                                                                    .text_color(p.text)
                                                                    .child(p.tr("Pre-flight safety heads-up")),
                                                            ),
                                                    )
                                                    .children(warnings.into_iter().map(|w| {
                                                        div()
                                                            .text_size(px(10.2))
                                                            .text_color(p.text_dim)
                                                            .child(format!("• {w}"))
                                                    }))
                                                    .child(
                                                        div()
                                                            .text_size(px(9.6))
                                                            .text_color(p.text_muted)
                                                            .child(p.tr("Tip: Starter .gitignore automatically excludes .env, *.pem, and *.key files.")),
                                                    ),
                                            )
                                        }),
                                )
                                // Inline Error Banner
                                .when_some(status_err, |el, (msg, auth_err)| {
                                    el.child(
                                        div()
                                            .p(px(9.5))
                                            .rounded(px(11.0))
                                            .bg(p.danger_bg)
                                            .border_1()
                                            .border_color(p.danger)
                                            .flex()
                                            .flex_col()
                                            .gap(px(3.0))
                                            .child(
                                                div()
                                                    .text_size(px(10.8))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(p.danger)
                                                    .child(if crate::i18n::is_korean(&p.language) { format!("{}: {}", p.tr("Publish failed"), msg) } else { msg }),
                                            )
                                            .when(auth_err, |col| {
                                                col.child(
                                                    div()
                                                        .text_size(px(10.0))
                                                        .text_color(p.text_dim)
                                                        .child(p.tr("Sign in via HyperGit's Accounts tab (browser OAuth) and try again.")),
                                                )
                                            }),
                                    )
                                }),
                        ),
                )
                // Footer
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
                        .child(
                            div()
                                .text_size(px(10.4))
                                .text_color(p.text_muted)
                                .child(if busy {
                                    p.tr("Initializing, committing & pushing…").to_string()
                                } else {
                                    p.tr("Non-destructive: existing files are never overwritten.").to_string()
                                }),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(7.0))
                                .child(
                                    div()
                                        .id("pub-cancel")
                                        .px(px(12.0))
                                        .py(px(6.5))
                                        .rounded(px(9.5))
                                        .bg(p.surface)
                                        .border_1()
                                        .border_color(p.border)
                                        .text_size(px(11.3))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(p.text_dim)
                                        .cursor_pointer()
                                        .hover(|s| s.bg(p.surface_hover).border_color(p.border_strong))
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.begin_close(cx);
                                        }))
                                        .child(p.tr("Cancel")),
                                )
                                .child(
                                    div()
                                        .id("pub-submit")
                                        .px(px(14.0))
                                        .py(px(6.5))
                                        .rounded(px(9.5))
                                        .bg(p.accent)
                                        .opacity(if busy || !url_valid { 0.5 } else { 1.0 })
                                        .text_color(p.accent_fg)
                                        .flex()
                                        .items_center()
                                        .gap(px(6.0))
                                        .text_size(px(11.4))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .when(!busy && url_valid, |el| {
                                            el.cursor_pointer()
                                                .hover(|s| s.opacity(0.92))
                                                .active(|s| s.opacity(0.84))
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.submit_publish(cx);
                                                }))
                                        })
                                        .child(vec_icon(IconName::CloudUpload, 13.0, p.accent_fg))
                                        .child(if busy { p.tr("Publishing…") } else { p.tr("Link & Push") }),
                                ),
                        ),
                ),
        );

        // Schedule 240Hz frame AFTER toggles sample so transitions start on frame 0!
        if self.open_anim.is_moving() || self.toggle_springs.values().any(|m| m.is_moving()) {
            window.request_animation_frame();
        }
        out.into_any_element()
    }
}

fn step_badge(num: &'static str, p: &Palette) -> Div {
    div()
        .w(px(18.0))
        .h(px(18.0))
        .flex_shrink_0()
        .rounded(px(99.0))
        .bg(p.accent_soft)
        .border_1()
        .border_color(p.accent_border)
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(9.8))
        .font_weight(FontWeight::BOLD)
        .text_color(p.accent)
        .child(num)
}

fn with_alpha(mut c: Hsla, a: f32) -> Hsla {
    c.a = a.clamp(0.0, 1.0);
    c
}
