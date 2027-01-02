use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use gpui_kit::assets::IconName;
use gpui_kit::component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use gpui_kit::component::theme::{Theme, ThemeMode};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::auth::{self, AuthStatus};
use crate::config::{self, Config, DockMode};
use crate::diff_popup::{HoldDiffView, POPUP_H, POPUP_W};
use crate::git::{self, BranchInfo, CommitInfo, FileItem, FileSection, OpResult, RepoQuickSummary, RepoStatus, StashInfo};
use crate::hub_client::HubClient;
use crate::i18n::ToastMessage;
use crate::look::LookWatcher;
use crate::publish_popup::{PUBLISH_H, PUBLISH_W, PublishRepoView};
use crate::spring::{IslandRig, Motion, MotionPreset, SpringSpec};
use crate::theme::{self, CustomThemeDraft, Palette, ThemeEntry, ThemeSource, WindowMaterial};
use crate::tracker::{RecentRepo, RustyFilesTracker};
use crate::win::platform;

actions!(hypergit, [CloseOverlay, QuickCommit, QuickCommitPush]);

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("escape", CloseOverlay, Some("HyperGit")),
        KeyBinding::new("ctrl-enter", QuickCommit, Some("HyperGit")),
        KeyBinding::new("ctrl-shift-enter", QuickCommitPush, Some("HyperGit")),
    ]);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tab {
    Changes = 0,
    History = 1,
    Accounts = 2,
    Settings = 3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SettingsCategory {
    Appearance = 0,
    Behavior = 1,
    System = 2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActiveSlider {
    Opacity,
    Sheen,
    FontScale,
    PanelWidth,
    PanelHeight,
    ColorHue,
    ColorSat,
    ColorVal,
}

fn surface_to_idx(raw: &str) -> usize {
    match theme::normalize_surface(raw) {
        "hyperglass" => 0,
        "liquid" => 1,
        "obsidian" => 2,
        "solid" => 3,
        "oled" => 4,
        _ => 1, // liquid is default
    }
}

fn motion_to_idx(raw: &str) -> usize {
    match raw {
        "snappy" => 1,
        "reduced" => 2,
        _ => 0,
    }
}

fn dock_to_idx(mode: DockMode) -> usize {
    match mode {
        DockMode::Left => 1,
        DockMode::Top => 2,
        DockMode::Float => 3,
        DockMode::Right => 0,
    }
}

fn dock_peek_mode(mode: DockMode) -> bool {
    mode != DockMode::Float
}

#[derive(Clone, Debug)]
enum ChangeRow {
    Header { title: &'static str, count: usize, section: FileSection },
    File(FileItem),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ToastKind {
    Info,
    Success,
    Commit,
    Push,
    CleanTree,
    Error,
}

#[derive(Clone, Debug)]
struct Toast {
    kind: ToastKind,
    title: String,
    subtitle: String,
    detail: String,
    expanded: bool,
    hint: git::GitErrorHint,
    auth_error: bool,
    started: Instant,
    duration: Duration,
    until: Instant,
}

#[derive(Clone, Debug)]
enum ConfirmAction {
    DiscardFile { path: String, untracked: bool },
    DiscardAll,
    UndoCommit,
    RevertCommitFile { hash: String, path: String, status: char },
    RevertCommit { hash: String },
    LogoutAccount(String),
    ArchivePlaintext,
    DropStash(String),
    ForcePushOverwrite { branch: String },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PopoverKind {
    None,
    Repo,
    Branch,
}

pub(crate) fn display_path(raw: &str) -> String {
    if let Some(home) = dirs::home_dir() {
        let hs = home.to_string_lossy();
        let hs_clean = hs.trim_end_matches(['\\', '/']);
        if !hs_clean.is_empty() && raw.len() >= hs_clean.len() {
            let prefix = &raw[..hs_clean.len()];
            if prefix.eq_ignore_ascii_case(hs_clean) {
                let rest = &raw[hs_clean.len()..];
                if rest.is_empty() {
                    return "~".to_string();
                }
                if rest.starts_with('\\') || rest.starts_with('/') {
                    return format!("~{rest}");
                }
            }
        }
    }
    raw.to_string()
}

pub(crate) fn vec_icon(name: IconName, sz: f32, color: Hsla) -> AnyElement {
    svg()
        .path(name.path())
        .size(px(sz))
        .flex_shrink_0()
        .text_color(color)
        .into_any_element()
}

pub(crate) fn lerp_hsla(a: Hsla, b: Hsla, t: f32) -> Hsla {
    let k = t.clamp(0.0, 1.0);
    let mut dh = b.h - a.h;
    if dh > 0.5 { dh -= 1.0; }
    if dh < -0.5 { dh += 1.0; }
    let mut h = a.h + dh * k;
    if h < 0.0 { h += 1.0; }
    if h >= 1.0 { h -= 1.0; }
    Hsla {
        h,
        s: a.s + (b.s - a.s) * k,
        l: a.l + (b.l - a.l) * k,
        a: a.a + (b.a - a.a) * k,
    }
}

/// Shared optical Liquid Glass magnifier lens pill (used on Top Tab Bar & ALL Settings segmented controls).
fn render_lens_pill(p: &Palette, left: f32, slot_w: f32, motion_vel: f32) -> Div {
    let vel = motion_vel.clamp(0.0, 1.0);
    let is_liq = p.is_liquid;
    let expand_x = if is_liq { 3.5 * vel } else { 0.0 };
    let inset_y = if is_liq { (1.5 - 1.0 * vel).max(0.5) } else { 2.0 };
    let w = (slot_w - 4.0 + expand_x * 2.0).max(8.0);
    let x = left + 2.0 - expand_x;

    div()
        .absolute()
        .top(px(inset_y))
        .bottom(px(inset_y))
        .left(px(x))
        .w(px(w))
        .rounded(px(if is_liq { 8.5 } else { 8.0 }))
        .bg(if is_liq { p.liquid_lens_bg } else { p.tab_pill_bg })
        .border_1()
        .border_color(if is_liq { p.liquid_lens_rim } else { p.accent_border })
        .overflow_hidden()
        .when(is_liq, |el| {
            el.shadow_sm()
                // Soft convex upper meniscus glass band
                .child(
                    div()
                        .absolute()
                        .top(px(0.5))
                        .left(px(2.5))
                        .right(px(2.5))
                        .h(px(10.5))
                        .rounded_t(px(7.0))
                        .bg(rgba(0xFFFFFF18)),
                )
                // Razor-bright top specular catchlight
                .child(
                    div()
                        .absolute()
                        .top(px(0.5))
                        .left(px(7.0))
                        .right(px(7.0))
                        .h(px(1.2))
                        .rounded(px(99.0))
                        .bg(rgba(0xFFFFFFEC)),
                )
                // Prismatic bottom caustic refraction line
                .child(
                    div()
                        .absolute()
                        .bottom(px(0.5))
                        .left(px(9.0))
                        .right(px(9.0))
                        .h(px(1.2))
                        .rounded(px(99.0))
                        .bg(p.liquid_lens_caustic),
                )
        })
}

/// Crystal water-droplet optical slider thumb for Liquid Glass magnifier sliders.
fn render_crystal_thumb(p: &Palette, track_w: f32, frac: f32, active: bool) -> Div {
    let tw = if active { 28.0 } else { 24.0 };
    let th = if active { 19.0 } else { 16.0 };
    let x = ((track_w - tw) * frac.clamp(0.0, 1.0)).max(0.0);
    div()
        .absolute()
        .left(px(x))
        .w(px(tw))
        .h(px(th))
        .rounded(px(99.0))
        .bg(rgba(0xFFFFFF2A))
        .border_1()
        .border_color(rgba(0xFFFFFFF2))
        .shadow_sm()
        .overflow_hidden()
        .child(
            div()
                .absolute()
                .top(px(1.0))
                .left(px(4.5))
                .right(px(4.5))
                .h(px(1.4))
                .rounded(px(99.0))
                .bg(rgba(0xFFFFFFF5)),
        )
        .child(
            div()
                .absolute()
                .bottom(px(1.0))
                .left(px(5.5))
                .right(px(5.5))
                .h(px(1.3))
                .rounded(px(99.0))
                .bg(p.liquid_lens_caustic),
        )
}

pub struct HyperGitView {
    pub hwnd: isize,
    pub cfg: Config,
    pub expanded: bool,
    pub grace_until: Instant,
    pub drag_armed: Option<(i32, i32)>,
    pub dragging: bool,
    pub snap_hint: Option<DockMode>,
    pub center_snapped: bool,
    pub active_slider: Option<ActiveSlider>,
    pub orb_cx: f32,
    pub orb_cy: f32,
    suppress_click_until: Instant,

    scale: f32,
    palette: Palette,
    applied_dark: bool,
    theme_version: u64,
    available_themes: Vec<ThemeEntry>,
    theme_creator_open: bool,
    theme_studio_t: Motion,
    theme_draft: CustomThemeDraft,
    active_color_token: usize,
    picker_h: f32,
    picker_s: f32,
    picker_v: f32,
    tab: Tab,
    rig: IslandRig,
    clip_is_pill: bool,
    anim_start: Option<Instant>,
    anim_frames: u32,

    active_dir: String,
    repo_root: String,
    repo_gen: u64,
    git_status: Option<RepoStatus>,
    flat_rows: Vec<ChangeRow>,
    loading_repo: bool,
    busy: bool,

    recent_repos: Vec<RecentRepo>,
    repo_summaries: HashMap<String, RepoQuickSummary>,
    repo_summaries_loading: bool,
    repo_summaries_gen: u64,
    branches: Vec<BranchInfo>,
    commits: Vec<CommitInfo>,
    loading_history: bool,
    expanded_commit: Option<String>,
    expanded_commit_show_all: bool,
    stashes: Vec<StashInfo>,
    auth: AuthStatus,
    hub_client: Arc<HubClient>,
    last_hub_sig: String,

    repo_popover: bool,
    repo_popover_entered: bool,
    repo_popover_leave_since: Option<Instant>,
    repo_popover_opened_at: Instant,
    branch_popover: bool,
    last_popover: PopoverKind,
    confirm: Option<(String, ConfirmAction)>,
    toast: Option<Toast>,
    amend: bool,
    commit_expanded: bool,
    commit_body_focused: bool,
    commit_body_t: Motion,
    lang_picker_open: bool,
    lang_picker_t: Motion,
    pending_clear_commit: bool,
    pending_split_commit: Option<(String, String)>,
    pending_seed_identity: bool,
    pending_theme_sync: bool,
    pending_sync_placeholders: bool,
    hold_preview_active: bool,
    hold_preview_gen: u64,
    hold_popup: Option<WindowHandle<HoldDiffView>>,
    publish_popup: Option<WindowHandle<PublishRepoView>>,

    repo_search_input: Entity<InputState>,
    repo_filter: String,
    commit_input: Entity<InputState>,
    commit_body_input: Entity<TextareaState>,
    branch_input: Entity<InputState>,
    stash_input: Entity<InputState>,
    pat_user_input: Entity<InputState>,
    pat_token_input: Entity<InputState>,
    remote_input: Entity<InputState>,
    id_name_input: Entity<InputState>,
    id_email_input: Entity<InputState>,
    theme_name_input: Entity<InputState>,
    theme_accent_input: Entity<InputState>,
    theme_bg_input: Entity<InputState>,
    font_search_input: Entity<InputState>,
    font_picker_open: bool,
    font_picker_t: Motion,
    installed_fonts: Vec<String>,
    quick_fonts: Vec<String>,
    settings_cat: SettingsCategory,
    settings_cat_fade: Motion,
    settings_cat_dir: f32,
    last_capsule_rect: (f32, f32, f32, f32),
    last_expanded_clip: Option<(i32, i32, i32, i32)>,
    drag_slider_track: Option<(f32, f32)>,
    changes_scroll: UniformListScrollHandle,
    history_scroll: ScrollHandle,
    accounts_scroll: ScrollHandle,
    settings_scroll_app: ScrollHandle,
    settings_scroll_beh: ScrollHandle,
    settings_scroll_sys: ScrollHandle,
    font_list_scroll: ScrollHandle,
    repo_pop_scroll: ScrollHandle,
    focus_handle: FocusHandle,
    _subs: Vec<Subscription>,
}

impl HyperGitView {
    pub fn new(
        hwnd: isize,
        scale: f32,
        initial_path: String,
        start_expanded: bool,
        start_accounts: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut cfg = config::load();
        if !initial_path.is_empty() && Path::new(&initial_path).is_dir() {
            let root = git::find_repo_root(&initial_path).unwrap_or(initial_path);
            config::add_recent_repo(&mut cfg, &root);
            cfg.locked_repo = root;
            config::save(&cfg);
        }

        let palette = theme::load_palette(&cfg);
        let available_themes = theme::list_all_themes(palette.dark);
        Self::apply_kit_theme(palette.dark, Some(window), cx);

        let repo_search_input = cx.new(|cx| InputState::new(window, cx).placeholder(palette.tr("Search repos, paths, groups…")));
        let commit_input = cx.new(|cx| InputState::new(window, cx).placeholder(palette.tr("Commit message (Ctrl+Enter)")));
        let commit_body_input = cx.new(|cx| TextareaState::new(window, cx).placeholder(palette.tr("Commit body (optional, Enter for newline)")));
        let branch_input = cx.new(|cx| InputState::new(window, cx).placeholder(palette.tr("New branch name…")));
        let stash_input = cx.new(|cx| InputState::new(window, cx).placeholder(palette.tr("Optional stash label…")));
        let pat_user_input = cx.new(|cx| InputState::new(window, cx).placeholder(palette.tr("GitHub username")));
        let pat_token_input = cx.new(|cx| InputState::new(window, cx).placeholder(palette.tr("ghp_… (encrypted vault)")));
        let remote_input = cx.new(|cx| InputState::new(window, cx).placeholder("https://github.com/user/repo.git"));
        let id_name_input = cx.new(|cx| InputState::new(window, cx).placeholder("user.name"));
        let id_email_input = cx.new(|cx| InputState::new(window, cx).placeholder("user.email"));
        let theme_name_input = cx.new(|cx| InputState::new(window, cx).placeholder(palette.tr("Theme name (e.g. Ocean Dusk)")));
        let theme_accent_input = cx.new(|cx| InputState::new(window, cx).placeholder("#7C8CFF"));
        let theme_bg_input = cx.new(|cx| InputState::new(window, cx).placeholder("#10141E"));
        let font_search_input = cx.new(|cx| InputState::new(window, cx).placeholder(palette.tr("Search installed fonts…")));
        let installed_fonts = theme::list_system_fonts();
        let quick_fonts = theme::quick_fonts();

        let subs = vec![
            cx.subscribe(&commit_input, |this, inp, ev: &InputEvent, cx| {
                if matches!(ev, InputEvent::Change) {
                    let raw = inp.read(cx).value().to_string();
                    if raw.contains('\n') || raw.contains('\r') {
                        let norm = raw.replace("\r\n", "\n").replace('\r', "\n");
                        let mut lines = norm.splitn(2, '\n');
                        let first = lines.next().unwrap_or_default().to_string();
                        let rest = lines.next().unwrap_or_default().trim_start_matches('\n').to_string();
                        this.pending_split_commit = Some((first, rest));
                        if !this.commit_expanded {
                            this.commit_expanded = true;
                            this.commit_body_t.set_target(1.0, this.rig.now(), this.motion_preset() != MotionPreset::Reduced);
                        }
                    }
                }
                cx.notify();
            }),
            cx.subscribe(&commit_body_input, |_this, _, _ev: &InputEvent, cx| {
                cx.notify();
            }),
            cx.subscribe(&repo_search_input, |_this, _, _ev: &InputEvent, cx| {
                cx.notify();
            }),
            cx.subscribe(&font_search_input, |_this, _, _ev: &InputEvent, cx| {
                cx.notify();
            }),
        ];

        let open_now = start_expanded || cfg.pinned_open;
        let start_tab = if start_accounts { Tab::Accounts } else { Tab::Changes };
        let initial_dir = cfg.locked_repo.clone();
        let initial_root = if !initial_dir.is_empty() {
            git::find_repo_root(&initial_dir).unwrap_or_default()
        } else {
            String::new()
        };

        let hub_client = Arc::new(HubClient::start());
        if cfg.sync_dcislands_hub {
            hub_client.register(env!("CARGO_PKG_VERSION"), "#00B7C3");
        }
        let init_panel_w = cfg.panel_width_px.clamp(360.0, 660.0);
        let init_panel_h = cfg.panel_height_px.clamp(520.0, 1080.0);
        let mut this = Self {
            hwnd,
            expanded: open_now,
            grace_until: Instant::now() + if start_expanded { Duration::from_secs(3) } else { Duration::ZERO },
            drag_armed: None,
            dragging: false,
            snap_hint: None,
            center_snapped: false,
            active_slider: None,
            orb_cx: 452.0,
            orb_cy: 405.0,
            suppress_click_until: Instant::now(),
            scale,
            applied_dark: palette.dark,
            theme_version: 0,
            palette,
            available_themes,
            theme_creator_open: false,
            theme_studio_t: Motion::at(SpringSpec::new(26.0, 0.85), 0.0),
            theme_draft: CustomThemeDraft::default(),
            active_color_token: 0,
            picker_h: 48.0,
            picker_s: 0.92,
            picker_v: 0.98,
            tab: start_tab,
            rig: IslandRig::new(open_now, start_tab as usize as f32),
            clip_is_pill: !open_now,
            anim_start: None,
            anim_frames: 0,
            cfg,
            active_dir: initial_dir.clone(),
            repo_root: initial_root,
            repo_gen: 0,
            git_status: None,
            flat_rows: Vec::new(),
            loading_repo: true,
            busy: false,
            recent_repos: Vec::new(),
            repo_summaries: HashMap::new(),
            repo_summaries_loading: false,
            repo_summaries_gen: 0,
            branches: Vec::new(),
            commits: Vec::new(),
            loading_history: !initial_dir.is_empty(),
            expanded_commit: None,
            expanded_commit_show_all: false,
            stashes: Vec::new(),
            auth: AuthStatus::default(),
            hub_client,
            last_hub_sig: String::new(),
            repo_popover: false,
            repo_popover_entered: false,
            repo_popover_leave_since: None,
            repo_popover_opened_at: Instant::now() - Duration::from_secs(10),
            branch_popover: false,
            last_popover: PopoverKind::None,
            confirm: None,
            toast: None,
            amend: false,
            commit_expanded: false,
            commit_body_focused: false,
            commit_body_t: Motion::at(SpringSpec::new(28.0, 0.84), 0.0),
            lang_picker_open: false,
            lang_picker_t: Motion::at(SpringSpec::new(28.0, 0.85), 0.0),
            pending_clear_commit: false,
            pending_split_commit: None,
            pending_seed_identity: false,
            pending_theme_sync: false,
            pending_sync_placeholders: false,
            hold_preview_active: false,
            hold_preview_gen: 0,
            hold_popup: None,
            publish_popup: None,
            repo_search_input,
            repo_filter: "all".into(),
            commit_input,
            commit_body_input,
            branch_input,
            stash_input,
            pat_user_input,
            pat_token_input,
            remote_input,
            id_name_input,
            id_email_input,
            theme_name_input,
            theme_accent_input,
            theme_bg_input,
            font_search_input,
            font_picker_open: false,
            font_picker_t: Motion::at(SpringSpec::new(28.0, 0.84), 0.0),
            installed_fonts,
            quick_fonts,
            settings_cat: SettingsCategory::Appearance,
            settings_cat_fade: Motion::at(SpringSpec::new(36.0, 0.94), 1.0),
            settings_cat_dir: 1.0,
            last_capsule_rect: (12.0, 16.0, init_panel_w, init_panel_h),
            last_expanded_clip: None,
            drag_slider_track: None,
            changes_scroll: UniformListScrollHandle::new(),
            history_scroll: ScrollHandle::new(),
            accounts_scroll: ScrollHandle::new(),
            settings_scroll_app: ScrollHandle::new(),
            settings_scroll_beh: ScrollHandle::new(),
            settings_scroll_sys: ScrollHandle::new(),
            font_list_scroll: ScrollHandle::new(),
            repo_pop_scroll: ScrollHandle::new(),
            focus_handle: cx.focus_handle(),
            _subs: subs,
        };

        {
            let surf_i = surface_to_idx(&this.cfg.glass_style);
            let mode_i = if this.palette.is_oled || this.cfg.theme_override != "light" { 0 } else { 1 };
            let mot_i = motion_to_idx(&this.cfg.motion_preset);
            let dock_i = dock_to_idx(this.cfg.dock());
            this.rig.snap_settings(surf_i, mode_i, mot_i, dock_i, this.cfg.glass_opacity, this.cfg.glass_sheen);
            this.rig.snap_panel_size(this.cfg.panel_width_px, this.cfg.panel_height_px);
        }
        if !this.repo_root.is_empty() {
            this.trigger_status_refresh(cx);
            this.trigger_history_refresh(cx);
            this.trigger_branches_refresh(cx);
        }
        this.spawn_refresh_loop(cx);
        this.trigger_auth_refresh(cx);
        this
    }

    fn apply_kit_theme(dark: bool, window: Option<&mut Window>, cx: &mut App) {
        Theme::change(if dark { ThemeMode::Dark } else { ThemeMode::Light }, window, cx);
        let th = Theme::global_mut(cx);
        th.tokens.background = Hsla::from(rgba(0)).into();
        th.window_border = Hsla::from(rgba(0));
    }

    fn motion_preset(&self) -> MotionPreset {
        MotionPreset::from_str(&self.cfg.motion_preset)
    }

    fn rebuild_flat_rows(&mut self) {
        self.flat_rows.clear();
        let Some(ref st) = self.git_status else {
            return;
        };
        let mut push_sec = |title: &'static str, items: &[FileItem], sec: FileSection| {
            if items.is_empty() {
                return;
            }
            self.flat_rows.push(ChangeRow::Header { title, count: items.len(), section: sec });
            for it in items {
                self.flat_rows.push(ChangeRow::File(it.clone()));
            }
        };
        push_sec("MERGE CONFLICTS", &st.conflicted, FileSection::Conflicted);
        push_sec("STAGED CHANGES", &st.staged, FileSection::Staged);
        push_sec("CHANGES", &st.unstaged, FileSection::Unstaged);
        if self.cfg.show_untracked {
            push_sec("UNTRACKED", &st.untracked, FileSection::Untracked);
        }
    }

    pub fn flush_pending(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.scale = window.scale_factor();
        if self.pending_clear_commit {
            self.pending_clear_commit = false;
            self.commit_input.update(cx, |inp, cx| inp.set_value("", window, cx));
            self.commit_body_input.update(cx, |inp, cx| inp.set_value("", window, cx));
            self.commit_expanded = false;
            self.commit_body_t.set_target(0.0, self.rig.now(), self.motion_preset() != MotionPreset::Reduced);
        }
        if let Some((first, rest)) = self.pending_split_commit.take() {
            self.commit_input.update(cx, |inp, cx| inp.set_value(first, window, cx));
            let existing = self.commit_body_input.read(cx).value().to_string();
            let merged = if existing.trim().is_empty() {
                rest
            } else if rest.is_empty() {
                existing
            } else {
                format!("{existing}\n{rest}")
            };
            self.commit_body_input.update(cx, |inp, cx| inp.set_value(merged, window, cx));
        }
        if self.pending_sync_placeholders {
            self.pending_sync_placeholders = false;
            self.sync_input_placeholders(window, cx);
        }
        if self.pending_seed_identity {
            self.pending_seed_identity = false;
            if self.id_name_input.read(cx).value().is_empty() && !self.auth.user_name.is_empty() {
                let n = self.auth.user_name.clone();
                self.id_name_input.update(cx, |inp, cx| inp.set_value(n, window, cx));
            }
            if self.id_email_input.read(cx).value().is_empty() && !self.auth.user_email.is_empty() {
                let e = self.auth.user_email.clone();
                self.id_email_input.update(cx, |inp, cx| inp.set_value(e, window, cx));
            }
        }
        if self.pending_theme_sync {
            self.pending_theme_sync = false;
            if self.palette.dark != self.applied_dark {
                self.applied_dark = self.palette.dark;
                Self::apply_kit_theme(self.palette.dark, Some(window), cx);
            }
            cx.notify();
        }
        if let Some(ref t) = self.toast {
            if !t.expanded && Instant::now() >= t.until {
                self.rig.set_toast_visible(false, self.motion_preset());
                if !self.rig.toast.is_moving() {
                    self.toast = None;
                }
                cx.notify();
            }
        }
    }

    pub fn interaction_locked(&self, window: &Window, cx: &App) -> bool {
        let any_input_focused = self.commit_input.read(cx).focus_handle(cx).is_focused(window)
            || self.commit_body_input.read(cx).focus_handle(cx).is_focused(window)
            || self.branch_input.read(cx).focus_handle(cx).is_focused(window)
            || self.stash_input.read(cx).focus_handle(cx).is_focused(window)
            || self.pat_user_input.read(cx).focus_handle(cx).is_focused(window)
            || self.pat_token_input.read(cx).focus_handle(cx).is_focused(window)
            || self.remote_input.read(cx).focus_handle(cx).is_focused(window)
            || self.id_name_input.read(cx).focus_handle(cx).is_focused(window)
            || self.id_email_input.read(cx).focus_handle(cx).is_focused(window)
            || self.theme_name_input.read(cx).focus_handle(cx).is_focused(window)
            || self.theme_accent_input.read(cx).focus_handle(cx).is_focused(window)
            || self.theme_bg_input.read(cx).focus_handle(cx).is_focused(window)
            || self.repo_search_input.read(cx).focus_handle(cx).is_focused(window);
        any_input_focused
            || self.repo_popover
            || self.branch_popover
            || self.confirm.is_some()
            || self.hold_preview_active
            || self.publish_popup.is_some()
            || self.active_slider.is_some()
            || self.busy
    }

    pub fn set_pill_pull(&mut self, amount: f32, cx: &mut Context<Self>) {
        self.rig.set_pill_pull(amount, self.motion_preset());
        cx.notify();
    }

    pub fn set_pill_reveal(&mut self, amount: f32, cx: &mut Context<Self>) {
        let target = amount.clamp(0.0, 1.0);
        if (self.rig.pill_reveal.target() - target).abs() > 0.01 {
            self.rig.set_pill_reveal(target, self.motion_preset());
            cx.notify();
        }
    }

    pub fn set_orb_hover(&mut self, amount: f32, cx: &mut Context<Self>) {
        self.rig.set_orb_hover(amount, self.motion_preset());
        cx.notify();
    }

    pub fn last_capsule_rect(&self) -> (f32, f32, f32, f32) {
        self.last_capsule_rect
    }

    fn anchor_slider_track(&mut self, window: &Window) {
        let (wl, _, _, _) = platform::window_rect(self.hwnd);
        let sc = window.scale_factor().max(0.5);
        let (cl, _, cw, _) = self.last_capsule_rect;
        let track_l = (wl as f32 / sc) + cl + 34.0;
        let track_w = (cw - 68.0).max(160.0);
        self.drag_slider_track = Some((track_l, track_w));
    }

    fn clear_expanded_clip_for_resize(&mut self) {
        if self.last_expanded_clip.take().is_some() {
            platform::clear_clip_async(self.hwnd, false);
        }
    }

    pub fn update_slider_from_cursor(
        &mut self,
        cx_px: i32,
        win_l: i32,
        _win_r: i32,
        scale: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(sl) = self.active_slider else {
            return;
        };
        let sc = scale.max(0.5);
        let (track_l, track_w) = self.drag_slider_track.unwrap_or_else(|| {
            let (cl, _, cw, _) = self.last_capsule_rect;
            ((win_l as f32 / sc) + cl + 34.0, (cw - 68.0).max(160.0))
        });
        let cur_l = cx_px as f32 / sc;
        let frac = ((cur_l - track_l) / track_w).clamp(0.0, 1.0);
        match sl {
            ActiveSlider::Opacity => {
                let v = (0.52 + frac * (0.96 - 0.52)).clamp(0.52, 0.96);
                if (v - self.cfg.glass_opacity).abs() > 0.002 {
                    self.cfg.glass_opacity = v;
                    self.rig.set_glass_opacity(v, MotionPreset::Reduced);
                    self.reload_theme_now(Some(window), cx);
                }
            }
            ActiveSlider::Sheen => {
                let v = frac.clamp(0.0, 1.0);
                if (v - self.cfg.glass_sheen).abs() > 0.002 {
                    self.cfg.glass_sheen = v;
                    self.rig.set_glass_sheen(v, MotionPreset::Reduced);
                    self.reload_theme_now(Some(window), cx);
                }
            }
            ActiveSlider::FontScale => {
                let v = ((0.80 + frac * (1.50 - 0.80)) * 20.0).round() / 20.0;
                let v = v.clamp(0.80, 1.50);
                if (v - self.cfg.font_scale).abs() > 0.005 {
                    self.cfg.font_scale = v;
                    self.reload_theme_now(Some(window), cx);
                }
            }
            ActiveSlider::PanelWidth => {
                let v = ((360.0 + frac * (660.0 - 360.0)) / 4.0).round() * 4.0;
                let v = v.clamp(360.0, 660.0);
                self.cfg.panel_width_px = v;
                self.rig.set_panel_size(v, self.cfg.panel_height_px, self.motion_preset());
                cx.notify();
            }
            ActiveSlider::PanelHeight => {
                let v = ((520.0 + frac * (1080.0 - 520.0)) / 10.0).round() * 10.0;
                let v = v.clamp(520.0, 1080.0);
                self.cfg.panel_height_px = v;
                self.rig.set_panel_size(self.cfg.panel_width_px, v, self.motion_preset());
                cx.notify();
            }
            ActiveSlider::ColorHue => {
                self.picker_h = frac * 359.0;
                let rgb24 = theme::hsv_to_rgb(self.picker_h, self.picker_s, self.picker_v);
                self.theme_draft.set_token(self.active_color_token, rgb24);
                cx.notify();
            }
            ActiveSlider::ColorSat => {
                self.picker_s = frac;
                let rgb24 = theme::hsv_to_rgb(self.picker_h, self.picker_s, self.picker_v);
                self.theme_draft.set_token(self.active_color_token, rgb24);
                cx.notify();
            }
            ActiveSlider::ColorVal => {
                self.picker_v = frac;
                let rgb24 = theme::hsv_to_rgb(self.picker_h, self.picker_s, self.picker_v);
                self.theme_draft.set_token(self.active_color_token, rgb24);
                cx.notify();
            }
        }
    }

    pub fn finish_slider(&mut self, cx: &mut Context<Self>) {
        if let Some(sl) = self.active_slider.take() {
            self.drag_slider_track = None;
            if matches!(
                sl,
                ActiveSlider::Opacity
                    | ActiveSlider::Sheen
                    | ActiveSlider::FontScale
                    | ActiveSlider::PanelWidth
                    | ActiveSlider::PanelHeight
            ) {
                config::save(&self.cfg);
            }
            cx.notify();
        }
    }

    pub fn sync_dock_geometry(&mut self, scale: f32, apply_clip: bool, cx: &mut Context<Self>) {
        self.scale = scale.max(0.5);
        let (wl, wt, wr, wb) = platform::window_rect(self.hwnd);
        let win_w = (wr - wl).max(300);
        let win_h = (wb - wt).max(400);
        let wa = if self.cfg.dock() == DockMode::Float && self.cfg.float_x > -90000 && self.cfg.float_y > -90000 {
            platform::work_area_for_point(self.cfg.float_x, self.cfg.float_y)
        } else if self.cfg.dock() != DockMode::Float && self.cfg.dock_mon_x > -90000 && self.cfg.dock_mon_y > -90000 {
            platform::work_area_for_point(self.cfg.dock_mon_x, self.cfg.dock_mon_y)
        } else {
            platform::primary_work_area()
        };
        let (wx, wy, ocx, ocy) = platform::compute_dock_layout(
            self.cfg.dock(),
            self.cfg.dock_pos_frac,
            self.cfg.float_x,
            self.cfg.float_y,
            wa,
            win_w,
            win_h,
            self.scale,
        );
        self.orb_cx = ocx;
        self.orb_cy = ocy;
        platform::move_window_async(self.hwnd, wx, wy);
        if apply_clip {
            self.clip_is_pill = true;
            platform::set_island_clip_async(
                self.hwnd,
                self.cfg.dock(),
                false,
                self.cfg.pure_black_notch,
                self.cfg.auto_hide_pill,
                self.cfg.auto_hide_invisible,
                self.orb_cx,
                self.orb_cy,
                self.cfg.pill_height_px,
                self.scale,
            );
        }
        cx.notify();
    }

    pub fn begin_drag(&mut self, cx: &mut Context<Self>) {
        self.dragging = true;
        self.snap_hint = None;
        self.center_snapped = false;
        self.expanded = false;
        self.repo_popover = false;
        self.branch_popover = false;
        let preset = self.motion_preset();
        let now = self.rig.now();
        self.rig.set_expanded(false, MotionPreset::Reduced);
        self.rig.set_popover_open(false, MotionPreset::Reduced);
        self.rig.set_orb_hover(1.0, preset);
        self.rig.drag_w.set_target(64.0, now, preset != MotionPreset::Reduced);
        self.rig.drag_h.set_target(64.0, now, preset != MotionPreset::Reduced);
        self.rig.drag_r.set_target(32.0, now, preset != MotionPreset::Reduced);
        self.clip_is_pill = false;
        platform::clear_clip_async(self.hwnd, false);
        cx.notify();
    }

    pub fn update_drag_preview(&mut self, new_hint: Option<DockMode>, center_snapped: bool, cx: &mut Context<Self>) {
        if new_hint == self.snap_hint && center_snapped == self.center_snapped {
            return;
        }
        self.snap_hint = new_hint;
        self.center_snapped = center_snapped;
        let (dw, dh, dr) = match new_hint {
            Some(DockMode::Top) => (156.0, 34.0, 17.0),
            Some(DockMode::Left) | Some(DockMode::Right) => (30.0, 108.0, 15.0),
            _ => (64.0, 64.0, 32.0),
        };
        let now = self.rig.now();
        let anim = self.motion_preset() != MotionPreset::Reduced;
        self.rig.drag_w.set_target(dw, now, anim);
        self.rig.drag_h.set_target(dh, now, anim);
        self.rig.drag_r.set_target(dr, now, anim);
        cx.notify();
    }

    pub fn finish_drag(
        &mut self,
        target: DockMode,
        frac: f32,
        cx_px: i32,
        cy_px: i32,
        wa: (i32, i32, i32, i32),
        scale: f32,
        cx: &mut Context<Self>,
    ) {
        self.dragging = false;
        self.snap_hint = None;
        self.center_snapped = false;
        self.suppress_click_until = Instant::now() + Duration::from_millis(240);
        self.cfg.dock_mode = target.as_str().into();
        if target == DockMode::Float {
            self.cfg.float_x = cx_px;
            self.cfg.float_y = cy_px;
        } else {
            self.cfg.dock_pos_frac = frac;
            self.cfg.dock_mon_x = (wa.0 + wa.2) / 2;
            self.cfg.dock_mon_y = (wa.1 + wa.3) / 2;
        }
        config::save(&self.cfg);
        self.rig.set_orb_hover(0.0, self.motion_preset());

        let (wl, wt, wr, wb) = platform::window_rect(self.hwnd);
        let win_w = (wr - wl).max(300);
        let win_h = (wb - wt).max(400);
        let (wx, wy, ocx, ocy) = platform::compute_dock_layout(
            target,
            self.cfg.dock_pos_frac,
            self.cfg.float_x,
            self.cfg.float_y,
            wa,
            win_w,
            win_h,
            scale,
        );
        self.orb_cx = ocx;
        self.orb_cy = ocy;
        self.clip_is_pill = true;
        platform::move_window_async(self.hwnd, wx, wy);
        platform::set_island_clip_async(
            self.hwnd,
            target,
            false,
            self.cfg.pure_black_notch,
            self.cfg.auto_hide_pill,
            self.cfg.auto_hide_invisible,
            ocx,
            ocy,
            self.cfg.pill_height_px,
            scale,
        );
        cx.notify();
    }

    fn set_dock_mode(&mut self, mode: DockMode, cx: &mut Context<Self>) {
        self.cfg.dock_mode = mode.as_str().into();
        self.rig.set_dock_idx(dock_to_idx(mode), self.motion_preset());
        if mode != DockMode::Float {
            self.cfg.dock_pos_frac = 0.5;
        } else if self.cfg.float_x < -90000 {
            let wa = platform::primary_work_area();
            self.cfg.float_x = (wa.0 + wa.2) / 2;
            self.cfg.float_y = (wa.1 + wa.3) / 2;
        }
        config::save(&self.cfg);
        self.sync_dock_geometry(self.scale, !self.expanded, cx);
        let label = match mode {
            DockMode::Right => "Docked to right edge",
            DockMode::Left => "Docked to left edge",
            DockMode::Top => "Docked to top Dynamic Island",
            DockMode::Float => "Floating circle mode",
        };
        self.notify_toast(ToastKind::Info, self.palette.tr(label), self.palette.tr("Drag the pill anytime to reposition."), false, cx);
    }

    pub fn toggle_expanded(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let next = !self.expanded;
        self.set_expanded(next, next, window, cx);
    }

    pub fn set_expanded(&mut self, expand: bool, focus_commit: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.expanded == expand && !focus_commit {
            return;
        }
        self.expanded = expand;
        let preset = self.motion_preset();
        self.anim_start = Some(Instant::now());
        self.anim_frames = 0;

        if expand {
            self.rig.set_pill_reveal(1.0, preset);
            self.grace_until = Instant::now() + Duration::from_millis(if focus_commit { 2500 } else { 420 });
            self.last_expanded_clip = None;
            if self.clip_is_pill {
                self.clip_is_pill = false;
                platform::clear_clip_async(self.hwnd, focus_commit);
            } else if focus_commit {
                platform::clear_clip_async(self.hwnd, true);
            }
            self.rig.set_expanded(true, preset);
            if focus_commit && self.tab == Tab::Changes && self.git_status.is_some() {
                self.commit_input.update(cx, |inp, cx| inp.focus(window, cx));
            }
            if self.tab == Tab::History {
                self.trigger_history_refresh(cx);
            } else if self.tab == Tab::Accounts {
                self.trigger_auth_refresh(cx);
            }
        } else {
            self.last_expanded_clip = None;
            self.repo_popover = false;
            self.branch_popover = false;
            self.rig.set_popover_open(false, preset);
            self.rig.set_expanded(false, preset);
        }
        cx.notify();
    }

    fn switch_tab(&mut self, tb: Tab, cx: &mut Context<Self>) {
        self.tab = tb;
        self.repo_popover = false;
        self.branch_popover = false;
        let preset = self.motion_preset();
        self.rig.set_popover_open(false, preset);
        self.rig.set_tab(tb as usize, preset);
        if tb == Tab::History {
            self.trigger_history_refresh(cx);
        } else if tb == Tab::Accounts {
            self.trigger_auth_refresh(cx);
        } else if tb == Tab::Settings {
            self.available_themes = theme::list_all_themes(self.palette.dark);
        }
        cx.notify();
    }

    fn sync_input_placeholders(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let p = &self.palette;
        let rs = p.tr("Search repos, paths, groups…");
        let cm = p.tr("Commit message (Ctrl+Enter)");
        let cb = p.tr("Commit body (optional, Enter for newline)");
        let br = p.tr("New branch name…");
        let st = p.tr("Optional stash label…");
        let pu = p.tr("GitHub username");
        let pt = p.tr("ghp_… (encrypted vault)");
        let tn = p.tr("Theme name (e.g. Ocean Dusk)");
        self.repo_search_input.update(cx, |i, cx| i.set_placeholder(rs, window, cx));
        self.commit_input.update(cx, |i, cx| i.set_placeholder(cm, window, cx));
        self.commit_body_input.update(cx, |i, cx| i.set_placeholder(cb, window, cx));
        self.branch_input.update(cx, |i, cx| i.set_placeholder(br, window, cx));
        self.stash_input.update(cx, |i, cx| i.set_placeholder(st, window, cx));
        self.pat_user_input.update(cx, |i, cx| i.set_placeholder(pu, window, cx));
        self.pat_token_input.update(cx, |i, cx| i.set_placeholder(pt, window, cx));
        self.theme_name_input.update(cx, |i, cx| i.set_placeholder(tn, window, cx));
    }

    fn reload_theme_now(&mut self, window: Option<&mut Window>, cx: &mut Context<Self>) {
        // Bump monotonic theme version so in-flight background polls can NEVER revert a user click!
        self.theme_version = self.theme_version.wrapping_add(1);
        let next = theme::load_palette(&self.cfg);
        self.available_themes = theme::list_all_themes(next.dark);
        let mode_changed = next.dark != self.applied_dark;
        let lang_changed = next.language != self.palette.language;
        self.palette = next;
        if let Some(w) = window {
            if mode_changed {
                self.applied_dark = self.palette.dark;
                Self::apply_kit_theme(self.palette.dark, Some(w), cx);
                self.pending_theme_sync = false;
            }
            if lang_changed {
                self.sync_input_placeholders(w, cx);
                self.pending_sync_placeholders = false;
            }
        } else {
            if mode_changed {
                self.applied_dark = self.palette.dark;
                self.pending_theme_sync = true;
            }
            if lang_changed {
                self.pending_sync_placeholders = true;
            }
        }
        cx.notify();
    }

    fn notify_toast(
        &mut self,
        kind: ToastKind,
        title: impl Into<String>,
        subtitle: impl Into<String>,
        auth_error: bool,
        cx: &mut Context<Self>,
    ) {
        let now = Instant::now();
        let mut title = title.into();
        let raw_sub = subtitle.into();
        let mut subtitle = raw_sub.clone();
        let mut detail = raw_sub.clone();
        let mut hint = git::GitErrorHint::None;
        if kind == ToastKind::Error {
            let detected = git::classify_git_error(&raw_sub);
            hint = if detected != git::GitErrorHint::None {
                detected
            } else {
                git::classify_git_error(&title)
            };
            if detail.is_empty() && title.len() > 70 {
                detail = title.clone();
            }
            match hint {
                git::GitErrorHint::UnrelatedHistories => {
                    title = self.palette.tr("Unrelated Git histories").into();
                    if let Some(first) = raw_sub.lines().find(|l| !l.trim().is_empty()) {
                        subtitle = first.trim().to_string();
                    } else {
                        subtitle = self.palette.tr("Local & remote share no common ancestor.").into();
                    }
                }
                git::GitErrorHint::NoTrackingBranch => {
                    title = self.palette.tr("Branch isn't linked to remote").into();
                    subtitle = self.palette.tr("Sync with origin to set tracking and push.").into();
                }
                git::GitErrorHint::PushRejectedBehind => {
                    title = self.palette.tr("Push rejected — remote has newer commits").into();
                    subtitle = self.palette.tr("Pull & rebase remote changes, then push.").into();
                }
                git::GitErrorHint::NoUpstream => {
                    title = self.palette.tr("Branch has no upstream").into();
                    subtitle = self.palette.tr("Publish this branch to origin to push.").into();
                }
                git::GitErrorHint::AuthFailed => {
                    title = self.palette.tr("Git authentication failed").into();
                    subtitle = self.palette.tr("Sign in or update your token in Accounts.").into();
                }
                git::GitErrorHint::MergeConflict => {
                    title = self.palette.tr("Merge conflict detected").into();
                    subtitle = self.palette.tr("Resolve conflicted files in Changes, then commit.").into();
                }
                git::GitErrorHint::DirtyWorktree => {
                    title = self.palette.tr("Uncommitted changes block operation").into();
                    subtitle = self.palette.tr("Commit or stash local changes first.").into();
                }
                git::GitErrorHint::None => {
                    if let Some(first) = raw_sub.lines().find(|l| !l.trim().is_empty()) {
                        subtitle = first.trim().to_string();
                    }
                }
            }
        }
        let secs = match kind {
            ToastKind::Error if hint != git::GitErrorHint::None => 14.0,
            ToastKind::Error => 10.0,
            ToastKind::Push | ToastKind::CleanTree => 4.2,
            ToastKind::Commit => 3.6,
            ToastKind::Success | ToastKind::Info => 3.0,
        };
        let duration = Duration::from_secs_f32(secs);
        if self.cfg.sync_dcislands_hub {
            let acc = match kind {
                ToastKind::Error => "#F87171",
                ToastKind::Push | ToastKind::CleanTree | ToastKind::Commit | ToastKind::Success => "#34D399",
                ToastKind::Info => "#38BDF8",
            };
            self.hub_client.notify(&title, &subtitle, acc);
        }
        self.toast = Some(Toast {
            kind,
            title,
            subtitle,
            detail,
            expanded: false,
            hint,
            auth_error,
            started: now,
            duration,
            until: now + duration,
        });
        let preset = self.motion_preset();
        self.rig.set_toast_visible(true, preset);
        if matches!(kind, ToastKind::Push | ToastKind::CleanTree | ToastKind::Commit) {
            self.rig.trigger_celebration(preset);
        }
        cx.notify();
    }

    fn toast(&mut self, message: ToastMessage, ok: bool, auth_error: bool, cx: &mut Context<Self>) {
        let kind = if ok { ToastKind::Success } else { ToastKind::Error };
        let (title, detail) = crate::i18n::toast_message(&self.palette.language, ok, message);
        self.notify_toast(kind, title, detail, auth_error, cx);
    }

    fn apply_op_toast(&mut self, res: OpResult, cx: &mut Context<Self>) {
        if res.ok && res.message.to_ascii_lowercase().contains("pushed") {
            let br = self.git_status.as_ref().map(|s| s.branch.as_str()).unwrap_or("origin");
            let title = self.palette.tr_format("Shipped to {}!", &[br]);
            self.notify_toast(ToastKind::Push, title, self.palette.tr("All commits are live on remote."), false, cx);
        } else if res.ok && crate::i18n::is_korean(&self.palette.language) {
            let (title, detail) = crate::i18n::result_message(&self.palette.language, true, res.message);
            self.notify_toast(ToastKind::Success, title, detail, false, cx);
        } else {
            self.toast(ToastMessage::Diagnostic(res.message), res.ok, res.auth_error, cx);
        }
    }

    fn spawn_refresh_loop(&mut self, cx: &mut Context<Self>) {
        let tracker = Arc::new(Mutex::new(RustyFilesTracker::new()));

        // Independent low-frequency recent-repos scanner so it NEVER slows down active status!
        let tr_recents = tracker.clone();
        cx.spawn(async move |this, cx| loop {
            let saved = match this.update(cx, |v, _| v.cfg.recent_repos.clone()) {
                Ok(s) => s,
                Err(_) => break,
            };
            let tr = tr_recents.clone();
            let recents = cx
                .background_executor()
                .spawn(async move {
                    let mut guard = tr.lock().unwrap_or_else(|e| e.into_inner());
                    guard.recent_git_repos(&saved, 14)
                })
                .await;
            let _ = this.update(cx, |v, cx| {
                v.recent_repos = recents;
                cx.notify();
            });
            cx.background_executor().timer(Duration::from_secs(25)).await;
        })
        .detach();

        // Fast active-folder + git-status + live look.json theme sync loop
        cx.spawn(async move |this, cx| {
            let mut look_watcher = LookWatcher::new();
            let mut last_theme = Instant::now() - Duration::from_secs(10);
            loop {
                let (cfg_snap, prev_root, theme_ver, gen_snap) = match this.update(cx, |v, _| (v.cfg.clone(), v.repo_root.clone(), v.theme_version, v.repo_gen)) {
                    Ok(x) => x,
                    Err(_) => break,
                };
                let poll_sec = cfg_snap.auto_refresh_sec.max(1.2);
                let tr = tracker.clone();
                let cfg_for_bg = cfg_snap.clone();
                let result = cx
                    .background_executor()
                    .spawn(async move {
                        let active_dir = if !cfg_for_bg.locked_repo.is_empty() && Path::new(&cfg_for_bg.locked_repo).is_dir() {
                            Some(cfg_for_bg.locked_repo.clone())
                        } else if cfg_for_bg.track_rustyfiles {
                            let mut guard = tr.lock().unwrap_or_else(|e| e.into_inner());
                            guard.active_directory().0
                        } else {
                            None
                        };
                        let repo_root = active_dir.as_deref().and_then(git::find_repo_root).unwrap_or_default();
                        let status = if !repo_root.is_empty() { git::get_status(&repo_root) } else { None };
                        (active_dir.unwrap_or_default(), repo_root, status)
                    })
                    .await;

                let look_changed = look_watcher.poll_changed();
                let theme_update = if look_changed.is_some() || last_theme.elapsed() >= Duration::from_secs(1) {
                    last_theme = Instant::now();
                    let pal = theme::load_palette_with_look(&cfg_snap, look_watcher.current());
                    let list = theme::list_all_themes(pal.dark);
                    Some((pal, list))
                } else {
                    None
                };

                let _ = this.update(cx, |v, cx| {
                    if let Some((pal, themes)) = theme_update {
                        // Guard against stale async poll overwriting an explicit user theme click!
                        if v.theme_version == theme_ver {
                            v.available_themes = themes;
                            if pal != v.palette {
                                if pal.language != v.palette.language {
                                    v.pending_sync_placeholders = true;
                                }
                                v.palette = pal;
                                v.pending_theme_sync = true;
                            }
                        }
                    }
                    // Drop stale repo poll results if the user switched repos mid-flight!
                    if v.repo_gen == gen_snap {
                        let (active_dir, repo_root, status) = result;
                        let changed_repo = repo_root != prev_root;
                        v.active_dir = active_dir;
                        v.repo_root = repo_root;
                        if let Some(ref s) = status {
                            let key = Config::norm_repo_key(&v.repo_root);
                            if !key.is_empty() {
                                v.repo_summaries.insert(key, RepoQuickSummary::from_repo_status(s));
                            }
                        }
                        v.git_status = status;
                        v.rebuild_flat_rows();
                        v.loading_repo = false;
                        if changed_repo {
                            v.repo_gen = v.repo_gen.wrapping_add(1);
                            v.expanded_commit = None;
                            v.expanded_commit_show_all = false;
                            v.loading_history = !v.repo_root.is_empty();
                            v.confirm = None;
                            v.amend = false;
                            v.commits.clear();
                            v.stashes.clear();
                            v.branches.clear();
                            v.trigger_history_refresh(cx);
                            v.trigger_auth_refresh(cx);
                            v.trigger_branches_refresh(cx);
                        }
                    }
                    cx.notify();
                });

                cx.background_executor().timer(Duration::from_secs_f32(poll_sec.min(0.6))).await;
            }
        })
        .detach();
    }

    fn switch_repo(&mut self, new_root: String, cx: &mut Context<Self>) {
        self.repo_gen = self.repo_gen.wrapping_add(1);
        self.repo_root = new_root.clone();
        self.active_dir = new_root.clone();
        self.expanded_commit = None;
        self.expanded_commit_show_all = false;
        self.loading_history = !new_root.is_empty();
        self.confirm = None;
        self.amend = false;
        self.commits.clear();
        self.stashes.clear();
        self.branches.clear();
        self.flat_rows.clear();
        self.git_status = None;
        self.loading_repo = !new_root.is_empty();
        if !new_root.is_empty() {
            self.trigger_status_refresh(cx);
            self.trigger_history_refresh(cx);
            self.trigger_auth_refresh(cx);
            self.trigger_branches_refresh(cx);
        }
        cx.notify();
    }

    fn trigger_status_refresh(&mut self, cx: &mut Context<Self>) {
        let root = self.repo_root.clone();
        let my_gen = self.repo_gen;
        if root.is_empty() {
            return;
        }
        cx.spawn(async move |this, cx| {
            let st = cx.background_executor().spawn(async move { git::get_status(&root) }).await;
            let _ = this.update(cx, |v, cx| {
                if v.repo_gen != my_gen {
                    return;
                }
                v.git_status = st;
                if let Some(ref s) = v.git_status {
                    let key = Config::norm_repo_key(&v.repo_root);
                    if !key.is_empty() {
                        v.repo_summaries.insert(key, RepoQuickSummary::from_repo_status(s));
                    }
                }
                v.rebuild_flat_rows();
                v.loading_repo = false;
                if v.cfg.sync_dcislands_hub {
                    if let Some(ref s) = v.git_status {
                        let dirty = s.staged.len() + s.unstaged.len() + s.untracked.len() + s.conflicted.len();
                        let sig = format!("{}|{}|{dirty}", s.repo_name, s.branch);
                        if sig != v.last_hub_sig {
                            v.last_hub_sig = sig;
                            v.hub_client.activity(&s.repo_name, &s.branch, dirty, "#00B7C3", true);
                        }
                    } else if !v.last_hub_sig.is_empty() {
                        v.last_hub_sig.clear();
                        v.hub_client.activity("", "", 0, "#00B7C3", false);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn trigger_history_refresh(&mut self, cx: &mut Context<Self>) {
        let root = self.repo_root.clone();
        let my_gen = self.repo_gen;
        if root.is_empty() {
            return;
        }
        cx.spawn(async move |this, cx| {
            let (commits, stashes) = cx
                .background_executor()
                .spawn(async move { (git::get_log(&root, 25), git::get_stashes(&root)) })
                .await;
            let _ = this.update(cx, |v, cx| {
                if v.repo_gen != my_gen {
                    return;
                }
                let was_loading = v.loading_history;
                v.loading_history = false;
                v.commits = commits;
                v.stashes = stashes;
                if was_loading {
                    v.rig.trigger_history_reveal(v.motion_preset());
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn trigger_branches_refresh(&mut self, cx: &mut Context<Self>) {
        let root = self.repo_root.clone();
        let my_gen = self.repo_gen;
        if root.is_empty() {
            return;
        }
        cx.spawn(async move |this, cx| {
            let brs = cx.background_executor().spawn(async move { git::list_branches(&root) }).await;
            let _ = this.update(cx, |v, cx| {
                if v.repo_gen != my_gen {
                    return;
                }
                v.branches = brs;
                cx.notify();
            });
        })
        .detach();
    }

    fn trigger_auth_refresh(&mut self, cx: &mut Context<Self>) {
        let root = self.repo_root.clone();
        let my_gen = self.repo_gen;
        cx.spawn(async move |this, cx| {
            let st = cx.background_executor().spawn(async move { auth::get_status(&root) }).await;
            let _ = this.update(cx, |v, cx| {
                if v.repo_gen != my_gen {
                    return;
                }
                v.auth = st;
                v.pending_seed_identity = true;
                cx.notify();
            });
        })
        .detach();
    }

    fn run_git_op(
        &mut self,
        cx: &mut Context<Self>,
        work: impl FnOnce() -> OpResult + Send + 'static,
        refresh_history: bool,
        refresh_auth: bool,
    ) {
        if self.busy {
            return;
        }
        self.busy = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let res = cx.background_executor().spawn(async move { work() }).await;
            let _ = this.update(cx, |v, cx| {
                v.busy = false;
                v.apply_op_toast(res, cx);
                v.trigger_status_refresh(cx);
                if refresh_history {
                    v.trigger_history_refresh(cx);
                }
                if refresh_auth {
                    v.trigger_auth_refresh(cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn do_commit(&mut self, and_push: bool, cx: &mut Context<Self>) {
        let root = self.repo_root.clone();
        if root.is_empty() {
            return;
        }
        let subject = self.commit_input.read(cx).value().to_string();
        let body = self.commit_body_input.read(cx).value().to_string();
        let subj_trim = subject.trim();
        let body_trim = body.trim_end();
        let msg = if body_trim.trim().is_empty() {
            subj_trim.to_string()
        } else {
            format!("{subj_trim}\n\n{body_trim}")
        };
        let amend = self.amend;
        let branch = self.git_status.as_ref().map(|s| s.branch.clone()).unwrap_or_default();
        let staged_hint = self.git_status.as_ref().map(|s| {
            if !s.staged.is_empty() { s.staged.len() } else { s.total_changes(true) }
        }).unwrap_or(0);
        let set_up = self.cfg.default_push_set_upstream;
        if msg.trim().is_empty() && !amend {
            self.notify_toast(ToastKind::Error, self.palette.tr("Message needed"), self.palette.tr("Write a quick commit summary first."), false, cx);
            return;
        }
        let summary_short: String = {
            if subj_trim.chars().count() > 38 {
                format!("{}…", subj_trim.chars().take(37).collect::<String>())
            } else {
                subj_trim.to_string()
            }
        };
        let include_untr = self.cfg.show_untracked;
        let language = self.palette.language.clone();
        self.busy = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let (clear_msg, kind, title, subtitle, auth_err) = cx
                .background_executor()
                .spawn(async move {
                    let c = git::commit(&root, &msg, amend);
                    if !c.ok {
                        return (false, ToastKind::Error, crate::i18n::tr(&language, "Commit failed").to_string(), c.message, c.auth_error);
                    }
                    let files_label = if staged_hint == 1 { crate::i18n::tr(&language, "1 file").to_string() } else { crate::i18n::format(&language, "{} files", &[&staged_hint.to_string()]) };
                    let now_clean = git::get_status(&root).map(|s| s.total_changes(include_untr) == 0).unwrap_or(false);
                    if and_push {
                        let p = git::push(&root, &branch, set_up);
                        if p.ok {
                            let br = if branch.is_empty() { "remote".to_string() } else { branch };
                            let sub = if now_clean {
                                crate::i18n::format(&language, "Tree spotless · {} live on {}", &[&files_label, &br])
                            } else {
                                crate::i18n::format(&language, "{} pushed · \"{}\"", &[&files_label, &summary_short])
                            };
                            (true, ToastKind::Push, crate::i18n::format(&language, "Shipped to {}!", &[&br]), sub, false)
                        } else {
                            (true, ToastKind::Error, crate::i18n::tr(&language, "Committed — push failed").to_string(), p.message, p.auth_error)
                        }
                    } else if now_clean {
                        let sub = if amend {
                            crate::i18n::tr(&language, "Amended cleanly · Nice session.").to_string()
                        } else {
                            crate::i18n::format(&language, "{} saved · Clean working tree!", &[&files_label])
                        };
                        (true, ToastKind::CleanTree, crate::i18n::tr(&language, "Tree spotless!").to_string(), sub, false)
                    } else {
                        let t = crate::i18n::tr(&language, if amend { "Commit amended!" } else { "Committed!" });
                        let sub = if summary_short.is_empty() { files_label } else { format!("{files_label} · \"{summary_short}\"") };
                        (true, ToastKind::Commit, t.to_string(), sub, false)
                    }
                })
                .await;
            let _ = this.update(cx, |v, cx| {
                v.busy = false;
                if clear_msg {
                    v.amend = false;
                    v.pending_clear_commit = true;
                }
                v.notify_toast(kind, title, subtitle, auth_err, cx);
                v.trigger_status_refresh(cx);
                v.trigger_history_refresh(cx);
                cx.notify();
            });
        })
        .detach();
    }

    fn refresh_repo_summaries(&mut self, cx: &mut Context<Self>) {
        let mut seen = std::collections::HashSet::new();
        let mut paths = Vec::new();
        let mut push_p = |raw: &str| {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                return;
            }
            let key = Config::norm_repo_key(trimmed);
            if key.is_empty() || seen.contains(&key) || !Path::new(trimmed).is_dir() || self.cfg.is_repo_ignored(trimmed) {
                return;
            }
            seen.insert(key);
            paths.push(trimmed.to_string());
        };
        for r in &self.cfg.pinned_repos {
            push_p(r);
        }
        for r in &self.recent_repos {
            push_p(&r.path);
        }
        for r in &self.cfg.recent_repos {
            push_p(r);
        }
        if !self.repo_root.is_empty() {
            push_p(&self.repo_root);
        }
        if paths.is_empty() {
            self.repo_summaries_loading = false;
            return;
        }
        self.repo_summaries_gen = self.repo_summaries_gen.wrapping_add(1);
        let my_gen = self.repo_summaries_gen;
        self.repo_summaries_loading = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let results = cx
                .background_executor()
                .spawn(async move { git::get_repos_quick_summaries(paths) })
                .await;
            let _ = this.update(cx, |v, cx| {
                if v.repo_summaries_gen != my_gen {
                    return;
                }
                for (path, sum) in results {
                    let key = Config::norm_repo_key(&path);
                    if !key.is_empty() {
                        v.repo_summaries.insert(key, sum);
                    }
                }
                v.repo_summaries_loading = false;
                cx.notify();
            });
        })
        .detach();
    }

    pub fn tick_repo_popover_hover(&mut self, cursor_in_panel: bool, window: &Window, cx: &mut Context<Self>) {
        if !self.repo_popover {
            self.repo_popover_entered = false;
            self.repo_popover_leave_since = None;
            return;
        }
        let now = Instant::now();
        // Never auto-close during the open bloom grace window or while typing in search.
        let search_focused = self.repo_search_input.read(cx).focus_handle(cx).is_focused(window);
        if search_focused || now.duration_since(self.repo_popover_opened_at) < Duration::from_millis(320) {
            self.repo_popover_leave_since = None;
            return;
        }
        if self.repo_popover_entered {
            if let Some(since) = self.repo_popover_leave_since {
                if now.duration_since(since) >= Duration::from_millis(220) {
                    self.repo_popover = false;
                    self.repo_popover_entered = false;
                    self.repo_popover_leave_since = None;
                    self.rig.set_popover_open(false, self.motion_preset());
                    cx.notify();
                }
            }
        } else if !cursor_in_panel {
            let since = *self.repo_popover_leave_since.get_or_insert(now);
            if now.duration_since(since) >= Duration::from_millis(320) {
                self.repo_popover = false;
                self.repo_popover_entered = false;
                self.repo_popover_leave_since = None;
                self.rig.set_popover_open(false, self.motion_preset());
                cx.notify();
            }
        } else {
            self.repo_popover_leave_since = None;
        }
    }

    pub fn on_publish_closed(&mut self, cx: &mut Context<Self>) {
        self.publish_popup = None;
        cx.notify();
    }

    pub fn on_repo_published(&mut self, dir: String, cx: &mut Context<Self>) {
        self.publish_popup = None;
        self.cfg.locked_repo = dir.clone();
        config::add_recent_repo(&mut self.cfg, &dir);
        config::save(&self.cfg);
        self.tab = Tab::Changes;
        self.rig.set_tab(Tab::Changes as usize, self.motion_preset());
        self.switch_repo(dir, cx);
        self.notify_toast(
            ToastKind::Push,
            self.palette.tr("Published to Remote!"),
            self.palette.tr("Folder linked, committed & pushed upstream."),
            false,
            cx,
        );
        cx.notify();
    }

    fn open_publish_wizard(&mut self, dir: String, cx: &mut Context<Self>) {
        let target = dir.trim().to_string();
        if target.is_empty() || !Path::new(&target).is_dir() {
            self.toast(ToastMessage::Ui(self.palette.tr("Open a valid folder first.").into()), false, false, cx);
            return;
        }
        if let Some(old) = self.publish_popup.take() {
            let _ = old.update(cx, |_, w, _| w.remove_window());
        }
        self.repo_popover = false;
        self.branch_popover = false;
        self.rig.set_popover_open(false, self.motion_preset());

        let (cur_x, cur_y) = platform::cursor_pos();
        let (wa_l, wa_t, wa_r, wa_b) = platform::work_area_for_point(cur_x, cur_y);
        let scale = self.scale.max(0.5);
        let lw = PUBLISH_W.min((wa_r - wa_l) as f32 / scale - 40.0).max(360.0);
        let lh = PUBLISH_H.min((wa_b - wa_t) as f32 / scale - 40.0).max(320.0);
        let phys_w = (lw * scale).round() as i32;
        let phys_h = (lh * scale).round() as i32;
        let cx_logical = ((wa_l + (wa_r - wa_l - phys_w) / 2) as f32) / scale;
        let cy_logical = ((wa_t + (wa_b - wa_t - phys_h) / 2) as f32) / scale;

        let pal = self.palette.clone();
        let reduced = self.motion_preset() == MotionPreset::Reduced;
        let parent_weak = cx.weak_entity();
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                point(px(cx_logical), px(cy_logical)),
                size(px(lw), px(lh)),
            ))),
            kind: WindowKind::PopUp,
            window_background: WindowBackgroundAppearance::Transparent,
            titlebar: None,
            is_movable: false,
            is_resizable: false,
            is_minimizable: false,
            focus: true,
            show: true,
            inactive_frame_interval: None,
            low_power_frame_interval: None,
            thermal_frame_interval: None,
            app_id: Some("HyperGitPublish".into()),
            ..Default::default()
        };

        let opening = cx.open_window(options, move |window, cx| {
            use raw_window_handle::{HasWindowHandle, RawWindowHandle};
            let hwnd_raw = window
                .window_handle()
                .ok()
                .and_then(|h| match h.as_raw() {
                    RawWindowHandle::Win32(w) => Some(w.hwnd.get()),
                    _ => None,
                })
                .unwrap_or(0);
            let sc = window.scale_factor();
            window.set_background_appearance(WindowBackgroundAppearance::Transparent);
            platform::init_modal_async(hwnd_raw, cur_x, cur_y, lw, lh, sc);
            cx.new(|cx| PublishRepoView::new(hwnd_raw, target, pal, reduced, parent_weak, window, cx))
        });

        cx.spawn(async move |this, cx| {
            if let Ok(handle) = opening.await {
                let _ = this.update(cx, |v, cx| {
                    v.publish_popup = Some(handle);
                    cx.notify();
                });
            }
        })
        .detach();
        cx.notify();
    }

    pub fn is_hold_preview_active(&self) -> bool {
        self.hold_preview_active
    }

    pub fn hold_popup_hwnd(&self, cx: &App) -> Option<isize> {
        self.hold_popup.as_ref().and_then(|h| h.read_with(cx, |v, _| v.hwnd()).ok())
    }

    pub fn is_hold_popup_pinned(&self, cx: &App) -> bool {
        self.hold_popup.as_ref().and_then(|h| h.read_with(cx, |v, _| v.is_pinned()).ok()).unwrap_or(false)
    }

    pub fn pin_hold_preview(&mut self, cx: &mut Context<Self>) {
        if let Some(ref handle) = self.hold_popup {
            let _ = handle.update(cx, |v, window, cx| v.set_pinned(true, window, cx));
        }
    }

    pub fn sync_hold_popup_closed(&mut self, cx: &mut Context<Self>) {
        if let Some(ref handle) = self.hold_popup {
            let closed = handle
                .read_with(cx, |v, _| v.is_closing())
                .unwrap_or(true);
            if closed {
                self.hold_popup = None;
                self.hold_preview_active = false;
                cx.notify();
            }
        }
    }

    pub fn end_hold_preview(&mut self, cx: &mut Context<Self>) {
        if !self.hold_preview_active && self.hold_popup.is_none() {
            return;
        }
        self.hold_preview_active = false;
        self.hold_preview_gen = self.hold_preview_gen.wrapping_add(1);
        if let Some(handle) = self.hold_popup.take() {
            let _ = handle.update(cx, |v, _, cx| v.begin_close(cx));
        }
        cx.notify();
    }

    fn open_hold_popup_shell(&mut self, title: String, badge: String, subtitle: String, start_pinned: bool, cx: &mut Context<Self>) -> u64 {
        self.hold_preview_gen = self.hold_preview_gen.wrapping_add(1);
        let my_gen = self.hold_preview_gen;
        self.hold_preview_active = true;
        if let Some(old) = self.hold_popup.take() {
            let _ = old.update(cx, |_, w, _| w.remove_window());
        }

        let (cur_x, cur_y) = platform::cursor_pos();
        let (wa_l, wa_t, wa_r, wa_b) = platform::work_area_for_point(cur_x, cur_y);
        let scale = self.scale.max(0.5);
        let lw = POPUP_W.min((wa_r - wa_l) as f32 / scale - 40.0).max(320.0);
        let lh = POPUP_H.min((wa_b - wa_t) as f32 / scale - 40.0).max(240.0);
        let phys_w = (lw * scale).round() as i32;
        let phys_h = (lh * scale).round() as i32;
        let cx_logical = ((wa_l + (wa_r - wa_l - phys_w) / 2) as f32) / scale;
        let cy_logical = ((wa_t + (wa_b - wa_t - phys_h) / 2) as f32) / scale;

        let pal = self.palette.clone();
        let reduced = self.motion_preset() == MotionPreset::Reduced;
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::new(
                point(px(cx_logical), px(cy_logical)),
                size(px(lw), px(lh)),
            ))),
            kind: WindowKind::PopUp,
            window_background: WindowBackgroundAppearance::Transparent,
            titlebar: None,
            is_movable: false,
            is_resizable: false,
            is_minimizable: false,
            focus: start_pinned,
            show: true,
            inactive_frame_interval: None,
            low_power_frame_interval: None,
            thermal_frame_interval: None,
            app_id: Some("HyperGitPreview".into()),
            ..Default::default()
        };

        let opening = cx.open_window(options, move |window, cx| {
            use raw_window_handle::{HasWindowHandle, RawWindowHandle};
            let hwnd_raw = window
                .window_handle()
                .ok()
                .and_then(|h| match h.as_raw() {
                    RawWindowHandle::Win32(w) => Some(w.hwnd.get()),
                    _ => None,
                })
                .unwrap_or(0);
            let sc = window.scale_factor();
            window.set_background_appearance(WindowBackgroundAppearance::Transparent);
            if start_pinned {
                platform::init_modal_async(hwnd_raw, cur_x, cur_y, lw, lh, sc);
            } else {
                platform::init_popup_async(hwnd_raw, cur_x, cur_y, lw, lh, sc);
            }
            cx.new(|cx| HoldDiffView::new(hwnd_raw, title, badge, subtitle, pal, reduced, start_pinned, window, cx))
        });

        cx.spawn(async move |this, cx| {
            let Ok(handle) = opening.await else {
                return;
            };
            let _ = this.update(cx, |v, cx| {
                if v.hold_preview_gen != my_gen || !v.hold_preview_active || (!start_pinned && !platform::is_left_mouse_down()) {
                    let _ = handle.update(cx, |_, w, _| w.remove_window());
                    if v.hold_preview_gen == my_gen {
                        v.hold_preview_active = false;
                    }
                    return;
                }
                v.hold_popup = Some(handle);
            });
        })
        .detach();

        my_gen
    }

    fn start_hold_commit_diff(&mut self, commit_hash: String, commit_short: String, path: String, cx: &mut Context<Self>) {
        let root = self.repo_root.clone();
        if root.is_empty() {
            return;
        }
        let base = path.rsplit('/').next().unwrap_or(&path).to_string();
        let my_gen = self.open_hold_popup_shell(
            base,
            commit_short.clone(),
            format!("{path}  ·  Commit {commit_short}"),
            false,
            cx,
        );
        cx.spawn(async move |this, cx| {
            let txt = cx
                .background_executor()
                .spawn(async move { git::get_commit_file_diff(&root, &commit_hash, &path) })
                .await;
            let lines: Vec<String> = txt.lines().map(|l| l.to_string()).collect();
            // Briefly yield if popup handle is still finishing creation on this tick
            for _ in 0..8 {
                let done = this
                    .update(cx, |v, cx| {
                        if v.hold_preview_gen != my_gen || !v.hold_preview_active {
                            return true;
                        }
                        if let Some(ref handle) = v.hold_popup {
                            let _ = handle.update(cx, |pv, _, cx| pv.set_diff(lines.clone(), cx));
                            return true;
                        }
                        false
                    })
                    .unwrap_or(true);
                if done {
                    break;
                }
                cx.background_executor().timer(Duration::from_millis(12)).await;
            }
        })
        .detach();
    }

    fn open_working_diff_popup(&mut self, item: FileItem, start_pinned: bool, cx: &mut Context<Self>) {
        let root = self.repo_root.clone();
        if root.is_empty() {
            return;
        }
        let base = item.path.rsplit('/').next().unwrap_or(&item.path).to_string();
        let badge = match item.section {
            FileSection::Staged => "STAGED",
            FileSection::Untracked => "NEW",
            FileSection::Conflicted => "CONFLICT",
            FileSection::Unstaged => "UNSTAGED",
        };
        let path = item.path.clone();
        let staged = item.section == FileSection::Staged;
        let untracked = item.section == FileSection::Untracked;
        let my_gen = self.open_hold_popup_shell(base, self.palette.tr(badge).into(), path.clone(), start_pinned, cx);
        cx.spawn(async move |this, cx| {
            let txt = cx
                .background_executor()
                .spawn(async move { git::get_diff(&root, &path, staged, untracked) })
                .await;
            let lines: Vec<String> = txt.lines().map(|l| l.to_string()).collect();
            for _ in 0..8 {
                let done = this
                    .update(cx, |v, cx| {
                        if v.hold_preview_gen != my_gen || !v.hold_preview_active {
                            return true;
                        }
                        if let Some(ref handle) = v.hold_popup {
                            let _ = handle.update(cx, |pv, _, cx| pv.set_diff(lines.clone(), cx));
                            return true;
                        }
                        false
                    })
                    .unwrap_or(true);
                if done {
                    break;
                }
                cx.background_executor().timer(Duration::from_millis(12)).await;
            }
        })
        .detach();
    }

    fn toggle_commit_expand(&mut self, hash: String, cx: &mut Context<Self>) {
        if self.expanded_commit.as_deref() == Some(hash.as_str()) {
            self.expanded_commit = None;
        } else {
            self.expanded_commit = Some(hash);
        }
        self.expanded_commit_show_all = false;
        self.rig.prune_accordions();
        cx.notify();
    }

    fn open_commit_in_browser(&mut self, hash: &str, short: &str, cx: &mut Context<Self>) {
        let origin = self.git_status.as_ref().map(|s| s.origin_url.as_str()).unwrap_or("");
        match git::commit_web_url(origin, hash) {
            Some(url) => {
                if platform::open_url(&url) {
                    self.notify_toast(ToastKind::Info, self.palette.tr_format("Opened {} in browser", &[short]), url, false, cx);
                } else {
                    self.toast(ToastMessage::Ui(self.palette.tr("Could not launch default browser.").into()), false, false, cx);
                }
            }
            None => {
                self.notify_toast(ToastKind::Error, self.palette.tr("No remote web URL"), self.palette.tr("Add a GitHub/GitLab/Bitbucket origin remote first."), false, cx);
            }
        }
    }

    fn execute_confirm(&mut self, action: ConfirmAction, cx: &mut Context<Self>) {
        let root = self.repo_root.clone();
        match action {
            ConfirmAction::DiscardFile { path, untracked } => {
                self.run_git_op(cx, move || git::discard_file(&root, &path, untracked), false, false);
            }
            ConfirmAction::DiscardAll => {
                self.run_git_op(cx, move || git::discard_all(&root), false, false);
            }
            ConfirmAction::UndoCommit => {
                self.run_git_op(cx, move || git::undo_last_commit(&root), true, false);
            }
            ConfirmAction::RevertCommitFile { hash, path, status } => {
                self.run_git_op(cx, move || git::revert_commit_file(&root, &hash, &path, status), true, false);
            }
            ConfirmAction::RevertCommit { hash } => {
                self.run_git_op(cx, move || git::revert_commit(&root, &hash), true, false);
            }
            ConfirmAction::LogoutAccount(acct) => {
                self.run_git_op(cx, move || auth::logout(&acct, &root), false, true);
            }
            ConfirmAction::ArchivePlaintext => {
                self.run_git_op(cx, auth::archive_plaintext_credentials, false, true);
            }
            ConfirmAction::DropStash(r) => {
                self.run_git_op(cx, move || git::stash_drop(&root, &r), true, false);
            }
            ConfirmAction::ForcePushOverwrite { branch } => {
                self.run_git_op(cx, move || git::force_push_overwrite(&root, &branch), true, false);
            }
        }
    }

    // ---- Polished Apple-grade reusable tactile controls ----

    fn icon_btn(
        &self,
        id: impl Into<SharedString>,
        icon: IconName,
        color: Hsla,
        active_highlight: bool,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Stateful<Div> {
        let p = &self.palette;
        let bg = if active_highlight { p.accent_soft } else { Hsla::from(rgba(0)) };
        let bdr = if active_highlight { p.accent_border } else { Hsla::from(rgba(0)) };
        let hov_bg = if active_highlight { p.accent_hover } else { p.surface_hover };
        let hov_bdr = if active_highlight { p.accent } else { p.border_strong };
        let act_bg = p.surface_active;
        div()
            .id(ElementId::Name(id.into()))
            .w(px(28.0))
            .h(px(28.0))
            .rounded(px(9.0))
            .bg(bg)
            .border_1()
            .border_color(bdr)
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .hover(move |s| s.bg(hov_bg).border_color(hov_bdr))
            .active(move |s| s.bg(act_bg).opacity(0.86))
            .on_click(on_click)
            .child(vec_icon(icon, 14.0, color))
    }

    fn mini_icon_btn(
        &self,
        id: impl Into<SharedString>,
        icon: IconName,
        color: Hsla,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Stateful<Div> {
        let hov = self.palette.surface_hover;
        let hov_bdr = self.palette.border;
        let act = self.palette.surface_active;
        div()
            .id(ElementId::Name(id.into()))
            .w(px(22.0))
            .h(px(22.0))
            .rounded(px(6.5))
            .border_1()
            .border_color(Hsla::from(rgba(0)))
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .hover(move |s| s.bg(hov).border_color(hov_bdr))
            .active(move |s| s.bg(act).opacity(0.84))
            .on_click(on_click)
            .child(vec_icon(icon, 12.5, color))
    }

    fn chip_btn(
        &self,
        id: impl Into<SharedString>,
        icon: Option<IconName>,
        label: impl Into<SharedString>,
        accent: bool,
        danger: bool,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Stateful<Div> {
        let p = &self.palette;
        let (bg, bdr, fg, hov, hov_bdr) = if danger {
            (p.danger_bg, p.danger, p.danger, p.surface_active, p.danger)
        } else if accent {
            (p.accent_soft, p.accent_border, p.accent, p.accent_hover, p.accent)
        } else {
            (p.surface, p.border, p.text, p.surface_hover, p.border_strong)
        };
        let act = p.surface_active;
        div()
            .id(ElementId::Name(id.into()))
            .px(px(9.5))
            .py(px(5.0))
            .rounded(px(9.5))
            .bg(bg)
            .border_1()
            .border_color(bdr)
            .text_size(self.palette.fs(11.2))
            .font_weight(FontWeight::MEDIUM)
            .text_color(fg)
            .flex()
            .items_center()
            .justify_center()
            .gap(px(5.0))
            .cursor_pointer()
            .hover(move |s| s.bg(hov).border_color(hov_bdr))
            .active(move |s| s.bg(act).opacity(0.88))
            .on_click(on_click)
            .when_some(icon, |el, ic| el.child(vec_icon(ic, 12.0, fg)))
            .child(label.into())
    }

    fn primary_btn(
        &self,
        id: impl Into<SharedString>,
        icon: Option<IconName>,
        label: impl Into<SharedString>,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Stateful<Div> {
        let p = &self.palette;
        let fg = p.accent_fg;
        let base = p.accent;
        let rim = p.specular_rim;
        div()
            .id(ElementId::Name(id.into()))
            .px(px(13.5))
            .py(px(6.5))
            .rounded(px(10.5))
            .bg(base)
            .border_1()
            .border_color(rim)
            .text_color(fg)
            .text_size(self.palette.fs(11.6))
            .font_weight(FontWeight::SEMIBOLD)
            .flex()
            .items_center()
            .justify_center()
            .gap(px(6.0))
            .cursor_pointer()
            .hover(|s| s.opacity(0.92).shadow_sm())
            .active(|s| s.opacity(0.80))
            .on_click(on_click)
            .when_some(icon, |el, ic| el.child(vec_icon(ic, 13.0, fg)))
            .child(label.into())
    }

    fn render_change_row(&self, idx: usize, row: &ChangeRow, cx: &mut Context<Self>) -> AnyElement {
        let p = self.palette.clone();
        let root = self.repo_root.clone();
        match row {
            ChangeRow::Header { title, count, section } => {
                let sec = *section;
                div()
                    .w_full()
                    .h(px(28.0))
                    .flex()
                    .items_center()
                    .justify_between()
                    .px(px(4.0))
                    .pt(px(4.0))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .text_size(p.fs(10.2))
                            .font_weight(FontWeight::BOLD)
                            .text_color(if sec == FileSection::Conflicted { p.danger } else { p.text_dim })
                            .child(p.tr(*title))
                            .child(
                                div()
                                    .px(px(5.5))
                                    .py(px(0.5))
                                    .rounded(px(99.0))
                                    .bg(p.surface)
                                    .text_size(p.fs(9.8))
                                    .text_color(p.text)
                                    .child(count.to_string()),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(2.0))
                            .when(sec == FileSection::Staged, |el| {
                                let r = root.clone();
                                el.child(self.mini_icon_btn("unstage-all", IconName::Minus, p.text_dim, cx.listener(move |this, _, _, cx| {
                                    let r = r.clone();
                                    this.run_git_op(cx, move || git::unstage_all(&r), false, false);
                                })))
                            })
                            .when(sec == FileSection::Unstaged, |el| {
                                let r = root.clone();
                                el.child(self.mini_icon_btn("discard-all", IconName::Undo2, p.danger, cx.listener(move |this, _, _, cx| {
                                    this.confirm = Some((this.palette.tr("Discard ALL unstaged & untracked changes?").into(), ConfirmAction::DiscardAll));
                                    cx.notify();
                                })))
                                .child(self.mini_icon_btn("stage-all", IconName::Plus, p.text_dim, cx.listener(move |this, _, _, cx| {
                                    let r = r.clone();
                                    this.run_git_op(cx, move || git::stage_all(&r), false, false);
                                })))
                            })
                            .when(sec == FileSection::Untracked, |el| {
                                let r = root.clone();
                                el.child(self.mini_icon_btn("stage-untr", IconName::Plus, p.text_dim, cx.listener(move |this, _, _, cx| {
                                    let r = r.clone();
                                    this.run_git_op(cx, move || git::stage_all(&r), false, false);
                                })))
                            }),
                    )
                    .into_any_element()
            }
            ChangeRow::File(item) => {
                let it = item.clone();
                let it_diff = item.clone();
                let kind = item.section;
                let (base, dir_part) = match item.path.rfind('/') {
                    Some(pos) => (item.path[pos + 1..].to_string(), item.path[..pos].to_string()),
                    None => (item.path.clone(), String::new()),
                };
                let (badge_txt, badge_fg, badge_bg) = match item.status {
                    'M' => ("M", p.warn, p.warn_bg),
                    'A' => ("A", p.ok, p.ok_bg),
                    '?' => ("U", p.ok, p.ok_bg),
                    'D' => ("D", p.danger, p.danger_bg),
                    'R' | 'C' => ("R", p.accent, p.accent_soft),
                    _ => ("!", p.danger, p.danger_bg),
                };

                div()
                    .id(ElementId::Name(format!("row-{idx}").into()))
                    .w_full()
                    .h(px(28.0))
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .px(px(7.0))
                    .rounded(px(8.0))
                    .border_1()
                    .border_color(Hsla::from(rgba(0)))
                    .cursor_pointer()
                    .hover(|s| s.bg(p.surface_hover).border_color(p.border))
                    .active(|s| s.bg(p.surface_active))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.open_working_diff_popup(it_diff.clone(), true, cx);
                    }))
                    .child(
                        div()
                            .w(px(17.0))
                            .h(px(17.0))
                            .flex_shrink_0()
                            .rounded(px(5.0))
                            .bg(badge_bg)
                            .text_color(badge_fg)
                            .text_size(p.fs(9.8))
                            .font_weight(FontWeight::BOLD)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(badge_txt),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .gap(px(6.0))
                            .overflow_hidden()
                            .child(div().text_size(p.fs(12.0)).text_color(p.text).truncate().child(base))
                            .when(!dir_part.is_empty(), |el| {
                                el.child(div().text_size(p.fs(10.3)).text_color(p.text_muted).truncate().child(dir_part))
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(2.0))
                            .flex_shrink_0()
                            .child({
                                let it_hold = it.clone();
                                let hov = p.surface_hover;
                                let hov_bdr = p.border;
                                div()
                                    .id(ElementId::Name(format!("eye-{idx}").into()))
                                    .w(px(22.0))
                                    .h(px(22.0))
                                    .rounded(px(6.5))
                                    .border_1()
                                    .border_color(Hsla::from(rgba(0)))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(hov).border_color(hov_bdr))
                                    .on_mouse_down(MouseButton::Left, cx.listener(move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        this.open_working_diff_popup(it_hold.clone(), false, cx);
                                    }))
                                    .on_click(|_, _, cx| {
                                        cx.stop_propagation();
                                    })
                                    .child(vec_icon(IconName::Eye, 12.0, p.text_muted))
                            })
                            .when(kind == FileSection::Staged, |el| {
                                let fp = it.path.clone();
                                let r = root.clone();
                                el.child(self.mini_icon_btn(format!("un-{idx}"), IconName::Minus, p.text_dim, cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    let (r, fp) = (r.clone(), fp.clone());
                                    this.run_git_op(cx, move || git::unstage_file(&r, &fp), false, false);
                                })))
                            })
                            .when(kind == FileSection::Unstaged || kind == FileSection::Untracked, |el| {
                                let fp_d = it.path.clone();
                                let fp_s = it.path.clone();
                                let r_s = root.clone();
                                let is_un = kind == FileSection::Untracked;
                                el.child(self.mini_icon_btn(
                                    format!("ds-{idx}"),
                                    if is_un { IconName::Trash } else { IconName::Undo2 },
                                    p.danger,
                                    cx.listener(move |this, _, _, cx| {
                                        cx.stop_propagation();
                                        if this.cfg.confirm_discard {
                                            this.confirm = Some((
                                                this.palette.tr_format("Discard {}?", &[&fp_d]),
                                                ConfirmAction::DiscardFile { path: fp_d.clone(), untracked: is_un },
                                            ));
                                            cx.notify();
                                        } else {
                                            let (r, fp) = (this.repo_root.clone(), fp_d.clone());
                                            this.run_git_op(cx, move || git::discard_file(&r, &fp, is_un), false, false);
                                        }
                                    }),
                                ))
                                .child(self.mini_icon_btn(format!("st-{idx}"), IconName::Plus, p.text_dim, cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    let (r, fp) = (r_s.clone(), fp_s.clone());
                                    this.run_git_op(cx, move || git::stage_file(&r, &fp), false, false);
                                })))
                            }),
                    )
                    .into_any_element()
            }
        }
    }

    fn render_changes_tab(&mut self, commit_focused: bool, cx: &mut Context<Self>) -> AnyElement {
        let p = self.palette.clone();
        let Some(ref st) = self.git_status else {
            let title = if self.loading_repo {
                "Loading repository…"
            } else if !self.active_dir.is_empty() {
                "No Git repository here"
            } else {
                "Open a folder in RustyFiles"
            };
            let dir = self.active_dir.clone();
            return div()
                .flex_1()
                .min_h_0()
                .id("empty-scroll")
                .overflow_y_scroll()
                .p(px(14.0))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(9.0))
                        .py(px(22.0))
                        .child(
                            div()
                                .w(px(44.0))
                                .h(px(44.0))
                                .rounded(px(14.0))
                                .bg(p.surface)
                                .border_1()
                                .border_color(p.border)
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(vec_icon(IconName::FolderOpen, 20.0, p.accent)),
                        )
                        .child(div().text_size(p.fs(13.8)).font_weight(FontWeight::SEMIBOLD).text_color(p.text).child(p.tr(title)))
                        .when(!dir.is_empty(), |el| {
                            el.child(div().text_size(p.fs(11.0)).text_color(p.text_muted).child(display_path(&dir)))
                        })
                        .when(!self.loading_repo && !self.active_dir.is_empty(), |el| {
                            let d_pub = self.active_dir.clone();
                            let d_init = self.active_dir.clone();
                            el.child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(7.0))
                                    .child(self.primary_btn("publish-empty", Some(IconName::CloudUpload), p.tr("Publish to GitHub"), cx.listener(move |this, _, _, cx| {
                                        this.open_publish_wizard(d_pub.clone(), cx);
                                    })))
                                    .child(self.chip_btn("init-repo", Some(IconName::GitBranch), p.tr("Init Local"), false, false, cx.listener(move |this, _, _, cx| {
                                        let d = d_init.clone();
                                        this.run_git_op(cx, move || git::init_repo(&d), false, false);
                                    }))),
                            )
                        })
                        .when(!self.recent_repos.is_empty(), |el| {
                            el.child(
                                div()
                                    .w_full()
                                    .mt(px(14.0))
                                    .flex()
                                    .flex_col()
                                    .gap(px(5.0))
                                    .child(div().text_size(p.fs(10.0)).font_weight(FontWeight::BOLD).text_color(p.text_muted).child(p.tr("RECENTLY VISITED IN RUSTYFILES")))
                                    .children(self.recent_repos.iter().take(6).enumerate().map(|(i, r)| {
                                        let rp = r.path.clone();
                                        div()
                                            .id(ElementId::Name(format!("recent-empty-{i}").into()))
                                            .px(px(10.0))
                                            .py(px(8.0))
                                            .rounded(px(11.0))
                                            .bg(p.surface)
                                            .border_1()
                                            .border_color(p.border)
                                            .cursor_pointer()
                                            .hover(|s| s.bg(p.surface_hover).border_color(p.border_strong))
                                            .active(|s| s.bg(p.surface_active))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.cfg.locked_repo = rp.clone();
                                                config::add_recent_repo(&mut this.cfg, &rp);
                                                config::save(&this.cfg);
                                                this.switch_repo(rp.clone(), cx);
                                            }))
                                            .child(div().text_size(p.fs(12.2)).font_weight(FontWeight::SEMIBOLD).text_color(p.text).child(r.name.clone()))
                                            .child(div().text_size(p.fs(10.2)).text_color(p.text_muted).truncate().child(display_path(&r.path)))
                                    })),
                            )
                        }),
                )
                .into_any_element();
        };

        let amend = self.amend;
        let row_count = self.flat_rows.len();
        let has_origin = !st.origin_url.trim().is_empty();
        let pub_root_banner = st.repo_root.clone();
        let pub_root_commit = st.repo_root.clone();
        let pub_root_clean = st.repo_root.clone();

        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .gap(px(10.0))
            .p(px(12.0))
            .when(!has_origin, |el| {
                el.child(
                    div()
                        .flex_shrink_0()
                        .px(px(10.0))
                        .py(px(8.0))
                        .rounded(px(12.0))
                        .bg(p.accent_soft)
                        .border_1()
                        .border_color(p.accent_border)
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.0))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .items_center()
                                .gap(px(7.0))
                                .child(vec_icon(IconName::CloudUpload, 13.5, p.accent))
                                .child(
                                    div()
                                        .text_size(p.fs(10.8))
                                        .text_color(p.text)
                                        .truncate()
                                        .child(p.tr("Local repo · Not published yet")),
                                ),
                        )
                        .child(self.chip_btn(
                            "btn-changes-publish",
                            Some(IconName::CloudUpload),
                            p.tr("Publish"),
                            true,
                            false,
                            cx.listener(move |this, _, _, cx| {
                                this.open_publish_wizard(pub_root_banner.clone(), cx);
                            }),
                        )),
                )
            })
            .when(!st.in_progress.is_empty(), |el| {
                el.child(
                    div()
                        .flex_shrink_0()
                        .p(px(9.0))
                        .rounded(px(11.0))
                        .bg(p.warn_bg)
                        .border_1()
                        .border_color(p.warn)
                        .flex()
                        .items_center()
                        .gap(px(7.0))
                        .child(vec_icon(IconName::CircleAlert, 14.0, p.warn))
                        .child(div().text_size(p.fs(11.0)).text_color(p.text).child(p.tr_format("{} in progress — resolve conflicts first.", &[&st.in_progress.to_uppercase()]))),
                )
            })
            // Commit Composer (fixed at top, never scrolls away; expandable multi-line body!)
            .child({
                let now_c = self.rig.now();
                let body_t = self.commit_body_t.sample(now_c).clamp(0.0, 1.0);
                let subj_len = self.commit_input.read(cx).value().chars().count();
                let body_non_empty = !self.commit_body_input.read(cx).value().trim().is_empty();
                let body_focused = self.commit_body_focused;
                let expand_on = self.commit_expanded || body_non_empty;
                div()
                    .flex_shrink_0()
                    .flex()
                    .flex_col()
                    .gap(px(8.0))
                    .p(px(10.0))
                    .rounded(px(14.0))
                    .bg(p.surface)
                    .border_1()
                    .border_color(p.border)
                    .child(
                        div()
                            .rounded(px(10.0))
                            .border_1()
                            .border_color(if commit_focused { p.accent } else { p.border })
                            .bg(p.input_bg)
                            .px(px(2.0))
                            .py(px(2.0))
                            .flex()
                            .items_center()
                            .hover(|s| if commit_focused { s } else { s.border_color(p.border_strong) })
                            .child(div().flex_1().min_w_0().child(Input::new(&self.commit_input).appearance(false)))
                            .when(self.commit_expanded && subj_len > 0, |r| {
                                r.child(
                                    div()
                                        .pr(px(7.0))
                                        .text_size(p.fs(9.6))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(if subj_len > 72 { p.warn } else { p.text_muted })
                                        .child(format!("{subj_len}/72")),
                                )
                            }),
                    )
                    .when(body_t > 0.02, |col| {
                        col.child(
                            div()
                                .w_full()
                                .max_h(px(124.0 * body_t))
                                .opacity(body_t)
                                .overflow_hidden()
                                .child(
                                    div()
                                        .rounded(px(10.0))
                                        .border_1()
                                        .border_color(if body_focused { p.accent } else { p.border })
                                        .bg(p.input_bg)
                                        .px(px(2.0))
                                        .py(px(2.0))
                                        .child(Textarea::new(&self.commit_body_input).h(px(114.0)).appearance(false)),
                                ),
                        )
                    })
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(4.0))
                                    .child(
                                        div()
                                            .id("chk-amend")
                                            .flex()
                                            .items_center()
                                            .gap(px(6.0))
                                            .px(px(4.0))
                                            .py(px(3.0))
                                            .rounded(px(7.0))
                                            .cursor_pointer()
                                            .hover(|s| s.bg(p.surface_hover))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.amend = !this.amend;
                                                cx.notify();
                                            }))
                                            .child(
                                                div()
                                                    .w(px(15.0))
                                                    .h(px(15.0))
                                                    .rounded(px(4.5))
                                                    .border_1()
                                                    .border_color(if amend { p.accent } else { p.border_strong })
                                                    .bg(if amend { p.accent } else { Hsla::from(rgba(0)) })
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .when(amend, |el| el.child(vec_icon(IconName::Check, 10.5, p.accent_fg))),
                                            )
                                            .child(div().text_size(p.fs(11.2)).text_color(p.text_dim).child(p.tr("Amend"))),
                                    )
                                    .child(self.chip_btn(
                                        "btn-toggle-body",
                                        Some(IconName::FileText),
                                        p.tr("Body"),
                                        expand_on,
                                        false,
                                        cx.listener(|this, _, _, cx| {
                                            this.commit_expanded = !this.commit_expanded;
                                            let tgt = if this.commit_expanded { 1.0 } else { 0.0 };
                                            this.commit_body_t.set_target(tgt, this.rig.now(), this.motion_preset() != MotionPreset::Reduced);
                                            cx.notify();
                                        }),
                                    )),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .child(self.primary_btn("btn-commit", Some(IconName::GitCommitHorizontal), p.tr("Commit"), cx.listener(|this, _, _, cx| {
                                        this.do_commit(false, cx);
                                    })))
                                    .when(has_origin, |row| {
                                        row.child(self.chip_btn("btn-commit-push", Some(IconName::ArrowUp), p.tr("Push"), true, false, cx.listener(|this, _, _, cx| {
                                            this.do_commit(true, cx);
                                        })))
                                    })
                                    .when(!has_origin, |row| {
                                        row.child(self.chip_btn("btn-commit-publish", Some(IconName::CloudUpload), p.tr("Publish"), true, false, cx.listener(move |this, _, _, cx| {
                                            this.open_publish_wizard(pub_root_commit.clone(), cx);
                                        })))
                                    }),
                            ),
                    )
            })
            // True 240Hz Virtualized File List (`uniform_list`) — zero lag even on 3,500 files!
            .when(row_count > 0, |el| {
                el.child(
                    uniform_list(
                        "changes-virtual-list",
                        row_count,
                        cx.processor(|this, range: std::ops::Range<usize>, _window, cx| {
                            range
                                .filter_map(|ix| this.flat_rows.get(ix).cloned().map(|r| (ix, r)))
                                .map(|(ix, row)| this.render_change_row(ix, &row, cx))
                                .collect()
                        }),
                    )
                    .track_scroll(&self.changes_scroll)
                    .flex_1()
                    .min_h_0(),
                )
            })
            .when(row_count == 0, |el| {
                el.child(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(7.0))
                        .py(px(28.0))
                        .rounded(px(14.0))
                        .bg(p.surface)
                        .border_1()
                        .border_color(p.border)
                        .child(vec_icon(IconName::CircleCheck, 24.0, p.ok))
                        .child(div().text_size(p.fs(12.8)).font_weight(FontWeight::MEDIUM).text_color(p.text).child(p.tr("Working tree clean")))
                        .when(!has_origin, |col| {
                            col.child(self.primary_btn("btn-clean-publish", Some(IconName::CloudUpload), p.tr("Publish to GitHub"), cx.listener(move |this, _, _, cx| {
                                this.open_publish_wizard(pub_root_clean.clone(), cx);
                            })))
                        })
                        .child(self.chip_btn("undo-clean", Some(IconName::Undo2), p.tr("Undo last commit"), false, false, cx.listener(|this, _, _, cx| {
                            this.confirm = Some((this.palette.tr("Undo last commit? (Changes stay staged)").into(), ConfirmAction::UndoCommit));
                            cx.notify();
                        }))),
                )
            })
            .into_any_element()
    }

    fn render_history_tab(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let now = self.rig.now();
        let preset = self.motion_preset();
        let hist_rev = self.rig.history_reveal.sample(now).clamp(0.0, 1.0);
        let is_loading_hist = self.loading_history;
        let show_all_files = self.expanded_commit_show_all;
        let expanded_hash = self.expanded_commit.clone();
        let commits_snap = self.commits.clone();
        let acc_vals: Vec<f32> = commits_snap
            .iter()
            .map(|c| {
                let open = expanded_hash.as_deref() == Some(c.hash.as_str());
                self.rig.sample_accordion(&c.hash, open, preset, now)
            })
            .collect();
        let p = self.palette.clone();
        let root = self.repo_root.clone();
        let has_web_url = self
            .git_status
            .as_ref()
            .and_then(|s| git::commit_web_url(&s.origin_url, "0000000"))
            .is_some();
        div()
            .id("history-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.history_scroll)
            .p(px(12.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .child(
                        div()
                            .p(px(11.0))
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
                                            .gap(px(6.0))
                                            .child(vec_icon(IconName::Archive, 13.5, p.accent))
                                            .child(div().text_size(p.fs(12.0)).font_weight(FontWeight::SEMIBOLD).text_color(p.text).child(p.tr_format("Stashes ({})", &[&self.stashes.len().to_string()]))),
                                    )
                                    .child(self.chip_btn("stash-push", Some(IconName::Plus), p.tr("Stash"), true, false, cx.listener(|this, _, _, cx| {
                                        let msg = this.stash_input.read(cx).value().to_string();
                                        let r = this.repo_root.clone();
                                        if !r.is_empty() {
                                            this.run_git_op(cx, move || git::stash_push(&r, &msg), true, false);
                                        }
                                    }))),
                            )
                            .child(div().rounded(px(9.0)).border_1().border_color(p.border).bg(p.input_bg).child(Input::new(&self.stash_input).appearance(false)))
                            .when(self.stashes.is_empty(), |el| el.child(div().text_size(p.fs(11.0)).text_color(p.text_muted).child(p.tr("No stashes saved."))))
                            .children(self.stashes.iter().enumerate().map(|(i, s)| {
                                let ref_p = s.reference.clone();
                                let ref_d = s.reference.clone();
                                let r_pop = root.clone();
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(6.0))
                                    .p(px(7.0))
                                    .rounded(px(9.0))
                                    .bg(p.input_bg)
                                    .child(div().flex_1().min_w_0().truncate().text_size(p.fs(11.2)).text_color(p.text).child(format!("{} · {}", s.reference, s.message)))
                                    .child(
                                        div()
                                            .flex()
                                            .gap(px(4.0))
                                            .child(self.chip_btn(format!("pop-{i}"), None, p.tr("Pop"), true, false, cx.listener(move |this, _, _, cx| {
                                                let (r, rf) = (r_pop.clone(), ref_p.clone());
                                                this.run_git_op(cx, move || git::stash_pop(&r, &rf), true, false);
                                            })))
                                            .child(self.chip_btn(format!("drop-{i}"), None, p.tr("Drop"), false, true, cx.listener(move |this, _, _, cx| {
                                                this.confirm = Some((this.palette.tr_format("Drop {}?", &[&ref_d]), ConfirmAction::DropStash(ref_d.clone())));
                                                cx.notify();
                                            }))),
                                    )
                            })),
                    )
                    .child(
                        div()
                            .p(px(11.0))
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
                                            .gap(px(6.0))
                                            .child(vec_icon(IconName::Clock, 13.5, p.accent))
                                            .child(div().text_size(p.fs(12.0)).font_weight(FontWeight::SEMIBOLD).text_color(p.text).child(p.tr("Recent Commits"))),
                                    )
                                    .child(self.chip_btn("undo-hist", Some(IconName::Undo2), p.tr("Undo Last"), false, false, cx.listener(|this, _, _, cx| {
                                        this.confirm = Some((this.palette.tr("Undo last commit? (Changes stay staged)").into(), ConfirmAction::UndoCommit));
                                        cx.notify();
                                    }))),
                            )
                            .when(commits_snap.is_empty() && is_loading_hist, |el| {
                                el.children((0..3).map(|sk| {
                                    let pulse = 0.42 + 0.18 * (((now as f32) * 3.2) + sk as f32 * 0.7).sin();
                                    div()
                                        .p(px(9.0))
                                        .rounded(px(11.0))
                                        .bg(p.input_bg)
                                        .border_1()
                                        .border_color(p.border)
                                        .opacity(pulse)
                                        .flex()
                                        .flex_col()
                                        .gap(px(6.0))
                                        .child(div().w(px(210.0 - sk as f32 * 30.0)).h(px(11.0)).rounded(px(5.0)).bg(p.surface_hover))
                                        .child(
                                            div()
                                                .flex()
                                                .gap(px(7.0))
                                                .child(div().w(px(52.0)).h(px(10.0)).rounded(px(4.0)).bg(p.accent_soft))
                                                .child(div().w(px(96.0)).h(px(10.0)).rounded(px(4.0)).bg(p.surface_hover)),
                                        )
                                }))
                            })
                            .when(commits_snap.is_empty() && !is_loading_hist, |el| el.child(div().text_size(p.fs(11.0)).text_color(p.text_muted).child(p.tr("No commits yet."))))
                            .children(commits_snap.iter().enumerate().map(|(ci, c)| {
                                let rev_row = ((hist_rev - (ci.min(8) as f32) * 0.04) / 0.65).clamp(0.0, 1.0);
                                let is_open = expanded_hash.as_deref() == Some(c.hash.as_str());
                                let acc_t = acc_vals[ci];
                                let at = acc_t.clamp(0.0, 1.0);
                                let drawer_visible = at > 0.01;
                                let h_toggle = c.hash.clone();
                                let h_web = c.hash.clone();
                                let s_web = c.short.clone();
                                let h_web2 = c.hash.clone();
                                let s_web2 = c.short.clone();
                                let h_web3 = c.hash.clone();
                                let s_web3 = c.short.clone();
                                let h_rev_all = c.hash.clone();
                                let s_rev_all = c.short.clone();
                                let files_snap = c.files.clone();
                                let bdr_col = lerp_hsla(p.border, p.accent_border, at);

                                div()
                                    .opacity(if commits_snap.is_empty() { 1.0 } else { 0.3 + 0.7 * rev_row })
                                    .mt(px((1.0 - rev_row) * 5.0))
                                    .rounded(px(11.0))
                                    .bg(p.input_bg)
                                    .border_1()
                                    .border_color(bdr_col)
                                    .overflow_hidden()
                                    .flex()
                                    .flex_col()
                                    // Commit header row (rounded inside parent border — zero hover corner bleed!)
                                    .child(
                                        div()
                                            .id(ElementId::Name(format!("cm-{ci}").into()))
                                            .p(px(8.5))
                                            .when(!drawer_visible, |d| d.rounded(px(10.0)))
                                            .when(drawer_visible, |d| d.rounded_t(px(10.0)))
                                            .flex()
                                            .flex_col()
                                            .gap(px(4.0))
                                            .cursor_pointer()
                                            .hover(|s| s.bg(p.surface_hover))
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.toggle_commit_expand(h_toggle.clone(), cx);
                                            }))
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .justify_between()
                                                    .gap(px(6.0))
                                                    .child(div().flex_1().min_w_0().text_size(p.fs(11.7)).font_weight(FontWeight::MEDIUM).text_color(p.text).truncate().child(c.subject.clone()))
                                                    .child(
                                                        div()
                                                            .flex()
                                                            .items_center()
                                                            .gap(px(2.0))
                                                            .flex_shrink_0()
                                                            .when(has_web_url, |el| {
                                                                el.child(self.mini_icon_btn(format!("cm-web-{ci}"), IconName::ExternalLink, p.text_muted, cx.listener(move |this, _, _, cx| {
                                                                    cx.stop_propagation();
                                                                    this.open_commit_in_browser(&h_web, &s_web, cx);
                                                                })))
                                                            })
                                                            .child(vec_icon(if is_open { IconName::ChevronDown } else { IconName::ChevronRight }, 12.5, p.text_muted)),
                                                    ),
                                            )
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(7.0))
                                                    .text_size(p.fs(10.1))
                                                    .child(
                                                        div()
                                                            .id(ElementId::Name(format!("cm-sha-{ci}").into()))
                                                            .px(px(5.5))
                                                            .py(px(0.5))
                                                            .rounded(px(5.0))
                                                            .bg(p.accent_soft)
                                                            .text_color(p.accent)
                                                            .cursor_pointer()
                                                            .hover(|s| s.bg(p.accent_hover))
                                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                                cx.stop_propagation();
                                                                this.open_commit_in_browser(&h_web2, &s_web2, cx);
                                                            }))
                                                            .child(c.short.clone()),
                                                    )
                                                    .child(div().text_color(p.text_dim).truncate().child(c.author.clone()))
                                                    .child(div().text_color(p.text_muted).flex_shrink_0().child(c.rel.clone())),
                                            ),
                                    )
                                    // Zero double-scrolling 240Hz spring accordion drawer (shows 8 files inline + 'Show all'!)
                                    .when(drawer_visible, |card| {
                                        const MAX_INLINE_FILES: usize = 8;
                                        let has_more = files_snap.len() > MAX_INLINE_FILES;
                                        let visible_len = if show_all_files || !has_more {
                                            files_snap.len()
                                        } else {
                                            MAX_INLINE_FILES
                                        };
                                        let extra_btn_h = if has_more { 30.0 } else { 0.0 };
                                        let natural_h = 62.0 + (visible_len.max(1) as f32 * 34.5) + extra_btn_h;
                                        let cur_h = (natural_h * at).max(0.0);
                                        let inner_slide = (1.0 - at) * -8.0;
                                        card.child(
                                            div()
                                                .h(px(cur_h))
                                                .overflow_hidden()
                                                .opacity((at * 1.25).clamp(0.0, 1.0))
                                                .rounded_b(px(10.0))
                                                .border_t_1()
                                                .border_color(p.border)
                                                .bg(p.surface)
                                                .child(
                                                    div()
                                                        .w_full()
                                                        .px(px(8.0))
                                                        .py(px(7.0))
                                                        .mt(px(inner_slide))
                                                        .flex()
                                                        .flex_col()
                                                        .gap(px(4.5))
                                                        .child(
                                                            div()
                                                                .flex_shrink_0()
                                                                .flex()
                                                                .items_center()
                                                                .justify_between()
                                                                .gap(px(6.0))
                                                                .child(
                                                                    div()
                                                                        .text_size(p.fs(9.8))
                                                                        .font_weight(FontWeight::BOLD)
                                                                        .text_color(p.text_muted)
                                                                        .child(p.tr_format(if files_snap.len() == 1 { "{} FILE" } else { "{} FILES" }, &[&files_snap.len().to_string()])),
                                                                )
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .items_center()
                                                                .gap(px(4.0))
                                                                .when(has_web_url, |el| {
                                                                    el.child(self.chip_btn(format!("cm-ow-{ci}"), Some(IconName::ExternalLink), p.tr("Open"), false, false, cx.listener(move |this, _, _, cx| {
                                                                        this.open_commit_in_browser(&h_web3, &s_web3, cx);
                                                                    })))
                                                                })
                                                                .child(self.chip_btn(format!("cm-rv-{ci}"), Some(IconName::RotateCcw), p.tr("Revert"), false, true, cx.listener(move |this, _, _, cx| {
                                                                    this.confirm = Some((
                                                                        this.palette.tr_format("Revert entire commit {}?", &[&s_rev_all]),
                                                                        ConfirmAction::RevertCommit { hash: h_rev_all.clone() },
                                                                    ));
                                                                    cx.notify();
                                                                }))),
                                                        ),
                                                )
                                                .when(files_snap.is_empty(), |el| {
                                                    el.child(div().text_size(p.fs(10.5)).text_color(p.text_muted).child(p.tr("No file changes recorded.")))
                                                })
                                                .when(!files_snap.is_empty(), |el| {
                                                    el.child(
                                                        div()
                                                            .flex_shrink_0()
                                                            .text_size(p.fs(9.6))
                                                            .text_color(p.text_muted)
                                                            .child(p.tr("Hold Diff to preview & scroll · Undo reverts just that file.")),
                                                    )
                                                })
                                                .children(files_snap.iter().take(visible_len).enumerate().map(|(fi, cf)| {
                                                    let row_t = ((at - (fi.min(6) as f32) * 0.045) / 0.62).clamp(0.0, 1.0);
                                                    let (base, dir_part) = match cf.path.rfind('/') {
                                                        Some(pos) => (cf.path[pos + 1..].to_string(), cf.path[..pos].to_string()),
                                                        None => (cf.path.clone(), String::new()),
                                                    };
                                                    let (b_txt, b_fg, b_bg) = match cf.status {
                                                        'A' => ("A", p.ok, p.ok_bg),
                                                        'D' => ("D", p.danger, p.danger_bg),
                                                        'R' => ("R", p.accent, p.accent_soft),
                                                        _ => ("M", p.warn, p.warn_bg),
                                                    };
                                                    let h_diff = c.hash.clone();
                                                    let s_diff = c.short.clone();
                                                    let p_diff = cf.path.clone();
                                                    let h_rev = c.hash.clone();
                                                    let s_rev = c.short.clone();
                                                    let p_rev = cf.path.clone();
                                                    let st_rev = cf.status;
                                                    let hov = p.surface_hover;
                                                    let hov_bdr = p.accent_border;

                                                    div()
                                                        .flex_shrink_0()
                                                        .h(px(30.0))
                                                        .opacity(row_t)
                                                        .flex()
                                                        .items_center()
                                                        .gap(px(6.0))
                                                        .px(px(6.0))
                                                        .rounded(px(7.5))
                                                        .bg(p.input_bg)
                                                        .border_1()
                                                        .border_color(p.border)
                                                        .child(
                                                            div()
                                                                .w(px(15.0))
                                                                .h(px(15.0))
                                                                .flex_shrink_0()
                                                                .rounded(px(4.0))
                                                                .bg(b_bg)
                                                                .text_color(b_fg)
                                                                .text_size(p.fs(9.0))
                                                                .font_weight(FontWeight::BOLD)
                                                                .flex()
                                                                .items_center()
                                                                .justify_center()
                                                                .child(b_txt),
                                                        )
                                                        .child(
                                                            div()
                                                                .flex_1()
                                                                .min_w_0()
                                                                .flex()
                                                                .flex_col()
                                                                .child(div().text_size(p.fs(10.8)).text_color(p.text).truncate().child(base))
                                                                .when(!dir_part.is_empty(), |col| {
                                                                    col.child(div().text_size(p.fs(9.3)).text_color(p.text_muted).truncate().child(dir_part))
                                                                }),
                                                        )
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .items_center()
                                                                .gap(px(3.0))
                                                                .flex_shrink_0()
                                                                .child(
                                                                    div()
                                                                        .id(ElementId::Name(format!("cf-diff-{ci}-{fi}").into()))
                                                                        .px(px(6.5))
                                                                        .py(px(3.0))
                                                                        .rounded(px(6.5))
                                                                        .bg(p.accent_soft)
                                                                        .border_1()
                                                                        .border_color(p.accent_border)
                                                                        .flex()
                                                                        .items_center()
                                                                        .gap(px(3.5))
                                                                        .text_size(p.fs(9.8))
                                                                        .font_weight(FontWeight::MEDIUM)
                                                                        .text_color(p.accent)
                                                                        .cursor_pointer()
                                                                        .hover(move |s| s.bg(hov).border_color(hov_bdr))
                                                                        .on_mouse_down(MouseButton::Left, cx.listener(move |this, _, _, cx| {
                                                                            cx.stop_propagation();
                                                                            this.start_hold_commit_diff(h_diff.clone(), s_diff.clone(), p_diff.clone(), cx);
                                                                        }))
                                                                        .on_click(|_, _, cx| {
                                                                            cx.stop_propagation();
                                                                        })
                                                                        .child(vec_icon(IconName::Eye, 10.5, p.accent))
                                                                        .child(p.tr("Diff")),
                                                                )
                                                                .child(self.mini_icon_btn(format!("cf-rev-{ci}-{fi}"), IconName::Undo2, p.danger, cx.listener(move |this, _, _, cx| {
                                                                    cx.stop_propagation();
                                                                    this.confirm = Some((
                                                                        this.palette.tr_format("Revert {} from {}?", &[&p_rev, &s_rev]),
                                                                        ConfirmAction::RevertCommitFile {
                                                                            hash: h_rev.clone(),
                                                                            path: p_rev.clone(),
                                                                            status: st_rev,
                                                                        },
                                                                    ));
                                                                    cx.notify();
                                                                }))),
                                                        )
                                                }))
                                                .when(has_more, |col| {
                                                    let total_f = files_snap.len();
                                                    col.child(
                                                        div()
                                                            .pt(px(2.0))
                                                            .flex()
                                                            .justify_center()
                                                            .child(self.chip_btn(
                                                                format!("cm-more-{ci}"),
                                                                Some(if show_all_files { IconName::ChevronUp } else { IconName::ChevronDown }),
                                                                if show_all_files { p.tr("Show fewer").to_string() } else { p.tr_format("Show all {} files", &[&total_f.to_string()]) },
                                                                false,
                                                                false,
                                                                cx.listener(|this, _, _, cx| {
                                                                    this.expanded_commit_show_all = !this.expanded_commit_show_all;
                                                                    cx.notify();
                                                                }),
                                                            )),
                                                    )
                                                }),
                                                ),
                                        )
                                    })
                            })),
                    ),
            )
            .into_any_element()
    }

    fn render_accounts_tab(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = self.palette.clone();
        let warn = self.auth.global_override_store || !self.auth.using_manager;
        let origin_url = self.git_status.as_ref().map(|s| s.origin_url.clone()).unwrap_or_default();
        let is_gh_ssh = self.git_status.as_ref().map(|s| s.is_github && s.is_ssh).unwrap_or(false);

        div()
            .id("accounts-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.accounts_scroll)
            .p(px(12.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.0))
                    .when(warn, |el| {
                        el.child(
                            div()
                                .p(px(11.0))
                                .rounded(px(13.0))
                                .bg(p.warn_bg)
                                .border_1()
                                .border_color(p.warn)
                                .flex()
                                .flex_col()
                                .gap(px(8.0))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(6.0))
                                        .child(vec_icon(IconName::ShieldAlert, 15.0, p.warn))
                                        .child(div().text_size(p.fs(11.8)).font_weight(FontWeight::BOLD).text_color(p.text).child(p.tr("Plaintext credential store detected"))),
                                )
                                .child(div().text_size(p.fs(10.8)).text_color(p.text_dim).child(p.tr("Git is using credential.helper=store instead of Windows Credential Manager, which can break GitHub logins or re-prompt.")))
                                .child(
                                    div()
                                        .flex()
                                        .gap(px(6.0))
                                        .child(self.primary_btn("fix-helper", Some(IconName::ShieldCheck), p.tr("Use Secure Vault"), cx.listener(|this, _, _, cx| {
                                            this.run_git_op(cx, auth::fix_credential_helper, false, true);
                                        })))
                                        .when(self.auth.has_plaintext_credentials, |el2| {
                                            el2.child(self.chip_btn("arch-cred", None, p.tr("Archive Plaintext"), false, false, cx.listener(|this, _, _, cx| {
                                                this.confirm = Some((this.palette.tr("Back up & remove plaintext ~/.git-credentials?").into(), ConfirmAction::ArchivePlaintext));
                                                cx.notify();
                                            })))
                                        }),
                                ),
                        )
                    })
                    .child(
                        div()
                            .p(px(11.0))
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
                                            .gap(px(6.0))
                                            .child(vec_icon(IconName::ShieldCheck, 14.0, p.accent))
                                            .child(div().text_size(p.fs(12.2)).font_weight(FontWeight::SEMIBOLD).text_color(p.text).child(p.tr("GitHub Accounts"))),
                                    )
                                    .child(
                                        div()
                                            .px(px(7.5))
                                            .py(px(2.0))
                                            .rounded(px(99.0))
                                            .bg(if self.auth.using_manager { p.ok_bg } else { p.warn_bg })
                                            .text_color(if self.auth.using_manager { p.ok } else { p.warn })
                                            .text_size(p.fs(10.0))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(if self.auth.using_manager {
                                                format!("GCM {}", self.auth.gcm_version)
                                            } else {
                                                p.tr_format("helper: {}", &[if self.auth.effective_helper.is_empty() { p.tr("none") } else { &self.auth.effective_helper }])
                                            }),
                                    ),
                            )
                            .child(div().text_size(p.fs(10.8)).text_color(p.text_dim).child(p.tr("Sign in once via browser OAuth—tokens stay encrypted in Windows Credential Manager across Git, VS Code & RustyFiles.")))
                            .when(self.auth.accounts.is_empty(), |el| {
                                el.child(div().text_size(p.fs(11.0)).text_color(p.text_muted).child(p.tr("No GitHub accounts linked in vault yet.")))
                            })
                            .children(self.auth.accounts.iter().enumerate().map(|(i, acct)| {
                                let a_def = acct.clone();
                                let a_loc = acct.clone();
                                let a_out = acct.clone();
                                let is_def = self.auth.global_github_user == *acct;
                                let is_loc = self.auth.local_github_user == *acct;
                                let has_repo = !self.repo_root.is_empty();
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(6.0))
                                    .p(px(8.5))
                                    .rounded(px(11.0))
                                    .bg(p.input_bg)
                                    .border_1()
                                    .border_color(p.border)
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .gap(px(3.0))
                                            .child(div().text_size(p.fs(12.2)).font_weight(FontWeight::SEMIBOLD).text_color(p.text).child(format!("@{acct}")))
                                            .child(
                                                div()
                                                    .flex()
                                                    .gap(px(4.0))
                                                    .when(is_def, |el| el.child(div().px(px(5.0)).rounded(px(5.0)).bg(p.accent_soft).text_color(p.accent).text_size(p.fs(9.0)).font_weight(FontWeight::BOLD).child(p.tr("DEFAULT"))))
                                                    .when(is_loc, |el| el.child(div().px(px(5.0)).rounded(px(5.0)).bg(p.warn_bg).text_color(p.warn).text_size(p.fs(9.0)).font_weight(FontWeight::BOLD).child(p.tr("THIS REPO")))),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .gap(px(4.0))
                                            .when(!is_def, |el| {
                                                el.child(self.chip_btn(format!("def-{i}"), None, p.tr("Default"), false, false, cx.listener(move |this, _, _, cx| {
                                                    let a = a_def.clone();
                                                    this.run_git_op(cx, move || auth::bind_account(&a, false, ""), false, true);
                                                })))
                                            })
                                            .when(has_repo && !is_loc, |el| {
                                                el.child(self.chip_btn(format!("loc-{i}"), None, p.tr("Bind"), true, false, cx.listener(move |this, _, _, cx| {
                                                    let (a, r) = (a_loc.clone(), this.repo_root.clone());
                                                    this.run_git_op(cx, move || auth::bind_account(&a, true, &r), false, true);
                                                })))
                                            })
                                            .child(self.chip_btn(format!("out-{i}"), Some(IconName::LogOut), "", false, true, cx.listener(move |this, _, _, cx| {
                                                this.confirm = Some((this.palette.tr_format("Unlink @{} from vault?", &[&a_out]), ConfirmAction::LogoutAccount(a_out.clone())));
                                                cx.notify();
                                            }))),
                                    )
                            }))
                            .child(self.primary_btn("gh-login", Some(IconName::LogIn), p.tr("Link GitHub Account (Browser)"), cx.listener(|this, _, _, cx| {
                                this.toast(ToastMessage::Ui(this.palette.tr("Complete sign-in in your browser…").into()), true, false, cx);
                                this.run_git_op(cx, auth::login_browser, false, true);
                            })))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(6.0))
                                    .pt(px(5.0))
                                    .border_t_1()
                                    .border_color(p.border)
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(5.0))
                                            .child(vec_icon(IconName::KeyRound, 11.5, p.text_muted))
                                            .child(div().text_size(p.fs(10.5)).text_color(p.text_muted).child(p.tr("Or save a Personal Access Token directly into Vault"))),
                                    )
                                    .child(div().rounded(px(9.0)).border_1().border_color(p.border).bg(p.input_bg).child(Input::new(&self.pat_user_input).appearance(false)))
                                    .child(div().rounded(px(9.0)).border_1().border_color(p.border).bg(p.input_bg).child(Input::new(&self.pat_token_input).appearance(false)))
                                    .child(self.chip_btn("save-pat", Some(IconName::KeyRound), p.tr("Save Token to Vault"), false, false, cx.listener(|this, _, _, cx| {
                                        let u = this.pat_user_input.read(cx).value().to_string();
                                        let t = this.pat_token_input.read(cx).value().to_string();
                                        this.run_git_op(cx, move || auth::save_pat(&u, &t), false, true);
                                    }))),
                            ),
                    )
                    .child(
                        div()
                            .p(px(11.0))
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
                                            .gap(px(6.0))
                                            .child(vec_icon(IconName::Globe, 13.5, p.accent))
                                            .child(div().text_size(p.fs(12.0)).font_weight(FontWeight::SEMIBOLD).text_color(p.text).child(p.tr("Remote Connection"))),
                                    )
                                    .child(self.chip_btn("test-remote", Some(IconName::Check), p.tr("Test Auth"), true, false, cx.listener(|this, _, _, cx| {
                                        let r = this.repo_root.clone();
                                        this.run_git_op(cx, move || auth::test_remote(&r), false, false);
                                    }))),
                            )
                            .child(div().p(px(7.0)).rounded(px(9.0)).bg(p.input_bg).text_size(p.fs(10.6)).text_color(p.text_dim).truncate().child(if origin_url.is_empty() { p.tr("No origin remote configured").into() } else { origin_url.clone() }))
                            .when(origin_url.is_empty() && !self.repo_root.is_empty(), |el| {
                                let r_pub = self.repo_root.clone();
                                el.child(self.primary_btn("acct-publish-wizard", Some(IconName::CloudUpload), p.tr("Guided Publish / Link to GitHub"), cx.listener(move |this, _, _, cx| {
                                    this.open_publish_wizard(r_pub.clone(), cx);
                                })))
                            })
                            .child(
                                div()
                                    .flex()
                                    .gap(px(6.0))
                                    .child(div().flex_1().rounded(px(9.0)).border_1().border_color(p.border).bg(p.input_bg).child(Input::new(&self.remote_input).appearance(false)))
                                    .child(self.chip_btn("set-remote", None, p.tr("Save"), false, false, cx.listener(|this, _, _, cx| {
                                        let u = this.remote_input.read(cx).value().to_string();
                                        let r = this.repo_root.clone();
                                        this.run_git_op(cx, move || git::set_remote(&r, &u), false, false);
                                    }))),
                            )
                            .when(is_gh_ssh, |el| {
                                let o = origin_url.clone();
                                el.child(self.chip_btn("sw-https", Some(IconName::ShieldCheck), p.tr("Switch SSH → HTTPS (Credential Manager)"), true, false, cx.listener(move |this, _, _, cx| {
                                    let (r, o) = (this.repo_root.clone(), o.clone());
                                    this.run_git_op(cx, move || git::switch_remote_https(&r, &o), false, false);
                                })))
                            })
                            .when(!self.auth.ssh_keys.is_empty(), |el| {
                                el.child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .child(div().text_size(p.fs(10.5)).text_color(p.text_muted).child(format!("SSH: {}", self.auth.ssh_keys.join(", "))))
                                        .child(self.chip_btn("test-ssh", None, p.tr("Test SSH"), false, false, cx.listener(|this, _, _, cx| {
                                            this.run_git_op(cx, auth::test_ssh, false, false);
                                        }))),
                                )
                            }),
                    )
                    .child(
                        div()
                            .p(px(11.0))
                            .rounded(px(14.0))
                            .bg(p.surface)
                            .border_1()
                            .border_color(p.border)
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .child(vec_icon(IconName::User, 13.5, p.accent))
                                    .child(div().text_size(p.fs(12.0)).font_weight(FontWeight::SEMIBOLD).text_color(p.text).child(p.tr("Commit Identity"))),
                            )
                            .child(div().rounded(px(9.0)).border_1().border_color(p.border).bg(p.input_bg).child(Input::new(&self.id_name_input).appearance(false)))
                            .child(div().rounded(px(9.0)).border_1().border_color(p.border).bg(p.input_bg).child(Input::new(&self.id_email_input).appearance(false)))
                            .child(
                                div()
                                    .flex()
                                    .gap(px(6.0))
                                    .child(self.chip_btn("id-glob", None, p.tr("Save Global"), false, false, cx.listener(|this, _, _, cx| {
                                        let n = this.id_name_input.read(cx).value().to_string();
                                        let e = this.id_email_input.read(cx).value().to_string();
                                        this.run_git_op(cx, move || auth::save_identity(&n, &e, false, ""), false, true);
                                    })))
                                    .child(self.chip_btn("id-loc", None, p.tr("Save This Repo"), true, false, cx.listener(|this, _, _, cx| {
                                        let n = this.id_name_input.read(cx).value().to_string();
                                        let e = this.id_email_input.read(cx).value().to_string();
                                        let r = this.repo_root.clone();
                                        this.run_git_op(cx, move || auth::save_identity(&n, &e, true, &r), false, true);
                                    }))),
                            ),
                    ),
            )
            .into_any_element()
    }

    fn setting_toggle(
        &self,
        id: impl Into<SharedString>,
        label: &'static str,
        sub: Option<&'static str>,
        _checked: bool,
        slide_t: f32,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Stateful<Div> {
        let p = &self.palette;
        let hov = p.surface_hover;
        let t = slide_t.clamp(0.0, 1.0);
        // Exact iOS pill geometry: outer 36x20 border_1 -> inner 34x18 -> 14px thumb centered at y=2..16!
        let squish = 2.6 * (std::f32::consts::PI * t).sin().max(0.0);
        let thumb_w = 14.0 + squish;
        let thumb_left = 2.0 + (16.0 - squish) * t;
        let track_bg = lerp_hsla(p.surface_active, p.accent, t);
        let track_rim = if p.is_liquid { p.liquid_lens_rim } else { lerp_hsla(p.border, p.accent_border, t) };
        div()
            .id(ElementId::Name(id.into()))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(10.0))
            .px(px(6.0))
            .py(px(6.5))
            .rounded(px(9.0))
            .cursor_pointer()
            .hover(move |s| s.bg(hov))
            .on_click(on_click)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(div().text_size(p.fs(11.8)).text_color(p.text).child(p.tr(label)))
                    .when_some(sub, |el, s| el.child(div().text_size(p.fs(10.0)).text_color(p.text_muted).child(p.tr(s)))),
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

    fn render_settings_tab(
        &mut self,
        live_panel_w: f32,
        surf_x: f32,
        mode_x: f32,
        mot_x: f32,
        dock_x: f32,
        op_val: f32,
        sh_val: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let now = self.rig.now();
        let preset = self.motion_preset();
        let autostart = platform::is_autostart_enabled();

        let t_rf_theme = self.rig.sample_toggle("set-rf-theme", self.cfg.sync_rustyfiles_theme, preset, now);
        let t_rf_font = self.rig.sample_toggle("set-rf-font", self.cfg.sync_rustyfiles_font, preset, now);
        let t_notch = self.rig.sample_toggle("set-notch-black", self.cfg.pure_black_notch, preset, now);
        let t_rf = self.rig.sample_toggle("set-rf", self.cfg.track_rustyfiles, preset, now);
        let t_autohide = self.rig.sample_toggle("set-autohide", self.cfg.auto_hide_pill, preset, now);
        let autohide_sub_t = self.rig.sample_toggle("set-autohide-sub", self.cfg.auto_hide_pill, preset, now);
        let t_autohide_invis = self.rig.sample_toggle("set-autohide-invis", self.cfg.auto_hide_invisible, preset, now);
        let t_auto = self.rig.sample_toggle("set-auto", autostart, preset, now);
        let t_hub = self.rig.sample_toggle("set-dcislands-hub", self.cfg.sync_dcislands_hub, preset, now);
        let t_untr = self.rig.sample_toggle("set-untr", self.cfg.show_untracked, preset, now);
        let t_conf = self.rig.sample_toggle("set-conf", self.cfg.confirm_discard, preset, now);
        let t_diff_unpin = self.rig.sample_toggle("set-diff-unpin", self.cfg.diff_auto_unpin_on_leave, preset, now);
        let t_up = self.rig.sample_toggle("set-up", self.cfg.default_push_set_upstream, preset, now);

        let p = self.palette.clone();
        // Match the ACTUAL live rendered capsule width -> 12px pane pad -> 11px card pad -> 1px border
        let seg_w = (live_panel_w - 48.0).max(240.0);
        let cat_bar_w = (live_panel_w - 24.0).max(264.0);
        let cat_slot_w = (cat_bar_w - 2.0) / 3.0;
        let cur_cat = self.settings_cat;
        let cat_x = self.rig.settings_cat_idx.sample(now).clamp(0.0, 2.0);
        let cat_vel = self.rig.settings_cat_idx.remaining_delta(now).min(1.0);
        let cat_fade = self.settings_cat_fade.sample(now).clamp(0.0, 1.0);
        let cat_slide_x = (1.0 - cat_fade) * 10.0 * self.settings_cat_dir;
        let studio_t = self.theme_studio_t.sample(now).clamp(0.0, 1.0);
        let font_t = self.font_picker_t.sample(now).clamp(0.0, 1.0);
        let is_liq = p.is_liquid;
        let surf_vel = self.rig.surface_idx.remaining_delta(now).min(1.0);
        let mode_vel = self.rig.mode_idx.remaining_delta(now).min(1.0);
        let mot_vel = self.rig.motion_idx.remaining_delta(now).min(1.0);
        let dock_vel = self.rig.dock_idx.remaining_delta(now).min(1.0);
        let active_scroll = match cur_cat {
            SettingsCategory::Appearance => &self.settings_scroll_app,
            SettingsCategory::Behavior => &self.settings_scroll_beh,
            SettingsCategory::System => &self.settings_scroll_sys,
        };
        let scroll_id = match cur_cat {
            SettingsCategory::Appearance => "settings-scroll-app",
            SettingsCategory::Behavior => "settings-scroll-beh",
            SettingsCategory::System => "settings-scroll-sys",
        };

        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(
                div()
                    .px(px(12.0))
                    .pt(px(10.0))
                    .pb(px(4.0))
                    .child(
                        div()
                            .relative()
                            .w(px(cat_bar_w))
                            .h(px(30.0))
                            .rounded(px(10.0))
                            .bg(p.input_bg)
                            .border_1()
                            .border_color(p.border)
                            .flex()
                            .items_center()
                            .child(render_lens_pill(&p, cat_x * cat_slot_w, cat_slot_w, cat_vel))
                            .children([
                                (SettingsCategory::Appearance, "Appearance"),
                                (SettingsCategory::Behavior, "Behavior"),
                                (SettingsCategory::System, "System"),
                            ].into_iter().map(|(cat, lbl)| {
                                let active = cur_cat == cat;
                                div()
                                    .id(ElementId::Name(format!("hg-set-cat-{lbl}").into()))
                                    .w(px(cat_slot_w))
                                    .h_full()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_size(p.fs(10.6))
                                    .font_weight(if active { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM })
                                    .text_color(if active { if is_liq { p.text } else { p.accent } } else { p.text_dim })
                                    .cursor_pointer()
                                    .hover(|s| if active { s } else { s.text_color(p.text) })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if this.settings_cat != cat {
                                            this.settings_cat_dir = if (cat as usize) > (this.settings_cat as usize) { 1.0 } else { -1.0 };
                                            this.settings_cat = cat;
                                            let now = this.rig.now();
                                            let anim = this.motion_preset() != MotionPreset::Reduced;
                                            this.rig.set_settings_cat_idx(cat as usize, this.motion_preset());
                                            this.settings_cat_fade.snap_and_animate(0.0, 1.0, SpringSpec::new(36.0, 0.94), now, anim);
                                            cx.notify();
                                        }
                                    }))
                                    .child(p.tr(lbl))
                            })),
                    ),
            )
            .child(
                div()
                    .id(scroll_id)
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .track_scroll(active_scroll)
                    .px(px(12.0))
                    .pt(px(6.0))
                    .pb(px(12.0))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(10.0))
                            .opacity(0.35 + 0.65 * cat_fade)
                            .ml(px(cat_slide_x))
                            // ---- APPEARANCE & THEMES CARD ----
                            .when(cur_cat == SettingsCategory::Appearance, |col| col.child({
                        let syncing_rf = self.cfg.sync_rustyfiles_theme && p.rf_found;
                        let sync_label = if p.look_active && self.cfg.sync_rustyfiles_theme {
                            format!("{} · {}%", p.active_theme_label, (p.text_scale * 100.0).round() as i32)
                        } else if syncing_rf {
                            p.tr_format("Synced · {} · {}", &[&p.active_theme_label, &p.active_surface_label])
                        } else if !p.rf_found {
                            p.tr_format("Standalone · {} · {}", &[&p.active_theme_label, &p.active_surface_label])
                        } else {
                            p.tr_format("Custom · {} · {}", &[&p.active_theme_label, &p.active_surface_label])
                        };
                        let cur_surface = theme::normalize_surface(&self.cfg.glass_style);
                        let dark_active = p.is_oled || self.cfg.theme_override != "light";
                        let show_manual_pickers = !syncing_rf;

                        let builtin_list: Vec<ThemeEntry> = self.available_themes.iter().filter(|t| t.source == ThemeSource::BuiltIn).cloned().collect();
                        let custom_list: Vec<ThemeEntry> = self.available_themes.iter().filter(|t| t.source == ThemeSource::Custom).cloned().collect();
                        let rf_list: Vec<ThemeEntry> = self.available_themes.iter().filter(|t| t.source == ThemeSource::RustyFiles).cloned().collect();

                        let render_swatch_chip = |_this: &Self, id_str: String, th: ThemeEntry, deletable: bool, cx: &mut Context<Self>| -> AnyElement {
                            let active = p.active_theme_id == th.id;
                            let th_id = th.id.clone();
                            let th_del = th.id.clone();
                            let hov = p.surface_hover;
                            let hov_bdr = p.border_strong;
                            let act_bg = p.surface_active;
                            div()
                                .id(ElementId::Name(id_str.into()))
                                .px(px(8.0))
                                .py(px(4.5))
                                .rounded(px(9.0))
                                .bg(if active { p.accent_soft } else { p.input_bg })
                                .border_1()
                                .border_color(if active { p.accent } else { p.border })
                                .flex()
                                .items_center()
                                .gap(px(5.5))
                                .cursor_pointer()
                                .hover(move |s| if active { s } else { s.bg(hov).border_color(hov_bdr) })
                                .active(move |s| s.bg(act_bg))
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.cfg.sync_rustyfiles_theme = false;
                                    this.cfg.rustyfiles_theme_pick = th_id.clone();
                                    this.cfg.pre_sync_theme_pick = th_id.clone();
                                    config::save(&this.cfg);
                                    this.reload_theme_now(Some(window), cx);
                                }))
                                .child(
                                    div()
                                        .w(px(13.0))
                                        .h(px(13.0))
                                        .rounded(px(99.0))
                                        .bg(rgb(th.bg_hex))
                                        .border_1()
                                        .border_color(p.border_strong)
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .child(div().w(px(5.5)).h(px(5.5)).rounded(px(99.0)).bg(rgb(th.accent_hex))),
                                )
                                .child(
                                    div()
                                        .text_size(p.fs(10.6))
                                        .font_weight(if active { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM })
                                        .text_color(if active { p.accent } else { p.text })
                                        .child(th.label.clone()),
                                )
                                .when(deletable, |el| {
                                    el.child(
                                        div()
                                            .id(ElementId::Name(format!("del-th-{th_del}").into()))
                                            .w(px(14.0))
                                            .h(px(14.0))
                                            .rounded(px(99.0))
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .hover(|s| s.bg(p.danger_bg))
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                cx.stop_propagation();
                                                match theme::delete_custom_theme(&th_del) {
                                                    Ok(()) => {
                                                        if this.cfg.rustyfiles_theme_pick == th_del {
                                                            this.cfg.rustyfiles_theme_pick = "builtin:default".into();
                                                            config::save(&this.cfg);
                                                        }
                                                        this.reload_theme_now(Some(window), cx);
                                                        this.toast(ToastMessage::Ui(this.palette.tr("Deleted custom theme").into()), true, false, cx);
                                                    }
                                                    Err(e) => this.toast(ToastMessage::Diagnostic(e), false, false, cx),
                                                }
                                            }))
                                            .child(vec_icon(IconName::X, 9.5, p.text_muted)),
                                    )
                                })
                                .into_any_element()
                        };

                        let surf_slot_w = (seg_w - 2.0) / 5.0;
                        let mode_slot_w = (seg_w - 2.0) / 2.0;

                        let op_frac = ((op_val - 0.52) / (0.96 - 0.52)).clamp(0.0, 1.0);
                        let sh_frac = sh_val.clamp(0.0, 1.0);
                        let slider_track_w = seg_w - 20.0;
                        let op_active = self.active_slider == Some(ActiveSlider::Opacity);
                        let sh_active = self.active_slider == Some(ActiveSlider::Sheen);

                        div()
                            .p(px(11.0))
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
                                            .gap(px(6.0))
                                            .child(vec_icon(IconName::Palette, 14.0, p.accent))
                                            .child(div().text_size(p.fs(12.2)).font_weight(FontWeight::SEMIBOLD).text_color(p.text).child(p.tr("Appearance & Themes"))),
                                    )
                                    .child(self.chip_btn("sync-theme-now", Some(IconName::RefreshCw), p.tr("Refresh"), true, false, cx.listener(|this, _, window, cx| {
                                        this.reload_theme_now(Some(window), cx);
                                        this.toast(ToastMessage::Ui(this.palette.tr("Refreshed themes").into()), true, false, cx);
                                    }))),
                            )
                            // Live Swatch Status Pill
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .px(px(9.0))
                                    .py(px(7.0))
                                    .rounded(px(10.0))
                                    .bg(p.input_bg)
                                    .border_1()
                                    .border_color(p.border)
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(8.0))
                                            .child(div().w(px(12.0)).h(px(12.0)).rounded(px(99.0)).bg(p.accent).border_1().border_color(p.border_strong))
                                            .child(div().text_size(p.fs(11.0)).font_weight(FontWeight::MEDIUM).text_color(p.text).child(sync_label)),
                                    )
                                    .when(p.rf_found && !p.rf_font.is_empty(), |el| {
                                        el.child(div().text_size(p.fs(9.8)).text_color(p.text_muted).child(p.rf_font.clone()))
                                    }),
                            )
                            .child(self.setting_toggle(
                                "set-rf-theme",
                                "Sync with RustyFiles",
                                Some(if p.rf_found {
                                    "Mirror RustyFiles mode, theme pack & accent"
                                } else {
                                    "RustyFiles not detected — using standalone themes"
                                }),
                                self.cfg.sync_rustyfiles_theme,
                                t_rf_theme,
                                cx.listener(|this, _, window, cx| {
                                    if !this.cfg.sync_rustyfiles_theme {
                                        // Snapshot standalone theme & mode BEFORE turning Sync ON so toggling back restores cleanly!
                                        this.cfg.pre_sync_theme_pick = this.cfg.rustyfiles_theme_pick.clone();
                                        this.cfg.pre_sync_theme_override = this.cfg.theme_override.clone();
                                        this.cfg.sync_rustyfiles_theme = true;
                                    } else {
                                        this.cfg.sync_rustyfiles_theme = false;
                                        if !this.cfg.pre_sync_theme_pick.is_empty() {
                                            this.cfg.rustyfiles_theme_pick = this.cfg.pre_sync_theme_pick.clone();
                                        }
                                        if !this.cfg.pre_sync_theme_override.is_empty() {
                                            this.cfg.theme_override = this.cfg.pre_sync_theme_override.clone();
                                        }
                                    }
                                    config::save(&this.cfg);
                                    let mi = if this.palette.is_oled || this.cfg.theme_override != "light" { 0 } else { 1 };
                                    this.rig.set_mode_idx(mi, this.motion_preset());
                                    this.reload_theme_now(Some(window), cx);
                                }),
                            ))
                            .when(p.rf_found, |el| {
                                el.child(self.setting_toggle(
                                    "set-rf-font",
                                    "Match RustyFiles UI font",
                                    Some("Use RustyFiles' configured font family"),
                                    self.cfg.sync_rustyfiles_font,
                                    t_rf_font,
                                    cx.listener(|this, _, window, cx| {
                                        this.cfg.sync_rustyfiles_font = !this.cfg.sync_rustyfiles_font;
                                        config::save(&this.cfg);
                                        this.reload_theme_now(Some(window), cx);
                                    }),
                                ))
                            })
                            .child(self.setting_toggle(
                                "set-notch-black",
                                "Pure black notch island",
                                Some("MacBook-style #000 pill, no edges, indicators only"),
                                self.cfg.pure_black_notch,
                                t_notch,
                                cx.listener(|this, _, _, cx| {
                                    this.cfg.pure_black_notch = !this.cfg.pure_black_notch;
                                    config::save(&this.cfg);
                                    let label = if this.cfg.pure_black_notch { "Pure black notch enabled" } else { "Themed island restored" };
                                    this.notify_toast(ToastKind::Info, this.palette.tr(label), this.palette.tr("Hover or collapse to see the edge pill."), false, cx);
                                    cx.notify();
                                }),
                            ))
                            // Universal Spring-Sliding SURFACE STYLE Control (disabled while following rustyfiles look.json)!
                            .when(show_manual_pickers, |el| {
                                el.child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(4.0))
                                        .pt(px(2.0))
                                        .child(div().text_size(p.fs(10.0)).font_weight(FontWeight::MEDIUM).text_color(p.text_muted).child(p.tr("SURFACE STYLE")))
                                        .child(
                                            div()
                                                .relative()
                                                .w(px(seg_w))
                                                .h(px(30.0))
                                                .rounded(px(10.0))
                                                .bg(p.input_bg)
                                                .border_1()
                                                .border_color(p.border)
                                                .flex()
                                                .items_center()
                                                .child(render_lens_pill(&p, surf_x.clamp(0.0, 4.0) * surf_slot_w, surf_slot_w, surf_vel))
                                                .children([
                                                    (0usize, "hyperglass", "HyperGlass"),
                                                    (1usize, "liquid", "Liquid"),
                                                    (2usize, "obsidian", "Obsidian"),
                                                    (3usize, "solid", "Solid"),
                                                    (4usize, "oled", "OLED"),
                                                ].into_iter().map(|(ix, val, lbl)| {
                                                    let active = cur_surface == val;
                                                    let prox = (1.0 - (surf_x - ix as f32).abs()).clamp(0.0, 1.0);
                                                    div()
                                                        .id(ElementId::Name(format!("surf-{val}").into()))
                                                        .w(px(surf_slot_w))
                                                        .h_full()
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .text_size(px(if is_liq { 9.3 + 0.65 * prox } else { 9.5 }))
                                                        .font_weight(if active { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM })
                                                        .text_color(if active { if is_liq { p.text } else { p.accent } } else { p.text_dim })
                                                        .cursor_pointer()
                                                        .hover(|s| if active { s } else { s.text_color(p.text) })
                                                        .on_click(cx.listener(move |this, _, window, cx| {
                                                            this.cfg.glass_style = val.into();
                                                            config::save(&this.cfg);
                                                            this.rig.set_surface_idx(ix, this.motion_preset());
                                                            if val == "oled" {
                                                                this.rig.set_mode_idx(0, this.motion_preset());
                                                            } else {
                                                                let mi = if this.cfg.theme_override != "light" { 0 } else { 1 };
                                                                this.rig.set_mode_idx(mi, this.motion_preset());
                                                            }
                                                            this.reload_theme_now(Some(window), cx);
                                                        }))
                                                        .child(p.tr(lbl))
                                                })),
                                        ),
                                )
                            })
                            .when(!show_manual_pickers, |el| {
                                el.child(
                                    div()
                                        .text_size(p.fs(9.8))
                                        .text_color(p.text_muted)
                                        .child(p.tr("Following rustyfiles look.json. Turn off Sync with RustyFiles to override locally.")),
                                )
                            })
                            // Liquid Glass / HyperGlass Magnifier Sliders (live opacity + watery refraction sheen!)
                            .when(show_manual_pickers && (cur_surface == "liquid" || cur_surface == "hyperglass"), |el| {
                                el.child(
                                    div()
                                        .p(px(9.0))
                                        .rounded(px(12.0))
                                        .bg(p.input_bg)
                                        .border_1()
                                        .border_color(p.liquid_lens_rim)
                                        .flex()
                                        .flex_col()
                                        .gap(px(9.0))
                                        // Glass Opacity Slider
                                        .child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .gap(px(5.0))
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .justify_between()
                                                        .text_size(p.fs(10.0))
                                                        .child(div().font_weight(FontWeight::MEDIUM).text_color(p.text_dim).child(p.tr("Glass Opacity")))
                                                        .child(div().font_weight(FontWeight::SEMIBOLD).text_color(p.accent).child(format!("{}%", (op_val * 100.0).round() as i32))),
                                                )
                                                .child(
                                                    div()
                                                        .id("slider-opacity")
                                                        .relative()
                                                        .w(px(slider_track_w))
                                                        .h(px(22.0))
                                                        .flex()
                                                        .items_center()
                                                        .cursor_pointer()
                                                        .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| {
                                                            this.active_slider = Some(ActiveSlider::Opacity);
                                                            this.anchor_slider_track(window);
                                                            let (cx_px, _) = platform::cursor_pos();
                                                            let (l, _, r, _) = platform::window_rect(this.hwnd);
                                                            this.update_slider_from_cursor(cx_px, l, r, this.scale, window, cx);
                                                        }))
                                                        .child(div().w_full().h(px(5.0)).rounded(px(99.0)).bg(rgba(0xFFFFFF22)))
                                                        .child(div().absolute().left_0().w(px((slider_track_w * op_frac).max(4.0))).h(px(5.0)).rounded(px(99.0)).bg(p.accent))
                                                        .child(render_crystal_thumb(&p, slider_track_w, op_frac, op_active)),
                                                ),
                                        )
                                        // Refraction Sheen Slider
                                        .child(
                                            div()
                                                .flex()
                                                .flex_col()
                                                .gap(px(5.0))
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .justify_between()
                                                        .text_size(p.fs(10.0))
                                                        .child(div().font_weight(FontWeight::MEDIUM).text_color(p.text_dim).child(p.tr("Refraction Sheen")))
                                                        .child(div().font_weight(FontWeight::SEMIBOLD).text_color(p.accent).child(format!("{}%", (sh_val * 100.0).round() as i32))),
                                                )
                                                .child(
                                                    div()
                                                        .id("slider-sheen")
                                                        .relative()
                                                        .w(px(slider_track_w))
                                                        .h(px(22.0))
                                                        .flex()
                                                        .items_center()
                                                        .cursor_pointer()
                                                        .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| {
                                                            this.active_slider = Some(ActiveSlider::Sheen);
                                                            this.anchor_slider_track(window);
                                                            let (cx_px, _) = platform::cursor_pos();
                                                            let (l, _, r, _) = platform::window_rect(this.hwnd);
                                                            this.update_slider_from_cursor(cx_px, l, r, this.scale, window, cx);
                                                        }))
                                                        .child(div().w_full().h(px(5.0)).rounded(px(99.0)).bg(rgba(0xFFFFFF22)))
                                                        .child(div().absolute().left_0().w(px((slider_track_w * sh_frac).max(4.0))).h(px(5.0)).rounded(px(99.0)).bg(p.accent))
                                                        .child(render_crystal_thumb(&p, slider_track_w, sh_frac, sh_active)),
                                                ),
                                        ),
                                )
                            })
                            // Universal Spring-Sliding MODE Control (OLED grays out Light!)
                            .when(show_manual_pickers, |el| {
                                let oled_lock = p.is_oled;
                                let pill_pos = if oled_lock { 0.0 } else { mode_x.clamp(0.0, 1.0) };
                                el.child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(4.0))
                                        .child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .child(div().text_size(p.fs(10.0)).font_weight(FontWeight::MEDIUM).text_color(p.text_muted).child(p.tr("MODE")))
                                                .when(oled_lock, |row| {
                                                    row.child(div().text_size(p.fs(9.6)).text_color(p.text_muted).child(p.tr("Dark only in OLED")))
                                                }),
                                        )
                                        .child(
                                            div()
                                                .relative()
                                                .w(px(seg_w))
                                                .h(px(30.0))
                                                .rounded(px(10.0))
                                                .bg(p.input_bg)
                                                .border_1()
                                                .border_color(p.border)
                                                .flex()
                                                .items_center()
                                                .child(render_lens_pill(&p, pill_pos * mode_slot_w, mode_slot_w, mode_vel))
                                                .children([
                                                    (0usize, "dark", "Dark", IconName::Moon),
                                                    (1usize, "light", "Light", IconName::Sun),
                                                ].into_iter().map(|(ix, val, lbl, ic)| {
                                                    let disabled = oled_lock && val == "light";
                                                    let active = (val == "dark") == dark_active && !disabled;
                                                    div()
                                                        .id(ElementId::Name(format!("mode-{val}").into()))
                                                        .w(px(mode_slot_w))
                                                        .h_full()
                                                        .opacity(if disabled { 0.30 } else { 1.0 })
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .gap(px(4.5))
                                                        .text_size(p.fs(11.0))
                                                        .font_weight(if active { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM })
                                                        .text_color(if active { if is_liq { p.text } else { p.accent } } else { p.text_dim })
                                                        .when(!disabled, |d| d.cursor_pointer().hover(|s| if active { s } else { s.text_color(p.text) }))
                                                        .when(disabled, |d| d.cursor_default())
                                                        .on_click(cx.listener(move |this, _, window, cx| {
                                                            if disabled {
                                                                this.notify_toast(ToastKind::Info, this.palette.tr("OLED is dark-only"), this.palette.tr("Switch to HyperGlass, Liquid, Obsidian, or Solid for Light mode."), false, cx);
                                                                return;
                                                            }
                                                            this.cfg.theme_override = val.into();
                                                            this.cfg.pre_sync_theme_override = val.into();
                                                            config::save(&this.cfg);
                                                            this.rig.set_mode_idx(ix, this.motion_preset());
                                                            this.reload_theme_now(Some(window), cx);
                                                        }))
                                                        .child(vec_icon(ic, 11.5, if active { if is_liq { p.text } else { p.accent } } else { p.text_dim }))
                                                        .child(p.tr(lbl))
                                                })),
                                        ),
                                )
                            })
                            // Themes Picker + Standalone Custom Theme Studio
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(6.0))
                                    .pt(px(4.0))
                                    .border_t_1()
                                    .border_color(p.border)
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .child(div().text_size(p.fs(10.0)).font_weight(FontWeight::MEDIUM).text_color(p.text_muted).child(p.tr("THEMES")))
                                            .child(
                                                div()
                                                    .flex()
                                                    .gap(px(4.0))
                                                    .child(self.chip_btn("toggle-theme-studio", Some(if self.theme_creator_open { IconName::X } else { IconName::Plus }), if self.theme_creator_open { p.tr("Close") } else { p.tr("New") }, true, false, cx.listener(|this, _, _, cx| {
                                                        this.theme_creator_open = !this.theme_creator_open;
                                                        let tgt = if this.theme_creator_open { 1.0 } else { 0.0 };
                                                        this.theme_studio_t.set_target(tgt, this.rig.now(), this.motion_preset() != MotionPreset::Reduced);
                                                        cx.notify();
                                                    })))
                                                    .child(self.chip_btn("open-themes-dir", Some(IconName::FolderOpen), p.tr("Folder"), false, false, cx.listener(|_, _, _, _| {
                                                        let dir = theme::ensure_themes_dir();
                                                        platform::open_folder(&dir.to_string_lossy());
                                                    }))),
                                            ),
                                    )
                                    // Upgraded 6-Token Custom Theme Studio with Built-in Visual HSV Color Picker!
                                    .when(studio_t > 0.02, |el| {
                                        let draft = self.theme_draft;
                                        let tok_idx = self.active_color_token.min(5);
                                        let cur_rgb = draft.token(tok_idx);
                                        let (ph, ps, pv) = (self.picker_h, self.picker_s, self.picker_v);
                                        let bar_w = seg_w - 22.0;
                                        let hue_segs = 24usize;
                                        let sv_segs = 14usize;
                                        let quick_swatches = [
                                            0xFACC15u32, 0x00B7C3, 0x7C8CFF, 0x10B981, 0xF43F5E,
                                            0xA855F7, 0xFB923C, 0x050507, 0x0F172A, 0xF4F6FA,
                                        ];
                                        let tok_labels = [
                                            (0usize, "Accent"),
                                            (1usize, "Window"),
                                            (2usize, "Card"),
                                            (3usize, "Input"),
                                            (4usize, "Text"),
                                            (5usize, "Border"),
                                        ];

                                        el.child(
                                            div()
                                                .w_full()
                                                .max_h(px(540.0 * studio_t))
                                                .opacity(studio_t)
                                                .overflow_hidden()
                                                .child(
                                                    div()
                                                        .p(px(10.0))
                                                        .rounded(px(12.0))
                                                        .bg(p.input_bg)
                                                        .border_1()
                                                        .border_color(p.accent_border)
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
                                                                .gap(px(6.0))
                                                                .child(vec_icon(IconName::Paintbrush, 12.5, p.accent))
                                                                .child(div().text_size(p.fs(11.3)).font_weight(FontWeight::SEMIBOLD).text_color(p.text).child(p.tr("Custom Theme Studio"))),
                                                        )
                                                        .child(self.chip_btn("harm-theme", Some(IconName::WandSparkles), p.tr("Harmonize"), false, false, cx.listener(|this, _, _, cx| {
                                                            this.theme_draft = CustomThemeDraft::harmonize(this.theme_draft.accent, this.theme_draft.window_bg);
                                                            let (h, s, v) = theme::rgb_to_hsv(this.theme_draft.token(this.active_color_token));
                                                            this.picker_h = h; this.picker_s = s; this.picker_v = v;
                                                            cx.notify();
                                                        }))),
                                                )
                                                .child(div().rounded(px(8.0)).border_1().border_color(p.border).bg(p.surface).child(Input::new(&self.theme_name_input).appearance(false)))
                                                // 6 Token selector chips
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_wrap()
                                                        .gap(px(4.0))
                                                        .children(tok_labels.into_iter().map(|(ti, lbl)| {
                                                            let active = tok_idx == ti;
                                                            let col = draft.token(ti);
                                                            div()
                                                                .id(ElementId::Name(format!("tk-{ti}").into()))
                                                                .px(px(7.0))
                                                                .py(px(3.5))
                                                                .rounded(px(7.5))
                                                                .bg(if active { p.accent_soft } else { p.surface })
                                                                .border_1()
                                                                .border_color(if active { p.accent } else { p.border })
                                                                .flex()
                                                                .items_center()
                                                                .gap(px(5.0))
                                                                .cursor_pointer()
                                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                                    this.active_color_token = ti;
                                                                    let (h, s, v) = theme::rgb_to_hsv(this.theme_draft.token(ti));
                                                                    this.picker_h = h; this.picker_s = s; this.picker_v = v;
                                                                    cx.notify();
                                                                }))
                                                                .child(div().w(px(10.0)).h(px(10.0)).rounded(px(99.0)).bg(rgb(col)).border_1().border_color(p.border_strong))
                                                                .child(div().text_size(p.fs(10.0)).font_weight(if active { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM }).text_color(if active { p.text } else { p.text_dim }).child(p.tr(lbl)))
                                                        })),
                                                )
                                                // Visual HSV Color Picker
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_col()
                                                        .gap(px(6.0))
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .items_center()
                                                                .justify_between()
                                                                .text_size(p.fs(9.8))
                                                                .child(div().text_color(p.text_muted).child(p.tr("VISUAL COLOR PICKER")))
                                                                .child(
                                                                    div()
                                                                        .px(px(6.0))
                                                                        .py(px(1.5))
                                                                        .rounded(px(5.0))
                                                                        .bg(p.surface)
                                                                        .border_1()
                                                                        .border_color(p.border)
                                                                        .flex()
                                                                        .items_center()
                                                                        .gap(px(4.5))
                                                                        .child(div().w(px(9.0)).h(px(9.0)).rounded(px(99.0)).bg(rgb(cur_rgb)))
                                                                        .child(div().font_weight(FontWeight::SEMIBOLD).text_color(p.text).child(format!("#{cur_rgb:06X}"))),
                                                                ),
                                                        )
                                                        // Hue rainbow slider
                                                        .child(
                                                            div()
                                                                .id("hsv-hue")
                                                                .relative()
                                                                .w(px(bar_w))
                                                                .h(px(18.0))
                                                                .flex()
                                                                .items_center()
                                                                .cursor_pointer()
                                                                .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| {
                                                                    this.active_slider = Some(ActiveSlider::ColorHue);
                                                                    let (cx_px, _) = platform::cursor_pos();
                                                                    let (l, _, r, _) = platform::window_rect(this.hwnd);
                                                                    this.update_slider_from_cursor(cx_px, l, r, this.scale, window, cx);
                                                                }))
                                                                .child(
                                                                    div()
                                                                        .w_full()
                                                                        .h(px(10.0))
                                                                        .rounded(px(99.0))
                                                                        .overflow_hidden()
                                                                        .flex()
                                                                        .children((0..hue_segs).map(|hi| {
                                                                            let c = theme::hsv_to_rgb(hi as f32 * (360.0 / hue_segs as f32), 0.92, 0.98);
                                                                            div().flex_1().h_full().bg(rgb(c))
                                                                        })),
                                                                )
                                                                .child(render_crystal_thumb(&p, bar_w, (ph / 359.0).clamp(0.0, 1.0), self.active_slider == Some(ActiveSlider::ColorHue))),
                                                        )
                                                        // Saturation slider
                                                        .child(
                                                            div()
                                                                .id("hsv-sat")
                                                                .relative()
                                                                .w(px(bar_w))
                                                                .h(px(18.0))
                                                                .flex()
                                                                .items_center()
                                                                .cursor_pointer()
                                                                .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| {
                                                                    this.active_slider = Some(ActiveSlider::ColorSat);
                                                                    let (cx_px, _) = platform::cursor_pos();
                                                                    let (l, _, r, _) = platform::window_rect(this.hwnd);
                                                                    this.update_slider_from_cursor(cx_px, l, r, this.scale, window, cx);
                                                                }))
                                                                .child(
                                                                    div()
                                                                        .w_full()
                                                                        .h(px(10.0))
                                                                        .rounded(px(99.0))
                                                                        .overflow_hidden()
                                                                        .flex()
                                                                        .children((0..sv_segs).map(|si| {
                                                                            let c = theme::hsv_to_rgb(ph, si as f32 / (sv_segs - 1) as f32, pv.max(0.2));
                                                                            div().flex_1().h_full().bg(rgb(c))
                                                                        })),
                                                                )
                                                                .child(render_crystal_thumb(&p, bar_w, ps.clamp(0.0, 1.0), self.active_slider == Some(ActiveSlider::ColorSat))),
                                                        )
                                                        // Brightness slider
                                                        .child(
                                                            div()
                                                                .id("hsv-val")
                                                                .relative()
                                                                .w(px(bar_w))
                                                                .h(px(18.0))
                                                                .flex()
                                                                .items_center()
                                                                .cursor_pointer()
                                                                .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| {
                                                                    this.active_slider = Some(ActiveSlider::ColorVal);
                                                                    let (cx_px, _) = platform::cursor_pos();
                                                                    let (l, _, r, _) = platform::window_rect(this.hwnd);
                                                                    this.update_slider_from_cursor(cx_px, l, r, this.scale, window, cx);
                                                                }))
                                                                .child(
                                                                    div()
                                                                        .w_full()
                                                                        .h(px(10.0))
                                                                        .rounded(px(99.0))
                                                                        .overflow_hidden()
                                                                        .flex()
                                                                        .children((0..sv_segs).map(|vi| {
                                                                            let c = theme::hsv_to_rgb(ph, ps, vi as f32 / (sv_segs - 1) as f32);
                                                                            div().flex_1().h_full().bg(rgb(c))
                                                                        })),
                                                                )
                                                                .child(render_crystal_thumb(&p, bar_w, pv.clamp(0.0, 1.0), self.active_slider == Some(ActiveSlider::ColorVal))),
                                                        )
                                                        // Quick palette swatches
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .items_center()
                                                                .justify_between()
                                                                .gap(px(4.0))
                                                                .children(quick_swatches.into_iter().enumerate().map(|(qi, c)| {
                                                                    div()
                                                                        .id(ElementId::Name(format!("qs-{qi}").into()))
                                                                        .w(px(18.0))
                                                                        .h(px(18.0))
                                                                        .rounded(px(99.0))
                                                                        .bg(rgb(c))
                                                                        .border_1()
                                                                        .border_color(if c == cur_rgb { Hsla::from(rgb(0xFFFFFF)) } else { p.border_strong })
                                                                        .cursor_pointer()
                                                                        .on_click(cx.listener(move |this, _, _, cx| {
                                                                            this.theme_draft.set_token(this.active_color_token, c);
                                                                            let (h, s, v) = theme::rgb_to_hsv(c);
                                                                            this.picker_h = h; this.picker_s = s; this.picker_v = v;
                                                                            cx.notify();
                                                                        }))
                                                                })),
                                                        ),
                                                )
                                                // Live Mini Island Preview using ALL 6 tokens!
                                                .child(
                                                    div()
                                                        .p(px(8.0))
                                                        .rounded(px(10.0))
                                                        .bg(rgb(draft.window_bg))
                                                        .border_1()
                                                        .border_color(rgb(draft.border))
                                                        .flex()
                                                        .flex_col()
                                                        .gap(px(6.0))
                                                        .child(
                                                            div()
                                                                .p(px(7.0))
                                                                .rounded(px(8.0))
                                                                .bg(rgb(draft.card_bg))
                                                                .border_1()
                                                                .border_color(rgb(draft.border))
                                                                .flex()
                                                                .items_center()
                                                                .justify_between()
                                                                .child(
                                                                    div()
                                                                        .flex()
                                                                        .items_center()
                                                                        .gap(px(6.0))
                                                                        .child(div().w(px(9.0)).h(px(9.0)).rounded(px(99.0)).bg(rgb(draft.accent)))
                                                                        .child(div().text_size(p.fs(10.4)).font_weight(FontWeight::SEMIBOLD).text_color(rgb(draft.text)).child(p.tr("Live 6-Token Preview"))),
                                                                )
                                                                .child(
                                                                    div()
                                                                        .px(px(7.0))
                                                                        .py(px(2.5))
                                                                        .rounded(px(6.0))
                                                                        .bg(rgb(draft.accent))
                                                                        .text_size(p.fs(9.5))
                                                                        .font_weight(FontWeight::BOLD)
                                                                        .text_color(if (((draft.accent >> 16) & 0xFF) as f32 * 0.299 + ((draft.accent >> 8) & 0xFF) as f32 * 0.587 + (draft.accent & 0xFF) as f32 * 0.114) > 138.0 { rgb(0x09090B) } else { rgb(0xFFFFFF) })
                                                                        .child(p.tr("Commit")),
                                                                ),
                                                        )
                                                        .child(
                                                            div()
                                                                .flex()
                                                                .items_center()
                                                                .justify_between()
                                                                .gap(px(6.0))
                                                                .child(div().flex_1().px(px(7.0)).py(px(4.5)).rounded(px(6.0)).bg(rgb(draft.input_bg)).border_1().border_color(rgb(draft.border)).text_size(p.fs(9.8)).text_color(rgb(draft.text)).child(p.tr("Input field")))
                                                                .child(self.primary_btn("save-custom-theme", Some(IconName::Check), p.tr("Save & Apply"), cx.listener(|this, _, window, cx| {
                                                                    let nm = this.theme_name_input.read(cx).value().to_string();
                                                                    match theme::save_custom_theme_full(&nm, &this.theme_draft) {
                                                                        Ok(id) => {
                                                                            this.cfg.sync_rustyfiles_theme = false;
                                                                            this.cfg.rustyfiles_theme_pick = id.clone();
                                                                            this.cfg.pre_sync_theme_pick = id;
                                                                            config::save(&this.cfg);
                                                                            this.theme_creator_open = false;
                                                                            this.theme_studio_t.set_target(0.0, this.rig.now(), this.motion_preset() != MotionPreset::Reduced);
                                                                            this.theme_name_input.update(cx, |inp, cx| inp.set_value("", window, cx));
                                                                            this.reload_theme_now(Some(window), cx);
                                                                            this.notify_toast(ToastKind::Success, this.palette.tr("Custom theme saved!"), this.palette.tr(r"6-token theme saved to %APPDATA%\hypergit\themes"), false, cx);
                                                                        }
                                                                        Err(e) => this.toast(ToastMessage::Diagnostic(e), false, false, cx),
                                                                    }
                                                                }))),
                                                        ),
                                                ),
                                                ),
                                        )
                                    })
                                    .child(
                                        div()
                                            .flex()
                                            .flex_wrap()
                                            .gap(px(4.5))
                                            .children(builtin_list.into_iter().enumerate().map(|(i, th)| render_swatch_chip(self, format!("bi-th-{i}"), th, false, cx))),
                                    )
                                    .when(!custom_list.is_empty(), |el| {
                                        el.child(div().text_size(p.fs(9.4)).text_color(p.text_muted).child(p.tr("CUSTOM")))
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_wrap()
                                                    .gap(px(4.5))
                                                    .children(custom_list.into_iter().enumerate().map(|(i, th)| render_swatch_chip(self, format!("cu-th-{i}"), th, true, cx))),
                                            )
                                    })
                                    .when(!rf_list.is_empty(), |el| {
                                        el.child(div().text_size(p.fs(9.4)).text_color(p.text_muted).child(p.tr("RUSTYFILES PACKS")))
                                            .child(
                                                div()
                                                    .flex()
                                                    .flex_wrap()
                                                    .gap(px(4.5))
                                                    .children(rf_list.into_iter().enumerate().map(|(i, th)| render_swatch_chip(self, format!("rf-th-{i}"), th, false, cx))),
                                            )
                                    }),
                            )
                    }))
                    // ---- DISPLAY, SCALING & TYPOGRAPHY (Font Size, Panel Width/Height, Custom Font Picker) ----
                    .when(cur_cat == SettingsCategory::Appearance, |col| col.child({
                        let fs_val = self.cfg.font_scale.clamp(0.80, 1.50);
                        let fs_frac = ((fs_val - 0.80) / (1.50 - 0.80)).clamp(0.0, 1.0);
                        let pw_val = self.cfg.panel_width_px.clamp(360.0, 660.0);
                        let pw_frac = ((pw_val - 360.0) / (660.0 - 360.0)).clamp(0.0, 1.0);
                        let ph_val = self.cfg.panel_height_px.clamp(520.0, 1080.0);
                        let ph_frac = ((ph_val - 520.0) / (1080.0 - 520.0)).clamp(0.0, 1.0);
                        let sl_track_w = (seg_w - 20.0).max(160.0);
                        let active_font_label = if self.cfg.sync_rustyfiles_font && !p.rf_font.is_empty() {
                            format!("RustyFiles · {}", p.rf_font)
                        } else if !self.cfg.custom_font.trim().is_empty() {
                            format!("Custom · {}", self.cfg.custom_font.trim())
                        } else {
                            "System Default".to_string()
                        };
                        let fq = self.font_search_input.read(cx).value().trim().to_ascii_lowercase();
                        let font_open = self.font_picker_open;
                        let q_fonts = self.quick_fonts.clone();
                        let filtered_fonts: Vec<String> = if font_t > 0.02 {
                            self.installed_fonts
                                .iter()
                                .filter(|f| fq.is_empty() || f.to_ascii_lowercase().contains(&fq))
                                .take(80)
                                .cloned()
                                .collect()
                        } else {
                            Vec::new()
                        };
                        div()
                            .p(px(11.0))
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
                                            .gap(px(6.0))
                                            .child(vec_icon(IconName::Type, 13.5, p.accent))
                                            .child(div().text_size(p.fs(12.0)).font_weight(FontWeight::SEMIBOLD).text_color(p.text).child(p.tr("Display & Typography"))),
                                    )
                                    .child(self.chip_btn("disp-reset", Some(IconName::RefreshCw), p.tr("Reset"), false, false, cx.listener(|this, _, window, cx| {
                                        this.cfg.font_scale = 1.0;
                                        this.cfg.panel_width_px = 414.0;
                                        this.cfg.panel_height_px = 778.0;
                                        this.cfg.custom_font.clear();
                                        config::save(&this.cfg);
                                        this.clear_expanded_clip_for_resize();
                                        this.rig.set_panel_size(414.0, 778.0, this.motion_preset());
                                        this.reload_theme_now(Some(window), cx);
                                    }))),
                            )
                            // Font Size slider + presets
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(4.0))
                                    .child(
                                        div().flex().items_center().justify_between()
                                            .child(div().text_size(p.fs(10.0)).font_weight(FontWeight::MEDIUM).text_color(p.text_muted).child(p.tr("FONT SIZE")))
                                            .child(div().text_size(p.fs(10.2)).font_weight(FontWeight::SEMIBOLD).text_color(p.accent).child(format!("{}%", (fs_val * 100.0).round() as i32))),
                                    )
                                    .child(
                                        div()
                                            .w(px(seg_w))
                                            .px(px(10.0))
                                            .child(
                                                div()
                                                    .id("sl-font-scale")
                                                    .relative()
                                                    .w(px(sl_track_w))
                                                    .h(px(22.0))
                                                    .flex()
                                                    .items_center()
                                                    .cursor_pointer()
                                                    .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| {
                                                        this.active_slider = Some(ActiveSlider::FontScale);
                                                        this.anchor_slider_track(window);
                                                        let (cx_px, _) = platform::cursor_pos();
                                                        let (wl, _, wr, _) = platform::window_rect(this.hwnd);
                                                        this.update_slider_from_cursor(cx_px, wl, wr, this.scale, window, cx);
                                                    }))
                                                    .child(div().w_full().h(px(5.0)).rounded(px(99.0)).bg(rgba(0xFFFFFF22)))
                                                    .child(div().absolute().left_0().w(px((sl_track_w * fs_frac).max(4.0))).h(px(5.0)).rounded(px(99.0)).bg(p.accent))
                                                    .child(render_crystal_thumb(&p, sl_track_w, fs_frac, self.active_slider == Some(ActiveSlider::FontScale))),
                                            ),
                                    )
                                    .child(
                                        div().flex().flex_wrap().gap(px(4.0)).children([(0.90f32, "90%"), (1.00, "100%"), (1.15, "115%"), (1.30, "130%"), (1.50, "150%")].into_iter().map(|(val, lbl)| {
                                            self.chip_btn(format!("fs-{lbl}"), None, lbl, (fs_val - val).abs() < 0.02, false, cx.listener(move |this, _, window, cx| {
                                                this.cfg.font_scale = val;
                                                config::save(&this.cfg);
                                                this.reload_theme_now(Some(window), cx);
                                            }))
                                        })),
                                    ),
                            )
                            // Panel Width slider + presets
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(4.0))
                                    .child(
                                        div().flex().items_center().justify_between()
                                            .child(div().text_size(p.fs(10.0)).font_weight(FontWeight::MEDIUM).text_color(p.text_muted).child(p.tr("PANEL WIDTH")))
                                            .child(div().text_size(p.fs(10.2)).font_weight(FontWeight::SEMIBOLD).text_color(p.accent).child(format!("{} px", pw_val.round() as i32))),
                                    )
                                    .child(
                                        div()
                                            .w(px(seg_w))
                                            .px(px(10.0))
                                            .child(
                                                div()
                                                    .id("sl-panel-w")
                                                    .relative()
                                                    .w(px(sl_track_w))
                                                    .h(px(22.0))
                                                    .flex()
                                                    .items_center()
                                                    .cursor_pointer()
                                                    .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| {
                                                        this.active_slider = Some(ActiveSlider::PanelWidth);
                                                        this.anchor_slider_track(window);
                                                        this.clear_expanded_clip_for_resize();
                                                        let (cx_px, _) = platform::cursor_pos();
                                                        let (wl, _, wr, _) = platform::window_rect(this.hwnd);
                                                        this.update_slider_from_cursor(cx_px, wl, wr, this.scale, window, cx);
                                                    }))
                                                    .child(div().w_full().h(px(5.0)).rounded(px(99.0)).bg(rgba(0xFFFFFF22)))
                                                    .child(div().absolute().left_0().w(px((sl_track_w * pw_frac).max(4.0))).h(px(5.0)).rounded(px(99.0)).bg(p.accent))
                                                    .child(render_crystal_thumb(&p, sl_track_w, pw_frac, self.active_slider == Some(ActiveSlider::PanelWidth))),
                                            ),
                                    )
                                    .child(
                                        div().flex().flex_wrap().gap(px(4.0)).children([(380.0f32, "Compact"), (414.0, "Default"), (490.0, "Wide"), (580.0, "XL")].into_iter().map(|(val, lbl)| {
                                            self.chip_btn(format!("pw-{lbl}"), None, p.tr(lbl), (pw_val - val).abs() < 8.0, false, cx.listener(move |this, _, _, cx| {
                                                this.cfg.panel_width_px = val;
                                                config::save(&this.cfg);
                                                this.clear_expanded_clip_for_resize();
                                                this.rig.set_panel_size(val, this.cfg.panel_height_px, this.motion_preset());
                                                cx.notify();
                                            }))
                                        })),
                                    ),
                            )
                            // Panel Height slider + presets
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(4.0))
                                    .child(
                                        div().flex().items_center().justify_between()
                                            .child(div().text_size(p.fs(10.0)).font_weight(FontWeight::MEDIUM).text_color(p.text_muted).child(p.tr("PANEL HEIGHT")))
                                            .child(div().text_size(p.fs(10.2)).font_weight(FontWeight::SEMIBOLD).text_color(p.accent).child(format!("{} px", ph_val.round() as i32))),
                                    )
                                    .child(
                                        div()
                                            .w(px(seg_w))
                                            .px(px(10.0))
                                            .child(
                                                div()
                                                    .id("sl-panel-h")
                                                    .relative()
                                                    .w(px(sl_track_w))
                                                    .h(px(22.0))
                                                    .flex()
                                                    .items_center()
                                                    .cursor_pointer()
                                                    .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| {
                                                        this.active_slider = Some(ActiveSlider::PanelHeight);
                                                        this.anchor_slider_track(window);
                                                        this.clear_expanded_clip_for_resize();
                                                        let (cx_px, _) = platform::cursor_pos();
                                                        let (wl, _, wr, _) = platform::window_rect(this.hwnd);
                                                        this.update_slider_from_cursor(cx_px, wl, wr, this.scale, window, cx);
                                                    }))
                                                    .child(div().w_full().h(px(5.0)).rounded(px(99.0)).bg(rgba(0xFFFFFF22)))
                                                    .child(div().absolute().left_0().w(px((sl_track_w * ph_frac).max(4.0))).h(px(5.0)).rounded(px(99.0)).bg(p.accent))
                                                    .child(render_crystal_thumb(&p, sl_track_w, ph_frac, self.active_slider == Some(ActiveSlider::PanelHeight))),
                                            ),
                                    )
                                    .child(
                                        div().flex().flex_wrap().gap(px(4.0)).children([(620.0f32, "Short"), (778.0, "Default"), (920.0, "Tall")].into_iter().map(|(val, lbl)| {
                                            self.chip_btn(format!("ph-{lbl}"), None, p.tr(lbl), (ph_val - val).abs() < 12.0, false, cx.listener(move |this, _, _, cx| {
                                                this.cfg.panel_height_px = val;
                                                config::save(&this.cfg);
                                                this.clear_expanded_clip_for_resize();
                                                this.rig.set_panel_size(this.cfg.panel_width_px, val, this.motion_preset());
                                                cx.notify();
                                            }))
                                        })),
                                    ),
                            )
                            // Font Family selector (works with OR without RustyFiles!)
                            .child(
                                div()
                                    .w_full()
                                    .min_w_0()
                                    .pt(px(5.0))
                                    .border_t_1()
                                    .border_color(p.border)
                                    .flex()
                                    .flex_col()
                                    .gap(px(6.0))
                                    .child(
                                        div()
                                            .w_full()
                                            .min_w_0()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .gap(px(6.0))
                                            .child(
                                                div().flex().flex_col().min_w_0().flex_1().overflow_hidden()
                                                    .child(div().text_size(p.fs(10.0)).font_weight(FontWeight::MEDIUM).text_color(p.text_muted).child(p.tr("FONT FAMILY")))
                                                    .child(div().text_size(p.fs(10.8)).font_weight(FontWeight::MEDIUM).text_color(p.text).truncate().child(active_font_label)),
                                            )
                                            .child(self.chip_btn("font-picker-tg", Some(IconName::Type), if font_open { p.tr("Close") } else { p.tr("Choose Font") }, font_open, false, cx.listener(|this, _, _, cx| {
                                                this.font_picker_open = !this.font_picker_open;
                                                let tgt = if this.font_picker_open { 1.0 } else { 0.0 };
                                                this.font_picker_t.set_target(tgt, this.rig.now(), this.motion_preset() != MotionPreset::Reduced);
                                                cx.notify();
                                            }))),
                                    )
                                    .when(font_t > 0.02, |el| {
                                        el.child(
                                            div()
                                                .w_full()
                                                .max_h(px(290.0 * font_t))
                                                .opacity(font_t)
                                                .overflow_hidden()
                                                .child(
                                                    div()
                                                        .p(px(8.0))
                                                        .rounded(px(10.0))
                                                        .bg(p.input_bg)
                                                        .border_1()
                                                        .border_color(p.border)
                                                        .flex()
                                                        .flex_col()
                                                        .gap(px(6.0))
                                                .child(
                                                    div().h(px(28.0)).px(px(8.0)).rounded(px(7.5)).bg(p.surface).border_1().border_color(p.border)
                                                        .flex().items_center()
                                                        .child(div().flex_1().min_w_0().child(Input::new(&self.font_search_input).appearance(false))),
                                                )
                                                .child(
                                                    div().flex().flex_wrap().gap(px(4.0))
                                                        .child(self.chip_btn("fnt-sys", None, p.tr("System Default"), !self.cfg.sync_rustyfiles_font && self.cfg.custom_font.is_empty(), false, cx.listener(|this, _, window, cx| {
                                                            this.cfg.sync_rustyfiles_font = false;
                                                            this.cfg.custom_font.clear();
                                                            config::save(&this.cfg);
                                                            this.reload_theme_now(Some(window), cx);
                                                        })))
                                                        .children(q_fonts.into_iter().enumerate().map(|(i, fnm)| {
                                                            let active = !self.cfg.sync_rustyfiles_font && self.cfg.custom_font.eq_ignore_ascii_case(&fnm);
                                                            let f_set = fnm.clone();
                                                            self.chip_btn(format!("fnt-q-{i}"), None, fnm, active, false, cx.listener(move |this, _, window, cx| {
                                                                this.cfg.sync_rustyfiles_font = false;
                                                                this.cfg.custom_font = f_set.clone();
                                                                config::save(&this.cfg);
                                                                this.reload_theme_now(Some(window), cx);
                                                            }))
                                                        })),
                                                )
                                                .child(
                                                    div()
                                                        .id("font-list-scroll")
                                                        .h(px(164.0))
                                                        .overflow_y_scroll()
                                                        .track_scroll(&self.font_list_scroll)
                                                        .occlude()
                                                        .flex()
                                                        .flex_col()
                                                        .gap(px(2.0))
                                                        .children(filtered_fonts.into_iter().enumerate().map(|(i, fnm)| {
                                                            let active = !self.cfg.sync_rustyfiles_font && self.cfg.custom_font.eq_ignore_ascii_case(&fnm);
                                                            let f_pick = fnm.clone();
                                                            let hov = p.surface_hover;
                                                            div()
                                                                .id(ElementId::Name(format!("fnt-row-{i}").into()))
                                                                .px(px(8.0))
                                                                .py(px(4.5))
                                                                .rounded(px(7.0))
                                                                .bg(if active { p.accent_soft } else { rgba(0).into() })
                                                                .flex()
                                                                .items_center()
                                                                .justify_between()
                                                                .cursor_pointer()
                                                                .hover(move |s| if active { s } else { s.bg(hov) })
                                                                .on_click(cx.listener(move |this, _, window, cx| {
                                                                    this.cfg.sync_rustyfiles_font = false;
                                                                    this.cfg.custom_font = f_pick.clone();
                                                                    config::save(&this.cfg);
                                                                    this.reload_theme_now(Some(window), cx);
                                                                }))
                                                                .child(div().text_size(p.fs(11.0)).font_family(fnm.clone()).text_color(if active { p.accent } else { p.text }).truncate().child(fnm))
                                                                .when(active, |r| r.child(vec_icon(IconName::Check, 12.0, p.accent)))
                                                        })),
                                                ),
                                                ),
                                        )
                                    }),
                            )
                    }))
                    // ---- MOTION & FEEL (Universal Spring-Sliding!) ----
                    .when(cur_cat == SettingsCategory::Behavior, |col| col.child({
                        let mot_slot_w = (seg_w - 2.0) / 3.0;
                        div()
                            .p(px(11.0))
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
                                    .gap(px(6.0))
                                    .child(vec_icon(IconName::Sparkles, 13.5, p.accent))
                                    .child(div().text_size(p.fs(12.0)).font_weight(FontWeight::SEMIBOLD).text_color(p.text).child(p.tr("Animation Feel"))),
                            )
                            .child(
                                div()
                                    .relative()
                                    .w(px(seg_w))
                                    .h(px(30.0))
                                    .rounded(px(10.0))
                                    .bg(p.input_bg)
                                    .border_1()
                                    .border_color(p.border)
                                    .flex()
                                    .items_center()
                                    .child(render_lens_pill(&p, mot_x.clamp(0.0, 2.0) * mot_slot_w, mot_slot_w, mot_vel))
                                    .children([
                                        (0usize, "dynamic", "Dynamic Island"),
                                        (1usize, "snappy", "Snappy"),
                                        (2usize, "reduced", "Reduced"),
                                    ].into_iter().map(|(ix, val, lbl)| {
                                        let active = self.cfg.motion_preset == val;
                                        div()
                                            .id(ElementId::Name(format!("mot-{val}").into()))
                                            .w(px(mot_slot_w))
                                            .h_full()
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .text_size(p.fs(10.8))
                                            .font_weight(if active { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM })
                                            .text_color(if active { if is_liq { p.text } else { p.accent } } else { p.text_dim })
                                            .cursor_pointer()
                                            .hover(|s| if active { s } else { s.text_color(p.text) })
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.cfg.motion_preset = val.into();
                                                config::save(&this.cfg);
                                                this.rig.set_motion_idx(ix, this.motion_preset());
                                                this.toast(ToastMessage::Ui(this.palette.tr_format("Motion set to {}", &[this.palette.tr(lbl)]).into()), true, false, cx);
                                                cx.notify();
                                            }))
                                            .child(p.tr(lbl))
                                    })),
                            )
                    }))
                    // ---- LANGUAGE SLIDEDOWN PICKER (11 locales, Auto/RustyFiles override) ----
                    .when(cur_cat == SettingsCategory::Behavior, |col| col.child({
                        let lang_t = self.lang_picker_t.sample(now).clamp(0.0, 1.0);
                        let cur_opt = self.cfg.language_override.clone();
                        let cur_lbl = crate::i18n::option_label(&cur_opt);
                        let hov_lang = p.surface_hover;
                        let lang_chip_w = ((seg_w - 6.0) * 0.5).floor().max(110.0);
                        div()
                            .p(px(11.0))
                            .rounded(px(14.0))
                            .bg(p.surface)
                            .border_1()
                            .border_color(p.border)
                            .flex()
                            .flex_col()
                            .gap(px(6.0))
                            .child(
                                div()
                                    .id("btn-lang-slidedown")
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap(px(8.0))
                                    .cursor_pointer()
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.lang_picker_open = !this.lang_picker_open;
                                        let tgt = if this.lang_picker_open { 1.0 } else { 0.0 };
                                        this.lang_picker_t.set_target(tgt, this.rig.now(), this.motion_preset() != MotionPreset::Reduced);
                                        cx.notify();
                                    }))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .flex()
                                            .items_center()
                                            .gap(px(7.0))
                                            .child(vec_icon(IconName::Globe, 13.5, p.accent))
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .flex()
                                                    .flex_col()
                                                    .child(div().text_size(p.fs(12.0)).font_weight(FontWeight::SEMIBOLD).text_color(p.text).child(p.tr("Language")))
                                                    .child(div().text_size(p.fs(9.6)).text_color(p.text_muted).truncate().child(p.tr("Follow RustyFiles or choose a language override"))),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex_shrink_0()
                                            .h(px(26.0))
                                            .px(px(8.5))
                                            .rounded(px(8.0))
                                            .bg(p.input_bg)
                                            .border_1()
                                            .border_color(if self.lang_picker_open { p.accent } else { p.border })
                                            .flex()
                                            .items_center()
                                            .gap(px(5.0))
                                            .hover(move |s| s.bg(hov_lang))
                                            .child(div().text_size(p.fs(10.2)).font_weight(FontWeight::MEDIUM).text_color(p.text).child(cur_lbl))
                                            .child(vec_icon(if self.lang_picker_open { IconName::ChevronUp } else { IconName::ChevronDown }, 11.5, p.text_dim)),
                                    ),
                            )
                            .when(lang_t > 0.02, |card| {
                                card.child(
                                    div()
                                        .w_full()
                                        .max_h(px(250.0 * lang_t))
                                        .opacity(lang_t)
                                        .overflow_hidden()
                                        .pt(px(4.0))
                                        .border_t_1()
                                        .border_color(p.border)
                                        .child(
                                            div()
                                                .flex()
                                                .flex_wrap()
                                                .gap(px(5.0))
                                                .children(crate::i18n::LANGUAGE_OPTIONS.iter().map(|(code, label)| {
                                                    let active = cur_opt.eq_ignore_ascii_case(code)
                                                        || (cur_opt.is_empty() && *code == "auto");
                                                    let code_s = (*code).to_string();
                                                    let lbl_s = *label;
                                                    let hov = p.surface_hover;
                                                    div()
                                                        .id(ElementId::Name(format!("lang-opt-{code}").into()))
                                                        .w(px(lang_chip_w))
                                                        .h(px(28.0))
                                                        .px(px(8.5))
                                                        .rounded(px(8.0))
                                                        .bg(if active { p.accent_soft } else { p.input_bg })
                                                        .border_1()
                                                        .border_color(if active { p.accent } else { p.border })
                                                        .flex()
                                                        .items_center()
                                                        .justify_between()
                                                        .cursor_pointer()
                                                        .hover(move |s| if active { s } else { s.bg(hov) })
                                                        .on_click(cx.listener(move |this, _, window, cx| {
                                                            this.cfg.language_override = code_s.clone();
                                                            config::save(&this.cfg);
                                                            this.lang_picker_open = false;
                                                            this.lang_picker_t.set_target(0.0, this.rig.now(), this.motion_preset() != MotionPreset::Reduced);
                                                            this.reload_theme_now(Some(window), cx);
                                                            let msg = this.palette.tr_format("Language set to {}", &[lbl_s]);
                                                            this.toast(ToastMessage::Ui(msg), true, false, cx);
                                                        }))
                                                        .child(
                                                            div()
                                                                .text_size(p.fs(10.2))
                                                                .font_weight(if active { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM })
                                                                .text_color(if active { p.accent } else { p.text_dim })
                                                                .truncate()
                                                                .child(lbl_s),
                                                        )
                                                        .when(active, |r| r.child(vec_icon(IconName::Check, 11.0, p.accent)))
                                                })),
                                        ),
                                )
                            })
                    }))
                    // ---- TRACKING & BEHAVIOR ----
                    .when(cur_cat == SettingsCategory::Behavior, |col| col.child({
                        let dock_slot_w = (seg_w - 2.0) / 4.0;
                        div()
                            .p(px(11.0))
                            .rounded(px(14.0))
                            .bg(p.surface)
                            .border_1()
                            .border_color(p.border)
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .mb(px(4.0))
                                    .child(vec_icon(IconName::SlidersHorizontal, 13.5, p.accent))
                                    .child(div().text_size(p.fs(12.0)).font_weight(FontWeight::SEMIBOLD).text_color(p.text).child(p.tr("Behavior"))),
                            )
                            .child(self.setting_toggle("set-rf", "Follow active RustyFiles folder", None, self.cfg.track_rustyfiles, t_rf, cx.listener(|this, _, _, cx| {
                                this.cfg.track_rustyfiles = !this.cfg.track_rustyfiles;
                                if this.cfg.track_rustyfiles { this.cfg.locked_repo.clear(); }
                                config::save(&this.cfg);
                                cx.notify();
                            })))
                            .child(self.setting_toggle("set-autohide", "Auto-hide edge capsule", Some("Tuck Right/Left/Top pill until cursor hits edge"), self.cfg.auto_hide_pill, t_autohide, cx.listener(|this, _, _, cx| {
                                this.cfg.auto_hide_pill = !this.cfg.auto_hide_pill;
                                config::save(&this.cfg);
                                this.rig.set_pill_reveal(if this.cfg.auto_hide_pill && !this.expanded { 0.0 } else { 1.0 }, this.motion_preset());
                                if !this.expanded {
                                    this.sync_dock_geometry(this.scale, true, cx);
                                }
                                let msg = if this.cfg.auto_hide_pill { "Auto-hide enabled" } else { "Auto-hide disabled" };
                                let sub = if this.cfg.auto_hide_pill && this.cfg.auto_hide_invisible {
                                    "Completely hidden — hover screen edge or Ctrl+Alt+G."
                                } else {
                                    "Touch the docked edge to peek & expand."
                                };
                                this.notify_toast(ToastKind::Info, this.palette.tr(msg), this.palette.tr(sub), false, cx);
                                cx.notify();
                            })))
                            .when(autohide_sub_t > 0.02, |el| {
                                let sh = (46.0 * autohide_sub_t).max(0.0);
                                el.child(
                                    div()
                                        .h(px(sh))
                                        .overflow_hidden()
                                        .opacity(autohide_sub_t)
                                        .pl(px(12.0))
                                        .ml(px(6.0))
                                        .border_l_2()
                                        .border_color(p.accent_border)
                                        .flex()
                                        .items_center()
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .child(self.setting_toggle(
                                                    "set-autohide-invis",
                                                    "Hide completely (no edge line)",
                                                    Some("Invisible when tucked — hover edge or Ctrl+Alt+G"),
                                                    self.cfg.auto_hide_invisible,
                                                    t_autohide_invis,
                                                    cx.listener(|this, _, _, cx| {
                                                        this.cfg.auto_hide_invisible = !this.cfg.auto_hide_invisible;
                                                        config::save(&this.cfg);
                                                        if !this.expanded && this.cfg.auto_hide_pill {
                                                            this.rig.set_pill_reveal(0.0, this.motion_preset());
                                                            this.sync_dock_geometry(this.scale, true, cx);
                                                        }
                                                        let msg = if this.cfg.auto_hide_invisible {
                                                            "Completely hidden when tucked"
                                                        } else {
                                                            "Thin edge line restored"
                                                        };
                                                        let sub = if this.cfg.auto_hide_invisible {
                                                            "Zero visible pixels — hover docked edge or press Ctrl+Alt+G."
                                                        } else {
                                                            "Shows a subtle edge sliver while auto-hidden."
                                                        };
                                                        this.notify_toast(ToastKind::Info, this.palette.tr(msg), this.palette.tr(sub), false, cx);
                                                        cx.notify();
                                                    }),
                                                )),
                                        ),
                                )
                            })
                            .child(self.setting_toggle(
                                "set-diff-unpin",
                                "Auto-unpin diff when cursor leaves",
                                Some("Automatically close pinned diff preview once mouse moves away"),
                                self.cfg.diff_auto_unpin_on_leave,
                                t_diff_unpin,
                                cx.listener(|this, _, _, cx| {
                                    this.cfg.diff_auto_unpin_on_leave = !this.cfg.diff_auto_unpin_on_leave;
                                    config::save(&this.cfg);
                                    cx.notify();
                                }),
                            ))
                            // Universal Spring-Sliding 4-Way Island Dock Picker!
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(5.0))
                                    .pt(px(8.0))
                                    .mt(px(4.0))
                                    .border_t_1()
                                    .border_color(p.border)
                                    .child(div().text_size(p.fs(10.3)).font_weight(FontWeight::MEDIUM).text_color(p.text_muted).child(p.tr("ISLAND POSITION")))
                                    .child(
                                        div()
                                            .relative()
                                            .w(px(seg_w))
                                            .h(px(30.0))
                                            .rounded(px(10.0))
                                            .bg(p.input_bg)
                                            .border_1()
                                            .border_color(p.border)
                                            .flex()
                                            .items_center()
                                            .child(render_lens_pill(&p, dock_x.clamp(0.0, 3.0) * dock_slot_w, dock_slot_w, dock_vel))
                                            .children([
                                                (DockMode::Right, "Right", IconName::PanelRight),
                                                (DockMode::Left, "Left", IconName::PanelLeft),
                                                (DockMode::Top, "Top", IconName::PanelTop),
                                                (DockMode::Float, "Float", IconName::CircleDot),
                                            ].into_iter().map(|(mode, lbl, ic)| {
                                                let active = self.cfg.dock() == mode;
                                                div()
                                                    .id(ElementId::Name(format!("dock-{lbl}").into()))
                                                    .w(px(dock_slot_w))
                                                    .h_full()
                                                    .flex()
                                                    .items_center()
                                                    .justify_center()
                                                    .gap(px(3.5))
                                                    .text_size(p.fs(10.8))
                                                    .font_weight(if active { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM })
                                                    .text_color(if active { if is_liq { p.text } else { p.accent } } else { p.text_dim })
                                                    .cursor_pointer()
                                                    .hover(|s| if active { s } else { s.text_color(p.text) })
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.set_dock_mode(mode, cx);
                                                    }))
                                                    .child(vec_icon(ic, 11.5, if active { if is_liq { p.text } else { p.accent } } else { p.text_dim }))
                                                    .child(p.tr(lbl))
                                            })),
                                    )
                                    .child(div().text_size(p.fs(10.0)).text_color(p.text_muted).child(p.tr("Tip: drag the pill/circle or header grip anywhere to snap or float."))),
                            )
                    }))
                    // ---- SYSTEM: HUB SYNC (under Behavior) ----
                    .when(cur_cat == SettingsCategory::Behavior, |col| col.child(
                        div()
                            .p(px(11.0))
                            .rounded(px(14.0))
                            .bg(p.surface)
                            .border_1()
                            .border_color(p.border)
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(self.setting_toggle(
                                "set-dcislands-hub",
                                "Sync with dcIslands Hub",
                                Some(if self.hub_client.is_connected() {
                                    "Connected · forwarding badge & notifications"
                                } else {
                                    "Ready · auto-connects when dcIslands runs"
                                }),
                                self.cfg.sync_dcislands_hub,
                                t_hub,
                                cx.listener(|this, _, _, cx| {
                                    this.cfg.sync_dcislands_hub = !this.cfg.sync_dcislands_hub;
                                    config::save(&this.cfg);
                                    if this.cfg.sync_dcislands_hub {
                                        this.hub_client.register(env!("CARGO_PKG_VERSION"), "#00B7C3");
                                        this.last_hub_sig.clear();
                                        this.trigger_status_refresh(cx);
                                    } else {
                                        this.hub_client.activity("", "", 0, "#00B7C3", false);
                                    }
                                    cx.notify();
                                }),
                            )),
                    ))
                    // ---- GIT & SYSTEM ----
                    .when(cur_cat == SettingsCategory::System, |col| col.child(
                        div()
                            .p(px(11.0))
                            .rounded(px(14.0))
                            .bg(p.surface)
                            .border_1()
                            .border_color(p.border)
                            .flex()
                            .flex_col()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(6.0))
                                    .mb(px(4.0))
                                    .child(vec_icon(IconName::Settings2, 13.5, p.accent))
                                    .child(div().text_size(p.fs(12.0)).font_weight(FontWeight::SEMIBOLD).text_color(p.text).child(p.tr("Git & System"))),
                            )
                            .child(self.setting_toggle("set-untr", "Show untracked files", None, self.cfg.show_untracked, t_untr, cx.listener(|this, _, _, cx| {
                                this.cfg.show_untracked = !this.cfg.show_untracked;
                                config::save(&this.cfg);
                                this.rebuild_flat_rows();
                                cx.notify();
                            })))
                            .child(self.setting_toggle("set-conf", "Confirm before discarding", None, self.cfg.confirm_discard, t_conf, cx.listener(|this, _, _, cx| {
                                this.cfg.confirm_discard = !this.cfg.confirm_discard;
                                config::save(&this.cfg);
                                cx.notify();
                            })))
                            .child(self.setting_toggle("set-up", "Auto-set upstream on first push", None, self.cfg.default_push_set_upstream, t_up, cx.listener(|this, _, _, cx| {
                                this.cfg.default_push_set_upstream = !this.cfg.default_push_set_upstream;
                                config::save(&this.cfg);
                                cx.notify();
                            })))
                            .child(self.setting_toggle("set-auto", "Launch at Windows sign-in", None, autostart, t_auto, cx.listener(move |this, _, _, cx| {
                                let ok = platform::set_autostart(!autostart);
                                this.toast(ToastMessage::Ui(this.palette.tr(if ok && !autostart { "Auto-start enabled" } else { "Auto-start disabled" }).into()), ok, false, cx);
                                cx.notify();
                            }))),
                    ))
                    // ---- FOOTER / QUIT ----
                    .when(cur_cat == SettingsCategory::System, |col| col.child(
                        div()
                            .p(px(11.0))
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
                                    .child(div().text_size(p.fs(12.0)).font_weight(FontWeight::SEMIBOLD).text_color(p.text).child("HyperGit"))
                                    .child(div().text_size(p.fs(10.5)).text_color(p.text_muted).child(format!("v{}", config::CURRENT_VERSION))),
                            )
                            .child(div().text_size(p.fs(10.8)).text_color(p.text_dim).child(p.tr("Updates are managed by rustyfiles (Settings › Add-ons). Toggle anytime with Ctrl+Alt+G.")))
                            .child(
                                div()
                                    .flex()
                                    .gap(px(6.0))
                                    .child(self.chip_btn("open-dir", Some(IconName::FolderOpen), p.tr("Open Folder"), false, false, cx.listener(|this, _, _, _| {
                                        let dir = if !this.repo_root.is_empty() { &this.repo_root } else { &this.active_dir };
                                        platform::open_folder(dir);
                                    })))
                                    .child(self.chip_btn("quit-app", Some(IconName::Power), p.tr("Quit HyperGit"), false, true, cx.listener(|_, _, _, cx| {
                                        cx.quit();
                                    }))),
                            ),
                    )),
            )
            )
            .into_any_element()
    }

    fn render_panel(
        &mut self,
        live_panel_w: f32,
        w_clamped: f32,
        c_t: f32,
        tab_x: f32,
        tab_vel: f32,
        tab_fade: f32,
        pop_t: f32,
        toast_t: f32,
        celeb_t: f32,
        surf_x: f32,
        mode_x: f32,
        mot_x: f32,
        dock_x: f32,
        op_val: f32,
        sh_val: f32,
        commit_focused: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = self.palette.clone();
        let is_locked = !self.cfg.locked_repo.is_empty();
        let repo_title = self
            .git_status
            .as_ref()
            .map(|s| s.repo_name.clone())
            .or_else(|| Path::new(&self.active_dir).file_name().and_then(|s| s.to_str()).map(|s| s.to_string()))
            .unwrap_or_else(|| "HyperGit".into());
        let repo_sub = self
            .git_status
            .as_ref()
            .map(|s| s.repo_root.clone())
            .unwrap_or_else(|| if self.active_dir.is_empty() { p.tr("Tracking RustyFiles…").into() } else { self.active_dir.clone() });
        let total_changes = self.git_status.as_ref().map(|s| s.total_changes(self.cfg.show_untracked)).unwrap_or(0);
        let auth_warn = self.auth.gcm_available && (self.auth.global_override_store || !self.auth.using_manager);

        // Sliding tab pill geometry inside 414px panel (12px outer padding -> 390px track -> 4 tabs = 97.5px each)
        let tab_track_w = 390.0_f32;
        let tab_slot_w = tab_track_w / 4.0;
        let indicator_left = tab_x.clamp(0.0, 3.0) * tab_slot_w;

        div()
            .size_full()
            .opacity(c_t.clamp(0.0, 1.0))
            .flex()
            .flex_col()
            .relative()
            // Subtle top specular ambient glow (inset strictly inside the 22px curved corner — zero bleed!)
            .child(
                div()
                    .absolute()
                    .top(px(1.0))
                    .left(px(1.0))
                    .right(px(1.0))
                    .h(px(56.0))
                    .rounded_t(px(21.0))
                    .opacity(((w_clamped - 0.82) / 0.18).clamp(0.0, 1.0))
                    .bg(p.panel_header_tint),
            )
            // Top 1px specular rim highlight (kept well inside the 22px corner radius)
            .child(
                div()
                    .absolute()
                    .top(px(1.0))
                    .left(px(26.0))
                    .right(px(26.0))
                    .h(px(1.0))
                    .bg(p.specular_rim),
            )
            .when(p.is_liquid, |el| {
                el.child(
                    div()
                        .absolute()
                        .top(px(1.0))
                        .left(px(1.0))
                        .right(px(1.0))
                        .h(px(28.0))
                        .rounded_t(px(21.0))
                        .opacity(((w_clamped - 0.85) / 0.15).clamp(0.0, 1.0))
                        .bg(p.liquid_caustic),
                )
            })
            .when(p.is_liquid || p.is_tinted, |el| {
                el.child(
                    div()
                        .absolute()
                        .bottom(px(1.0))
                        .left(px(26.0))
                        .right(px(26.0))
                        .h(px(1.0))
                        .bg(p.inner_rim),
                )
            })
            // Top Header
            .child(
                div()
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(6.0))
                    .px(px(12.0))
                    .py(px(11.0))
                    .border_b_1()
                    .border_color(p.border)
                    .child(
                        div()
                            .id("repo-picker")
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .gap(px(9.0))
                            .px(px(7.0))
                            .py(px(5.0))
                            .rounded(px(11.0))
                            .cursor_pointer()
                            .hover(|s| s.bg(p.surface))
                            .active(|s| s.bg(p.surface_active))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.repo_popover = !this.repo_popover;
                                this.repo_popover_entered = false;
                                this.repo_popover_leave_since = None;
                                this.branch_popover = false;
                                let open = this.repo_popover;
                                if open {
                                    this.repo_popover_opened_at = Instant::now();
                                    this.last_popover = PopoverKind::Repo;
                                }
                                this.rig.set_popover_open(open, this.motion_preset());
                                if open {
                                    this.refresh_repo_summaries(cx);
                                }
                                cx.notify();
                            }))
                            .child(
                                div()
                                    .w(px(9.0))
                                    .h(px(9.0))
                                    .rounded(px(99.0))
                                    .flex_shrink_0()
                                    .bg(if self.git_status.is_none() { p.text_muted } else if total_changes > 0 { p.warn } else { p.ok }),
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
                                            .gap(px(6.0))
                                            .child(div().text_size(p.fs(13.2)).font_weight(FontWeight::SEMIBOLD).text_color(p.text).truncate().child(repo_title))
                                            .child(
                                                div()
                                                    .px(px(5.5))
                                                    .py(px(0.5))
                                                    .rounded(px(5.0))
                                                    .bg(if is_locked { p.warn_bg } else { p.accent_soft })
                                                    .text_color(if is_locked { p.warn } else { p.accent })
                                                    .text_size(p.fs(9.0))
                                                    .font_weight(FontWeight::BOLD)
                                                    .child(if is_locked { p.tr("PIN") } else { "RF" }),
                                            ),
                                    )
                                    .child(div().text_size(p.fs(10.2)).text_color(p.text_muted).truncate().child(display_path(&repo_sub))),
                            )
                            .child(vec_icon(IconName::ChevronDown, 13.5, p.text_muted)),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(2.0))
                            .child(
                                div()
                                    .id("hdr-drag")
                                    .w(px(22.0))
                                    .h(px(28.0))
                                    .rounded(px(7.0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .cursor_pointer()
                                    .hover(|s| s.bg(p.surface_hover))
                                    .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, _| {
                                        this.drag_armed = Some(platform::cursor_pos());
                                    }))
                                    .child(vec_icon(IconName::GripVertical, 13.0, p.text_muted)),
                            )
                            .child(self.icon_btn("hdr-refresh", IconName::RefreshCw, p.text_dim, false, cx.listener(|this, _, _, cx| {
                                this.trigger_status_refresh(cx);
                                this.trigger_auth_refresh(cx);
                            })))
                            .child(self.icon_btn("hdr-term", IconName::Terminal, p.text_dim, false, cx.listener(|this, _, _, cx| {
                                let target = if !this.repo_root.is_empty() { this.repo_root.clone() } else { this.active_dir.clone() };
                                if platform::open_terminal(&target) {
                                    this.toast(ToastMessage::Ui(this.palette.tr("Opened terminal").into()), true, false, cx);
                                }
                            })))
                            .child(self.icon_btn(
                                "hdr-pin",
                                if self.cfg.pinned_open { IconName::Pin } else { IconName::PinOff },
                                if self.cfg.pinned_open { p.accent } else { p.text_dim },
                                self.cfg.pinned_open,
                                cx.listener(|this, _, _, cx| {
                                    this.cfg.pinned_open = !this.cfg.pinned_open;
                                    config::save(&this.cfg);
                                    this.toast(ToastMessage::Ui(this.palette.tr(if this.cfg.pinned_open { "Sidebar pinned open" } else { "Auto-collapse enabled" }).into()), true, false, cx);
                                    cx.notify();
                                }),
                            ))
                            .child(self.icon_btn(
                                "hdr-close",
                                match self.cfg.dock() {
                                    DockMode::Left => IconName::ChevronLeft,
                                    DockMode::Top => IconName::ChevronUp,
                                    DockMode::Float => IconName::X,
                                    DockMode::Right => IconName::ChevronRight,
                                },
                                p.text_dim,
                                false,
                                cx.listener(|this, _, window, cx| {
                                    this.set_expanded(false, false, window, cx);
                                }),
                            )),
                    ),
            )
            // Branch & Sync Strip
            .when_some(self.git_status.as_ref(), |el, st| {
                let branch = st.branch.clone();
                let ab = match (st.ahead, st.behind) {
                    (0, 0) => String::new(),
                    (a, 0) => format!("↑{a}"),
                    (0, b) => format!("↓{b}"),
                    (a, b) => format!("↑{a} ↓{b}"),
                };
                let r_pull = st.repo_root.clone();
                let r_push = st.repo_root.clone();
                let r_fetch = st.repo_root.clone();
                let r_pub = st.repo_root.clone();
                let has_origin = !st.origin_url.trim().is_empty();
                let br_push = st.branch.clone();
                let set_up = self.cfg.default_push_set_upstream;

                el.child(
                    div()
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(6.0))
                        .px(px(12.0))
                        .py(px(8.0))
                        .border_b_1()
                        .border_color(p.border)
                        .child(
                            div()
                                .id("branch-pill")
                                .max_w(px(194.0))
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .px(px(10.0))
                                .py(px(5.0))
                                .rounded(px(99.0))
                                .bg(p.surface)
                                .border_1()
                                .border_color(p.border)
                                .cursor_pointer()
                                .hover(|s| s.bg(p.surface_hover).border_color(p.border_strong))
                                .active(|s| s.bg(p.surface_active))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.branch_popover = !this.branch_popover;
                                    this.repo_popover = false;
                                    let open = this.branch_popover;
                                    if open {
                                        this.last_popover = PopoverKind::Branch;
                                    }
                                    this.rig.set_popover_open(open, this.motion_preset());
                                    if open {
                                        let r = this.repo_root.clone();
                                        cx.spawn(async move |this, cx| {
                                            let brs = cx.background_executor().spawn(async move { git::list_branches(&r) }).await;
                                            let _ = this.update(cx, |v, cx| {
                                                v.branches = brs;
                                                cx.notify();
                                            });
                                        })
                                        .detach();
                                    }
                                    cx.notify();
                                }))
                                .child(vec_icon(IconName::GitBranch, 12.5, p.accent))
                                .child(div().text_size(p.fs(11.6)).font_weight(FontWeight::MEDIUM).text_color(p.text).truncate().child(branch))
                                .when(!ab.is_empty(), |b| b.child(div().px(px(5.0)).rounded(px(99.0)).bg(p.accent_soft).text_size(p.fs(10.0)).text_color(p.accent).child(ab))),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(4.0))
                                .when(!has_origin, |row| {
                                    row.child(self.primary_btn("btn-strip-publish", Some(IconName::CloudUpload), p.tr("Publish"), cx.listener(move |this, _, _, cx| {
                                        this.open_publish_wizard(r_pub.clone(), cx);
                                    })))
                                })
                                .when(has_origin, |row| {
                                    row.child(self.chip_btn("btn-pull", Some(IconName::ArrowDown), p.tr("Pull"), false, false, cx.listener(move |this, _, _, cx| {
                                        let r = r_pull.clone();
                                        this.run_git_op(cx, move || git::pull(&r), true, false);
                                    })))
                                    .child(self.chip_btn("btn-push", Some(IconName::ArrowUp), p.tr("Push"), true, false, cx.listener(move |this, _, _, cx| {
                                        let (r, br) = (r_push.clone(), br_push.clone());
                                        this.run_git_op(cx, move || git::push(&r, &br, set_up), true, false);
                                    })))
                                    .child(self.icon_btn("btn-fetch", IconName::RotateCcw, p.text_dim, false, cx.listener(move |this, _, _, cx| {
                                        let r = r_fetch.clone();
                                        this.run_git_op(cx, move || git::fetch(&r), false, false);
                                    })))
                                }),
                        ),
                )
            })
            // Apple-style Sliding Segmented Tab Control
            .child(
                div()
                    .flex_shrink_0()
                    .px(px(12.0))
                    .py(px(7.0))
                    .border_b_1()
                    .border_color(p.border)
                    .child(
                        div()
                            .relative()
                            .w(px(tab_track_w))
                            .h(px(30.0))
                            .rounded(px(10.0))
                            .bg(p.input_bg)
                            .border_1()
                            .border_color(p.border)
                            .flex()
                            .items_center()
                            // Shared optical Liquid Glass magnifier pill indicator!
                            .child(render_lens_pill(&p, indicator_left, tab_slot_w, tab_vel))
                            .children([
                                (Tab::Changes, "Changes"),
                                (Tab::History, "History"),
                                (Tab::Accounts, "Accounts"),
                                (Tab::Settings, "Settings"),
                            ].into_iter().map(|(tb, lbl)| {
                                let active = self.tab == tb;
                                let prox = (1.0 - (tab_x - (tb as usize as f32)).abs()).clamp(0.0, 1.0);
                                let fg = if active {
                                    if p.is_liquid { p.text } else { p.accent }
                                } else {
                                    p.text_dim
                                };
                                div()
                                    .id(ElementId::Name(format!("tab-{lbl}").into()))
                                    .w(px(tab_slot_w))
                                    .h_full()
                                    .text_color(fg)
                                    .text_size(px(if p.is_liquid { 11.1 + 0.85 * prox } else { 11.3 }))
                                    .font_weight(if active { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM })
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .gap(px(5.0))
                                    .cursor_pointer()
                                    .hover(|s| if active { s } else { s.text_color(p.text) })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.switch_tab(tb, cx);
                                    }))
                                    .child(p.tr(lbl))
                                    .when(tb == Tab::Changes && total_changes > 0, |el| {
                                        el.child(
                                            div()
                                                .px(px(5.0))
                                                .rounded(px(99.0))
                                                .bg(p.accent)
                                                .text_color(p.accent_fg)
                                                .text_size(p.fs(9.4))
                                                .font_weight(FontWeight::BOLD)
                                                .child(if total_changes > 99 { "99+".into() } else { total_changes.to_string() }),
                                        )
                                    })
                                    .when(tb == Tab::Accounts && auth_warn, |el| {
                                        el.child(div().w(px(6.0)).h(px(6.0)).rounded(px(99.0)).bg(p.warn))
                                    })
                            })),
                    ),
            )
            // Active Tab Pane (240Hz spring crossfade + subtle directional glide)
            .child({
                let tf = tab_fade.clamp(0.0, 1.0);
                let slide = (1.0 - tf) * 8.0 * self.rig.tab_dir;
                div()
                    .flex_1()
                    .min_h_0()
                    .relative()
                    .overflow_hidden()
                    .child(
                        div()
                            .absolute()
                            .top_0()
                            .bottom_0()
                            .left(px(slide))
                            .w_full()
                            .opacity(0.35 + 0.65 * tf)
                            .flex()
                            .flex_col()
                            .child(match self.tab {
                                Tab::Changes => self.render_changes_tab(commit_focused, cx),
                                Tab::History => self.render_history_tab(cx),
                                Tab::Accounts => self.render_accounts_tab(cx),
                                Tab::Settings => self.render_settings_tab(live_panel_w, surf_x, mode_x, mot_x, dock_x, op_val, sh_val, cx),
                            }),
                    )
            })
            // Repo Organizer Popover (search, ★ stars/pins, group tags, + Publish!)
            .when((self.repo_popover || self.last_popover == PopoverKind::Repo) && pop_t > 0.015, |el| {
                let pt_clamped = pop_t.clamp(0.0, 1.0);
                let y_off = 56.0 - 10.0 * (1.0 - pt_clamped);
                let x_inset = 12.0 + 10.0 * (1.0 - pt_clamped);
                let search_q = self.repo_search_input.read(cx).value().trim().to_ascii_lowercase();
                let active_filter = self.repo_filter.clone();
                let publish_target = if !self.repo_root.is_empty() {
                    self.repo_root.clone()
                } else {
                    self.active_dir.clone()
                };

                // Build unified deduplicated repo list from tracker + saved recents + pinned
                let include_untr = self.cfg.show_untracked;
                let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
                let mut all_repos: Vec<(usize, String, String, bool, bool, Option<String>, Option<RepoQuickSummary>)> = Vec::new();
                let mut push_repo = |raw: &str, name_hint: Option<&str>| {
                    let trimmed = raw.trim();
                    if trimmed.is_empty() {
                        return;
                    }
                    let key = Config::norm_repo_key(trimmed);
                    if key.is_empty() || seen.contains(&key) {
                        return;
                    }
                    if !Path::new(trimmed).is_dir() {
                        return;
                    }
                    seen.insert(key.clone());
                    let nm = name_hint
                        .filter(|s| !s.is_empty())
                        .map(|s| s.to_string())
                        .or_else(|| Path::new(trimmed).file_name().and_then(|s| s.to_str()).map(|s| s.to_string()))
                        .unwrap_or_else(|| trimmed.to_string());
                    let pinned = self.cfg.is_repo_pinned(trimmed);
                    let ignored = self.cfg.is_repo_ignored(trimmed);
                    let group = self.cfg.repo_group(trimmed).map(|s| s.to_string());
                    let sum = if ignored { None } else { self.repo_summaries.get(&key).cloned() };
                    let orig_idx = all_repos.len();
                    all_repos.push((orig_idx, nm, trimmed.to_string(), pinned, ignored, group, sum));
                };
                for r in &self.cfg.pinned_repos {
                    push_repo(r, None);
                }
                for r in &self.recent_repos {
                    push_repo(&r.path, Some(&r.name));
                }
                for r in &self.cfg.recent_repos {
                    push_repo(r, None);
                }
                for r in &self.cfg.ignored_repos {
                    push_repo(r, None);
                }
                if !self.repo_root.is_empty() {
                    push_repo(&self.repo_root, None);
                }
                // Attention-first sorting: dirty repos (highest pending first) -> ahead/behind -> clean -> scanning; pinned first within each tier.
                all_repos.sort_by(|a, b| {
                    repo_sort_key(a.3, a.6.as_ref(), include_untr, a.0)
                        .cmp(&repo_sort_key(b.3, b.6.as_ref(), include_untr, b.0))
                });

                let mut dirty_repo_cnt = 0usize;
                let mut clean_repo_cnt = 0usize;
                let mut ignored_repo_cnt = 0usize;
                for (_, _, _, _, ignored, _, sum) in &all_repos {
                    if *ignored {
                        ignored_repo_cnt += 1;
                        continue;
                    }
                    if let Some(s) = sum {
                        if s.needs_attention(include_untr) {
                            dirty_repo_cnt += 1;
                        } else {
                            clean_repo_cnt += 1;
                        }
                    }
                }
                let header_summary_txt = if self.repo_summaries_loading && dirty_repo_cnt == 0 && clean_repo_cnt == 0 {
                    p.tr("Scanning…").to_string()
                } else if dirty_repo_cnt == 0 && clean_repo_cnt > 0 {
                    p.tr("All clean").to_string()
                } else if dirty_repo_cnt > 0 || clean_repo_cnt > 0 {
                    format!("{dirty_repo_cnt} dirty · {clean_repo_cnt} clean")
                } else {
                    String::new()
                };

                let filtered: Vec<_> = all_repos
                    .into_iter()
                    .filter(|(_, nm, path, pinned, ignored, grp, _)| {
                        let pass_filter = match active_filter.as_str() {
                            "ignored" => *ignored,
                            "all" => !*ignored,
                            "starred" => !*ignored && *pinned,
                            g => !*ignored && grp.as_deref().map(|x| x.eq_ignore_ascii_case(g)).unwrap_or(false),
                        };
                        if !pass_filter {
                            return false;
                        }
                        if search_q.is_empty() {
                            return true;
                        }
                        nm.to_ascii_lowercase().contains(&search_q)
                            || path.to_ascii_lowercase().contains(&search_q)
                            || grp.as_deref().map(|g| g.to_ascii_lowercase().contains(&search_q)).unwrap_or(false)
                    })
                    .collect();

                let mut filter_chips: Vec<(String, String)> = vec![
                    ("all".into(), p.tr("All").into()),
                    ("starred".into(), p.tr("★ Starred").into()),
                ];
                for g in &self.cfg.saved_groups {
                    filter_chips.push((g.to_ascii_lowercase(), g.clone()));
                }
                if ignored_repo_cnt > 0 || active_filter == "ignored" {
                    filter_chips.push(("ignored".into(), format!("{} ({ignored_repo_cnt})", p.tr("Ignored"))));
                }
                let star_gold = Hsla::from(rgb(0xFACC15));
                let search_has_text = !search_q.is_empty();

                let pop_bg = {
                    let mut c = p.popover_bg;
                    c.a = c.a.max(0.95);
                    c
                };

                let is_repo_open = self.repo_popover;
                el.child(
                    div()
                        .id("repo-popover-card")
                        .occlude()
                        .when(is_repo_open, |d| {
                            d.on_hover(cx.listener(|this, hovered: &bool, _, _| {
                                if Instant::now().duration_since(this.repo_popover_opened_at) < Duration::from_millis(320) {
                                    return;
                                }
                                if *hovered {
                                    this.repo_popover_entered = true;
                                    this.repo_popover_leave_since = None;
                                } else if this.repo_popover_entered {
                                    this.repo_popover_leave_since = Some(Instant::now());
                                }
                            }))
                        })
                        .absolute()
                        .left(px(x_inset))
                        .right(px(x_inset))
                        .top(px(y_off))
                        .opacity(pt_clamped)
                        .p(px(10.0))
                        .rounded(px(15.0))
                        .bg(pop_bg)
                        .border_1()
                        .border_color(p.border_strong)
                        .shadow_lg()
                        .flex()
                        .flex_col()
                        .gap(px(6.5))
                        // Header row: Title + Publish + Auto Track RF
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(5.0))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(6.0))
                                        .child(div().text_size(p.fs(11.4)).font_weight(FontWeight::BOLD).text_color(p.text_dim).child(p.tr("Repositories")))
                                        .when(!header_summary_txt.is_empty(), |r| {
                                            r.child(
                                                div()
                                                    .px(px(6.0))
                                                    .py(px(1.5))
                                                    .rounded(px(99.0))
                                                    .bg(if dirty_repo_cnt > 0 { p.warn_bg } else { p.ok_bg })
                                                    .text_color(if dirty_repo_cnt > 0 { p.warn } else { p.ok })
                                                    .text_size(p.fs(9.2))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .child(header_summary_txt.clone()),
                                            )
                                        }),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(4.0))
                                        .when(!publish_target.is_empty(), |row| {
                                            let pt = publish_target.clone();
                                            row.child(self.chip_btn("pop-publish", Some(IconName::CloudUpload), p.tr("Publish"), false, false, cx.listener(move |this, _, _, cx| {
                                                this.open_publish_wizard(pt.clone(), cx);
                                            })))
                                        })
                                        .child(self.chip_btn("auto-rf", Some(IconName::Sparkles), p.tr("Auto RF"), true, false, cx.listener(|this, _, _, cx| {
                                            this.cfg.track_rustyfiles = true;
                                            this.cfg.locked_repo.clear();
                                            config::save(&this.cfg);
                                            this.repo_popover = false;
                                            this.rig.set_popover_open(false, this.motion_preset());
                                            this.toast(ToastMessage::Ui(this.palette.tr("Tracking active RustyFiles folder").into()), true, false, cx);
                                            cx.spawn(async move |this, cx| {
                                                let found = cx.background_executor().spawn(async move {
                                                    let mut tr = RustyFilesTracker::new();
                                                    tr.active_directory().0.and_then(|d| git::find_repo_root(&d)).unwrap_or_default()
                                                }).await;
                                                let _ = this.update(cx, |v, cx| {
                                                    if v.cfg.track_rustyfiles && v.cfg.locked_repo.is_empty() && found != v.repo_root {
                                                        v.switch_repo(found, cx);
                                                    }
                                                });
                                            }).detach();
                                            cx.notify();
                                        }))),
                                ),
                        )
                        // Live Search Input
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.0))
                                .px(px(8.0))
                                .py(px(1.5))
                                .rounded(px(9.5))
                                .bg(p.input_bg)
                                .border_1()
                                .border_color(p.border)
                                .child(vec_icon(IconName::Search, 12.0, p.text_muted))
                                .child(div().flex_1().min_w_0().child(Input::new(&self.repo_search_input).appearance(false)))
                                .when(search_has_text, |row| {
                                    row.child(self.mini_icon_btn("rp-search-clr", IconName::X, p.text_muted, cx.listener(|this, _, window, cx| {
                                        this.repo_search_input.update(cx, |inp, cx| inp.set_value("", window, cx));
                                        cx.notify();
                                    })))
                                }),
                        )
                        // Filter Chips (All | ★ Starred | Work | Personal | OSS)
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .gap(px(4.0))
                                .children(filter_chips.into_iter().map(|(fk, flbl)| {
                                    let is_act = active_filter.eq_ignore_ascii_case(&fk);
                                    let fk_click = fk.clone();
                                    let hov = p.surface_hover;
                                    let hov_bdr = p.border_strong;
                                    div()
                                        .id(ElementId::Name(format!("rp-flt-{fk}").into()))
                                        .px(px(7.5))
                                        .py(px(2.5))
                                        .rounded(px(99.0))
                                        .bg(if is_act { p.accent_soft } else { p.input_bg })
                                        .border_1()
                                        .border_color(if is_act { p.accent_border } else { p.border })
                                        .text_size(p.fs(9.8))
                                        .font_weight(if is_act { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM })
                                        .text_color(if is_act { p.accent } else { p.text_dim })
                                        .cursor_pointer()
                                        .hover(move |s| if is_act { s } else { s.bg(hov).border_color(hov_bdr) })
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.repo_filter = fk_click.clone();
                                            cx.notify();
                                        }))
                                        .child(flbl)
                                })),
                        )
                        // Scrollable Filtered & Star-Sorted Repo List
                        .child(
                            div()
                                .id("repo-pop-scroll")
                                .max_h(px(280.0))
                                .overflow_y_scroll()
                                .track_scroll(&self.repo_pop_scroll)
                                .occlude()
                                .flex()
                                .flex_col()
                                .gap(px(3.0))
                                .when(filtered.is_empty(), |col| {
                                    col.child(
                                        div()
                                            .py(px(14.0))
                                            .flex()
                                            .justify_center()
                                            .text_size(p.fs(11.0))
                                            .text_color(p.text_muted)
                                            .child(p.tr("No matching repositories")),
                                    )
                                })
                                .children(filtered.into_iter().enumerate().map(|(i, (_, rname, rpath, pinned, ignored, grp, sum_opt))| {
                                    let rp_click = rpath.clone();
                                    let rp_star = rpath.clone();
                                    let rp_grp = rpath.clone();
                                    let rp_ign = rpath.clone();
                                    let active = rpath.eq_ignore_ascii_case(&self.repo_root);
                                    let has_grp = grp.is_some();
                                    let grp_lbl = grp.unwrap_or_else(|| p.tr("+ Tag").into());
                                    let hov_tag = p.surface_active;
                                    let hov_tag_bdr = p.accent_border;
                                    let (dot_col, branch_opt, ab_txt, pill_opt) = match sum_opt {
                                        Some(ref s) => {
                                            let pend = s.pending_count(include_untr);
                                            let mut ab = String::new();
                                            if s.ahead > 0 {
                                                ab.push_str(&format!("↑{}", s.ahead));
                                            }
                                            if s.behind > 0 {
                                                if !ab.is_empty() {
                                                    ab.push(' ');
                                                }
                                                ab.push_str(&format!("↓{}", s.behind));
                                            }
                                            let pill = if pend > 0 {
                                                Some((p.tr_format("{} pending", &[&pend.to_string()]), p.warn, p.warn_bg))
                                            } else if !ab.is_empty() {
                                                Some((ab.clone(), p.accent, p.accent_soft))
                                            } else {
                                                Some((p.tr("Clean").to_string(), p.ok, p.ok_bg))
                                            };
                                            let dc = if pend > 0 {
                                                p.warn
                                            } else if !ab.is_empty() {
                                                p.accent
                                            } else {
                                                p.ok
                                            };
                                            let br = if s.branch.is_empty() { None } else { Some(s.branch.clone()) };
                                            (dc, br, ab, pill)
                                        }
                                        None => (p.text_muted, None, String::new(), None),
                                    };
                                    let sub_txt = if !ab_txt.is_empty() && sum_opt.as_ref().map(|s| s.pending_count(include_untr) > 0).unwrap_or(false) {
                                        format!("{} · {ab_txt}", display_path(&rpath))
                                    } else {
                                        display_path(&rpath)
                                    };
                                    div()
                                        .id(ElementId::Name(format!("rp-{i}").into()))
                                        .px(px(7.0))
                                        .py(px(6.0))
                                        .rounded(px(9.0))
                                        .bg(if active { p.accent_soft } else { Hsla::from(rgba(0)) })
                                        .flex()
                                        .items_center()
                                        .gap(px(6.0))
                                        .cursor_pointer()
                                        .hover(|s| s.bg(p.surface_hover))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.cfg.locked_repo = rp_click.clone();
                                            config::add_recent_repo(&mut this.cfg, &rp_click);
                                            config::save(&this.cfg);
                                            this.repo_popover = false;
                                            this.rig.set_popover_open(false, this.motion_preset());
                                            this.switch_repo(rp_click.clone(), cx);
                                        }))
                                        .child(self.mini_icon_btn(
                                            format!("rp-star-{i}"),
                                            IconName::Star,
                                            if pinned { star_gold } else { p.text_muted },
                                            cx.listener(move |this, _, _, cx| {
                                                cx.stop_propagation();
                                                let now_pin = this.cfg.toggle_repo_pin(&rp_star);
                                                config::save(&this.cfg);
                                                this.notify_toast(
                                                    ToastKind::Info,
                                                    this.palette.tr(if now_pin { "Starred repository" } else { "Unstarred repository" }),
                                                    "",
                                                    false,
                                                    cx,
                                                );
                                                cx.notify();
                                            }),
                                        ))
                                        .child(div().w(px(7.0)).h(px(7.0)).flex_shrink_0().rounded(px(99.0)).bg(dot_col))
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
                                                        .gap(px(5.0))
                                                        .min_w_0()
                                                        .child(
                                                            div()
                                                                .text_size(p.fs(11.6))
                                                                .font_weight(FontWeight::SEMIBOLD)
                                                                .text_color(if active { p.accent } else { p.text })
                                                                .truncate()
                                                                .child(rname),
                                                        )
                                                        .when_some(branch_opt, |br_row, br| {
                                                            br_row.child(
                                                                div()
                                                                    .flex_shrink_0()
                                                                    .px(px(4.5))
                                                                    .py(px(0.5))
                                                                    .rounded(px(4.5))
                                                                    .bg(p.input_bg)
                                                                    .text_size(p.fs(8.8))
                                                                    .text_color(p.text_muted)
                                                                    .max_w(px(76.0))
                                                                    .truncate()
                                                                    .child(br),
                                                            )
                                                        }),
                                                )
                                                .child(
                                                    div()
                                                        .text_size(p.fs(9.6))
                                                        .text_color(p.text_muted)
                                                        .truncate()
                                                        .child(sub_txt),
                                                ),
                                        )
                                        .when_some(pill_opt, |row, (plbl, pfg, pbg)| {
                                            row.child(
                                                div()
                                                    .flex_shrink_0()
                                                    .px(px(5.5))
                                                    .py(px(1.5))
                                                    .rounded(px(6.0))
                                                    .bg(pbg)
                                                    .text_color(pfg)
                                                    .text_size(p.fs(9.0))
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .child(plbl),
                                            )
                                        })
                                        .child(
                                            div()
                                                .id(ElementId::Name(format!("rp-grp-{i}").into()))
                                                .flex_shrink_0()
                                                .px(px(6.0))
                                                .py(px(2.0))
                                                .rounded(px(6.0))
                                                .bg(if has_grp { p.accent_soft } else { p.input_bg })
                                                .border_1()
                                                .border_color(if has_grp { p.accent_border } else { p.border })
                                                .text_size(p.fs(9.2))
                                                .font_weight(FontWeight::MEDIUM)
                                                .text_color(if has_grp { p.accent } else { p.text_muted })
                                                .cursor_pointer()
                                                .hover(move |s| s.bg(hov_tag).border_color(hov_tag_bdr))
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    cx.stop_propagation();
                                                    this.cfg.cycle_repo_group(&rp_grp);
                                                    config::save(&this.cfg);
                                                    cx.notify();
                                                }))
                                                .child(grp_lbl),
                                        )
                                        .child(self.mini_icon_btn(
                                            format!("rp-ign-{i}"),
                                            if ignored { IconName::Eye } else { IconName::EyeOff },
                                            if ignored { p.accent } else { p.text_muted },
                                            cx.listener(move |this, _, _, cx| {
                                                cx.stop_propagation();
                                                let now_ign = this.cfg.toggle_repo_ignored(&rp_ign);
                                                config::save(&this.cfg);
                                                this.notify_toast(
                                                    ToastKind::Info,
                                                    this.palette.tr(if now_ign { "Repository ignored" } else { "Repository restored" }),
                                                    "",
                                                    false,
                                                    cx,
                                                );
                                                if !now_ign {
                                                    this.refresh_repo_summaries(cx);
                                                }
                                                cx.notify();
                                            }),
                                        ))
                                })),
                        ),
                )
            })
            // Branch Switcher Popover (animated spring bloom!)
            .when((self.branch_popover || self.last_popover == PopoverKind::Branch) && pop_t > 0.015, |el| {
                let pt_clamped = pop_t.clamp(0.0, 1.0);
                let y_off = 104.0 - 18.0 * (1.0 - pt_clamped);
                let x_inset = 12.0 + 10.0 * (1.0 - pt_clamped);
                let pop_bg = {
                    let mut c = p.popover_bg;
                    c.a = c.a.max(0.95);
                    c
                };

                el.child(
                    div()
                        .id("branch-popover-card")
                        .occlude()
                        .absolute()
                        .left(px(x_inset))
                        .right(px(x_inset))
                        .top(px(y_off))
                        .opacity(pt_clamped)
                        .p(px(10.0))
                        .rounded(px(15.0))
                        .bg(pop_bg)
                        .border_1()
                        .border_color(p.border_strong)
                        .shadow_lg()
                        .flex()
                        .flex_col()
                        .gap(px(5.0))
                        .child(
                            div()
                                .flex()
                                .gap(px(5.0))
                                .child(div().flex_1().rounded(px(9.0)).border_1().border_color(p.border).bg(p.input_bg).child(Input::new(&self.branch_input).appearance(false)))
                                .child(self.chip_btn("mk-br", Some(IconName::Plus), p.tr("Create"), true, false, cx.listener(|this, _, _, cx| {
                                    let name = this.branch_input.read(cx).value().to_string();
                                    let r = this.repo_root.clone();
                                    this.branch_popover = false;
                                    this.rig.set_popover_open(false, this.motion_preset());
                                    this.run_git_op(cx, move || git::checkout_branch(&r, &name, true), true, false);
                                }))),
                        )
                        .child(
                            div()
                                .id("branch-pop-scroll")
                                .max_h(px(260.0))
                                .overflow_y_scroll()
                                .occlude()
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .children(self.branches.iter().take(40).enumerate().map(|(i, b)| {
                            let bn = b.name.clone();
                            let cur = b.current;
                            div()
                                .id(ElementId::Name(format!("br-{i}").into()))
                                .px(px(9.0))
                                .py(px(6.5))
                                .rounded(px(9.0))
                                .bg(if cur { p.accent_soft } else { Hsla::from(rgba(0)) })
                                .flex()
                                .items_center()
                                .gap(px(7.0))
                                .cursor_pointer()
                                .hover(|s| s.bg(p.surface_hover))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.branch_popover = false;
                                    this.rig.set_popover_open(false, this.motion_preset());
                                    if !cur {
                                        let (r, bn) = (this.repo_root.clone(), bn.clone());
                                        this.run_git_op(cx, move || git::checkout_branch(&r, &bn, false), true, false);
                                    }
                                    cx.notify();
                                }))
                                .child(vec_icon(
                                    if b.remote_only { IconName::Cloud } else { IconName::GitBranch },
                                    12.0,
                                    if cur { p.accent } else { p.text_muted },
                                ))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .truncate()
                                        .text_size(p.fs(12.0))
                                        .text_color(if cur { p.accent } else { p.text })
                                        .child(b.name.clone()),
                                )
                                .when(b.remote_only, |row| {
                                    row.child(
                                        div()
                                            .flex_shrink_0()
                                            .px(px(5.0))
                                            .py(px(1.0))
                                            .rounded(px(5.0))
                                            .bg(p.input_bg)
                                            .border_1()
                                            .border_color(p.border)
                                            .text_size(p.fs(8.8))
                                            .text_color(p.text_muted)
                                            .child("origin"),
                                    )
                                })
                        })),
                        ),
                )
            })
            // Confirm Bar
            .when_some(self.confirm.as_ref(), |el, (msg, act)| {
                let act_yes = act.clone();
                el.child(
                    div()
                        .id("confirm-card")
                        .occlude()
                        .absolute()
                        .left(px(12.0))
                        .right(px(12.0))
                        .bottom(px(54.0))
                        .p(px(10.0))
                        .rounded(px(13.0))
                        .bg(p.popover_bg)
                        .border_1()
                        .border_color(p.danger)
                        .shadow_lg()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.0))
                        .child(div().flex_1().text_size(p.fs(11.2)).text_color(p.text).child(msg.clone()))
                        .child(
                            div()
                                .flex()
                                .gap(px(5.0))
                                .child(self.chip_btn("cf-no", None, p.tr("Cancel"), false, false, cx.listener(|this, _, _, cx| {
                                    this.confirm = None;
                                    cx.notify();
                                })))
                                .child(self.chip_btn("cf-yes", None, p.tr("Confirm"), false, true, cx.listener(move |this, _, _, cx| {
                                    this.confirm = None;
                                    this.execute_confirm(act_yes.clone(), cx);
                                }))),
                        ),
                )
            })
            // Celebratory 240 Hz Notification Banner (halo pulse + sparkle burst + progress bar!)
            .when_some(self.toast.as_ref().filter(|_| toast_t > 0.02), |el, toast| {
                let is_error = toast.kind == ToastKind::Error;
                let is_celeb = matches!(toast.kind, ToastKind::Push | ToastKind::CleanTree | ToastKind::Commit);
                let has_expandable = is_error && (toast.hint != git::GitErrorHint::None || toast.detail.len() > 70 || toast.detail.contains('\n'));
                let toast_expanded = toast.expanded;
                let toast_hint = toast.hint;
                let toast_detail_copy = toast.detail.clone();
                let toast_detail_show = toast.detail.clone();
                let root_for_act = self.repo_root.clone();
                let branch_for_act = self
                    .git_status
                    .as_ref()
                    .map(|s| s.branch.clone())
                    .unwrap_or_default();
                let (tone, tone_bg, icon_name) = match toast.kind {
                    ToastKind::Push => (p.ok, p.ok_bg, IconName::Rocket),
                    ToastKind::CleanTree => (p.ok, p.ok_bg, IconName::Sparkles),
                    ToastKind::Commit => (p.accent, p.accent_soft, IconName::GitCommitHorizontal),
                    ToastKind::Success => (p.ok, p.ok_bg, IconName::CircleCheck),
                    ToastKind::Info => (p.accent, p.accent_soft, IconName::Info),
                    ToastKind::Error => (p.danger, p.danger_bg, IconName::CircleAlert),
                };
                let bot = 14.0 - 26.0 * (1.0 - toast_t.clamp(0.0, 1.18));
                let elapsed = toast.started.elapsed().as_secs_f32();
                let remain = if toast_expanded {
                    1.0
                } else {
                    (1.0 - (elapsed / toast.duration.as_secs_f32().max(0.5))).clamp(0.0, 1.0)
                };
                let bar_w = (388.0 * remain).max(0.0);

                // Subtle 10-particle radial sparkle burst on Push / CleanTree / Commit
                let burst_active = is_celeb && celeb_t > 0.01 && celeb_t < 0.99;
                let ct = celeb_t.clamp(0.0, 1.0);
                let burst_alpha = ((1.0 - ct) * 1.15).clamp(0.0, 1.0);
                let halo_sz = 28.0 + 34.0 * ct;
                let halo_alpha = ((1.0 - ct) * 0.55).clamp(0.0, 0.55);
                let sparkle_colors = [p.ok, p.accent, p.warn, p.hunk, rgb(0xFFFFFF).into()];
                let sparkle_dirs: [(f32, f32, f32); 10] = [
                    (-1.0, -0.85, 42.0), (-0.55, -1.0, 50.0), (0.05, -1.0, 44.0), (0.65, -0.9, 54.0), (1.0, -0.55, 46.0),
                    (0.95, 0.45, 38.0), (0.5, 0.85, 34.0), (-0.45, 0.85, 36.0), (-0.95, 0.35, 38.0), (-0.25, -0.95, 60.0),
                ];

                el.child(
                    div()
                        .id("toast-banner")
                        .absolute()
                        .left(px(12.0))
                        .right(px(12.0))
                        .bottom(px(bot))
                        .opacity(toast_t.clamp(0.0, 1.0))
                        .when(!is_error, |b| {
                            b.cursor_pointer().on_click(cx.listener(|this, _, _, cx| {
                                this.rig.set_toast_visible(false, this.motion_preset());
                                cx.notify();
                            }))
                        })
                        // Outer rounded card clips ONLY the countdown bar — sparkles fly freely outside!
                        .child(
                            div()
                                .id("toast-card")
                                .occlude()
                                .w_full()
                                .rounded(px(15.0))
                                .bg(p.popover_bg)
                                .border_1()
                                .border_color(tone)
                                .shadow_lg()
                                .overflow_hidden()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .gap(px(10.0))
                                        .px(px(12.0))
                                        .py(px(10.0))
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .flex()
                                                .items_center()
                                                .gap(px(10.0))
                                                // Animated icon badge with expanding pulse halo ring
                                                .child(
                                                    div()
                                                        .relative()
                                                        .w(px(30.0))
                                                        .h(px(30.0))
                                                        .flex_shrink_0()
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .when(burst_active, |b| {
                                                            b.child(
                                                                div()
                                                                    .absolute()
                                                                    .w(px(halo_sz))
                                                                    .h(px(halo_sz))
                                                                    .rounded(px(99.0))
                                                                    .border_2()
                                                                    .border_color(tone)
                                                                    .opacity(halo_alpha),
                                                            )
                                                        })
                                                        .child(
                                                            div()
                                                                .w(px(28.0))
                                                                .h(px(28.0))
                                                                .rounded(px(99.0))
                                                                .bg(tone_bg)
                                                                .border_1()
                                                                .border_color(tone)
                                                                .flex()
                                                                .items_center()
                                                                .justify_center()
                                                                .child(vec_icon(icon_name, 14.0, tone)),
                                                        ),
                                                )
                                                .child(
                                                    div()
                                                        .flex_1()
                                                        .min_w_0()
                                                        .flex()
                                                        .flex_col()
                                                        .gap(px(1.5))
                                                        .child(div().text_size(p.fs(11.6)).font_weight(FontWeight::SEMIBOLD).text_color(if is_error { p.danger } else { p.text }).truncate().child(toast.title.clone()))
                                                        .when(!toast.subtitle.is_empty(), |col| {
                                                            col.child(div().text_size(p.fs(10.1)).text_color(p.text_dim).truncate().child(toast.subtitle.clone()))
                                                        }),
                                                ),
                                        )
                                        .when(toast.auth_error && toast_hint != git::GitErrorHint::AuthFailed, |t| {
                                            t.child(self.chip_btn("toast-auth", None, p.tr("Link GitHub →"), true, false, cx.listener(|this, _, _, cx| {
                                                cx.stop_propagation();
                                                this.toast = None;
                                                this.rig.set_toast_visible(false, this.motion_preset());
                                                this.switch_tab(Tab::Accounts, cx);
                                            })))
                                        })
                                        .when(is_error, |t| {
                                            t.child(self.mini_icon_btn("toast-close", IconName::X, p.text_muted, cx.listener(|this, _, _, cx| {
                                                cx.stop_propagation();
                                                this.toast = None;
                                                this.rig.set_toast_visible(false, this.motion_preset());
                                                cx.notify();
                                            })))
                                        })
                                        .when(!is_error && !toast.auth_error, |t| {
                                            t.child(vec_icon(IconName::X, 12.0, p.text_muted))
                                        }),
                                )
                                .when(has_expandable, |card| {
                                    let r_rb = root_for_act.clone();
                                    let b_rb = branch_for_act.clone();
                                    let r_pl = root_for_act.clone();
                                    let r_up = root_for_act.clone();
                                    let b_up = branch_for_act.clone();
                                    card.child(
                                        div()
                                            .px(px(12.0))
                                            .pb(px(8.0))
                                            .flex()
                                            .items_center()
                                            .flex_wrap()
                                            .gap(px(5.0))
                                            .when(toast_hint == git::GitErrorHint::UnrelatedHistories && !root_for_act.is_empty(), |row| {
                                                let r_bak = root_for_act.clone();
                                                let b_bak = branch_for_act.clone();
                                                let b_ov = branch_for_act.clone();
                                                let b_lbl = if branch_for_act.is_empty() || branch_for_act == "(detached)" {
                                                    "local-backup".to_string()
                                                } else {
                                                    format!("{branch_for_act}-local")
                                                };
                                                row.child(self.chip_btn("toast-push-bak", Some(IconName::GitBranch), format!("Push to {b_lbl}"), true, false, cx.listener(move |this, _, _, cx| {
                                                    cx.stop_propagation();
                                                    let (r, b) = (r_bak.clone(), b_bak.clone());
                                                    this.toast = None;
                                                    this.rig.set_toast_visible(false, this.motion_preset());
                                                    this.run_git_op(cx, move || git::push_to_backup_branch(&r, &b), true, false);
                                                })))
                                                .child(self.chip_btn("toast-overwrite-rem", Some(IconName::TriangleAlert), p.tr("Overwrite Remote"), false, true, cx.listener(move |this, _, _, cx| {
                                                    cx.stop_propagation();
                                                    let b = b_ov.clone();
                                                    this.toast = None;
                                                    this.rig.set_toast_visible(false, this.motion_preset());
                                                    let bn = if b.is_empty() { "main".into() } else { b.clone() };
                                                    this.confirm = Some((
                                                        format!("Replace origin/{bn} with local {bn} (--force-with-lease)?"),
                                                        ConfirmAction::ForcePushOverwrite { branch: bn },
                                                    ));
                                                    cx.notify();
                                                })))
                                            })
                                            .when((toast_hint == git::GitErrorHint::PushRejectedBehind || toast_hint == git::GitErrorHint::NoTrackingBranch) && !root_for_act.is_empty(), |row| {
                                                row.child(self.chip_btn("toast-pull-push", Some(IconName::GitPullRequest), p.tr("Pull & Push"), true, false, cx.listener(move |this, _, _, cx| {
                                                    cx.stop_propagation();
                                                    let (r, b) = (r_rb.clone(), b_rb.clone());
                                                    this.toast = None;
                                                    this.rig.set_toast_visible(false, this.motion_preset());
                                                    this.run_git_op(cx, move || git::pull_rebase_and_push(&r, &b), false, false);
                                                })))
                                                .when(toast_hint == git::GitErrorHint::PushRejectedBehind, |r2| {
                                                    r2.child(self.chip_btn("toast-pull-only", Some(IconName::ArrowDown), p.tr("Pull"), false, false, cx.listener(move |this, _, _, cx| {
                                                        cx.stop_propagation();
                                                        let r = r_pl.clone();
                                                        this.toast = None;
                                                        this.rig.set_toast_visible(false, this.motion_preset());
                                                        this.run_git_op(cx, move || git::pull(&r), false, false);
                                                    })))
                                                })
                                                .when(toast_hint == git::GitErrorHint::NoTrackingBranch, |r2| {
                                                    let r_pub = r_up.clone();
                                                    let b_pub = b_up.clone();
                                                    r2.child(self.chip_btn("toast-pub-tr", Some(IconName::Upload), p.tr("Publish Branch"), false, false, cx.listener(move |this, _, _, cx| {
                                                        cx.stop_propagation();
                                                        let (r, b) = (r_pub.clone(), b_pub.clone());
                                                        this.toast = None;
                                                        this.rig.set_toast_visible(false, this.motion_preset());
                                                        this.run_git_op(cx, move || git::push(&r, &b, true), false, false);
                                                    })))
                                                })
                                            })
                                            .when(toast_hint == git::GitErrorHint::NoUpstream && !root_for_act.is_empty(), |row| {
                                                row.child(self.chip_btn("toast-pub-br", Some(IconName::Upload), p.tr("Publish Branch"), true, false, cx.listener(move |this, _, _, cx| {
                                                    cx.stop_propagation();
                                                    let (r, b) = (r_up.clone(), b_up.clone());
                                                    this.toast = None;
                                                    this.rig.set_toast_visible(false, this.motion_preset());
                                                    this.run_git_op(cx, move || git::push(&r, &b, true), false, false);
                                                })))
                                            })
                                            .when(toast_hint == git::GitErrorHint::AuthFailed, |row| {
                                                row.child(self.chip_btn("toast-go-acct", None, p.tr("Accounts"), true, false, cx.listener(|this, _, _, cx| {
                                                    cx.stop_propagation();
                                                    this.toast = None;
                                                    this.rig.set_toast_visible(false, this.motion_preset());
                                                    this.switch_tab(Tab::Accounts, cx);
                                                })))
                                            })
                                            .child(self.chip_btn(
                                                "toast-details-toggle",
                                                Some(if toast_expanded { IconName::ChevronUp } else { IconName::ChevronDown }),
                                                if toast_expanded { p.tr("Hide") } else { p.tr("Details") },
                                                false,
                                                false,
                                                cx.listener(|this, _, _, cx| {
                                                    cx.stop_propagation();
                                                    if let Some(ref mut t) = this.toast {
                                                        t.expanded = !t.expanded;
                                                        if !t.expanded {
                                                            t.until = Instant::now() + Duration::from_secs(6);
                                                        }
                                                    }
                                                    cx.notify();
                                                }),
                                            ))
                                            .when(!toast_detail_copy.is_empty(), |row| {
                                                row.child(self.chip_btn("toast-copy-err", Some(IconName::Copy), p.tr("Copy"), false, false, cx.listener(move |_, _, _, cx| {
                                                    cx.stop_propagation();
                                                    cx.write_to_clipboard(ClipboardItem::new_string(toast_detail_copy.clone()));
                                                })))
                                            }),
                                    )
                                })
                                .when(toast_expanded && !toast_detail_show.is_empty(), |card| {
                                    card.child(
                                        div()
                                            .id("toast-detail-scroll")
                                            .mx(px(12.0))
                                            .mb(px(8.0))
                                            .p(px(8.0))
                                            .max_h(px(135.0))
                                            .overflow_y_scroll()
                                            .occlude()
                                            .rounded(px(9.0))
                                            .bg(p.input_bg)
                                            .border_1()
                                            .border_color(p.border)
                                            .text_size(p.fs(10.0))
                                            .text_color(p.text_dim)
                                            .child(toast_detail_show),
                                    )
                                })
                                // Bottom 2px auto-dismiss countdown progress bar (inset inside rounded corner)
                                .child(
                                    div()
                                        .mx(px(10.0))
                                        .mb(px(1.5))
                                        .w(px((bar_w - 20.0).max(0.0)))
                                        .h(px(2.0))
                                        .rounded(px(99.0))
                                        .bg(tone)
                                        .opacity(0.85),
                                ),
                        )
                        // Celebratory radial sparkle particles floating freely ABOVE & around the banner!
                        .when(burst_active, |banner| {
                            banner.children(sparkle_dirs.iter().enumerate().map(|(i, (dx, dy, dist))| {
                                let ease = 1.0 - (1.0 - ct) * (1.0 - ct);
                                let gravity = 18.0 * ct * ct;
                                let px_x = 27.0 + dx * dist * ease;
                                let px_y = 26.0 + dy * dist * ease + gravity;
                                let dot_sz = (5.0 - 2.4 * ct).max(2.0);
                                div()
                                    .absolute()
                                    .left(px(px_x))
                                    .top(px(px_y))
                                    .w(px(dot_sz))
                                    .h(px(dot_sz))
                                    .rounded(px(99.0))
                                    .opacity(burst_alpha)
                                    .bg(sparkle_colors[i % sparkle_colors.len()])
                            }))
                        }),
                )
            })
            // Topmost invisible scroll-lock shield while holding Diff button:
            // freezes History/Changes scroll completely & forwards wheel directly to center-screen popup!
            .when(self.hold_preview_active, |el| {
                el.child(
                    div()
                        .id("hold-scroll-lock")
                        .absolute()
                        .inset_0()
                        .on_scroll(cx.listener(|this, ev: &ScrollEvent, _, cx| {
                            let dy = f32::from(ev.delta.pixel_delta(px(42.0)).y);
                            if let Some(ref handle) = this.hold_popup {
                                let _ = handle.update(cx, |pv, _, cx| pv.scroll_by(-dy, cx));
                            }
                            cx.stop_propagation();
                        })),
                )
            })
            .into_any_element()
    }
}

impl Render for HyperGitView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let now = self.rig.now();
        let was_island_moving = self.rig.island_moving();

        let pull = self.rig.pill_pull.sample(now);
        let reveal = if self.cfg.auto_hide_pill && dock_peek_mode(self.cfg.dock()) {
            self.rig.pill_reveal.sample(now).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let orb_hov = self.rig.orb_hover.sample(now);
        let w_raw = self.rig.width.sample(now);
        let h_raw = self.rig.height.sample(now);
        let c_t = self.rig.content.sample(now).clamp(0.0, 1.0);
        let tab_x = self.rig.tab_index.sample(now);
        let tab_vel = self.rig.tab_index.remaining_delta(now).min(1.0);
        let tab_fade = self.rig.tab_fade.sample(now);
        let pop_t = self.rig.popover.sample(now);
        let toast_t = self.rig.toast.sample(now);
        let celeb_t = self.rig.celebrate.sample(now);
        let flash_t = self.rig.pill_flash.sample(now).clamp(0.0, 1.0);
        let surf_x = self.rig.surface_idx.sample(now);
        let mode_x = self.rig.mode_idx.sample(now);
        let mot_x = self.rig.motion_idx.sample(now);
        let dock_x = self.rig.dock_idx.sample(now);
        let op_val = self.rig.glass_opacity.sample(now);
        let sh_val = self.rig.glass_sheen.sample(now);

        if toast_t <= 0.01 && !self.rig.toast.is_moving() && self.rig.toast.target() == 0.0 {
            self.toast = None;
        }
        if !self.repo_popover && !self.branch_popover && pop_t <= 0.015 && !self.rig.popover.is_moving() {
            self.last_popover = PopoverKind::None;
        }

        if was_island_moving && !self.rig.island_moving() {
            if let Some(st) = self.anim_start.take() {
                let ms = st.elapsed().as_secs_f32() * 1000.0;
                let fps = if ms > 0.0 { self.anim_frames as f32 * 1000.0 / ms } else { 0.0 };
                if let Some(dir) = dirs::config_dir() {
                    let p = dir.join("hypergit").join("perf.log");
                    use std::io::Write;
                    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&p) {
                        let _ = writeln!(f, "{}: {} frames in {:.1}ms = {:.1} FPS", if self.expanded { "expand" } else { "collapse" }, self.anim_frames, ms, fps);
                    }
                }
            }
            if !self.expanded && !self.clip_is_pill && !self.dragging {
                self.clip_is_pill = true;
                platform::set_island_clip_async(
                    self.hwnd,
                    self.cfg.dock(),
                    false,
                    self.cfg.pure_black_notch,
                    self.cfg.auto_hide_pill,
                    self.cfg.auto_hide_invisible,
                    self.orb_cx,
                    self.orb_cy,
                    self.cfg.pill_height_px,
                    window.scale_factor(),
                );
            }
        }

        // (Animation frame scheduling runs at the END of render() so lazy toggle & accordion springs fire on frame 0!)

        let p = self.palette.clone();
        let vp = window.viewport_size();
        let win_w = f32::from(vp.width).max(420.0);
        let win_h = f32::from(vp.height).max(520.0);
        let dock = self.cfg.dock();
        let total = self.git_status.as_ref().map(|s| s.total_changes(self.cfg.show_untracked)).unwrap_or(0);
        let commit_focused = self.commit_input.read(cx).focus_handle(cx).is_focused(window);
        self.commit_body_focused = self.commit_body_input.read(cx).focus_handle(cx).is_focused(window);
        let status_dot = if flash_t > 0.15 { p.ok } else if self.busy { p.accent } else if total > 0 { p.warn } else { p.ok };

        let mut root = div()
            .key_context("HyperGit")
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(|this, _: &CloseOverlay, window, cx| {
                if this.confirm.is_some() {
                    this.confirm = None;
                } else if this.repo_popover || this.branch_popover {
                    this.repo_popover = false;
                    this.branch_popover = false;
                    this.rig.set_popover_open(false, this.motion_preset());
                } else if this.expanded {
                    this.set_expanded(false, false, window, cx);
                }
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &QuickCommit, _, cx| {
                this.do_commit(false, cx);
            }))
            .on_action(cx.listener(|this, _: &QuickCommitPush, _, cx| {
                this.do_commit(true, cx);
            }))
            .on_scroll(cx.listener(|this, ev: &ScrollEvent, _, cx| {
                if this.hold_preview_active {
                    let dy = f32::from(ev.delta.pixel_delta(px(38.0)).y);
                    if let Some(ref handle) = this.hold_popup {
                        let _ = handle.update(cx, |pv, _, cx| pv.scroll_by(-dy, cx));
                    }
                    cx.stop_propagation();
                }
            }))
            .size_full()
            .bg(Hsla::from(rgba(0)))
            .relative();

        if let Some(ref font) = p.font_family {
            root = root.font_family(font.clone());
        }

        // ---- DRAGGING MODE: Live Shape Morphing (Orb <-> Top Pill <-> Side Capsule) + Center Magnetic Snap ----
        if self.dragging {
            let _ = platform::sync_glass(
                self.hwnd,
                p.material,
                p.dark,
                p.glass_params,
                Some([0.0, 0.0, 0.0, 0.0]),
                0.0,
                false,
            );
            let now_d = self.rig.now();
            let dw = self.rig.drag_w.sample(now_d).max(28.0);
            let dh = self.rig.drag_h.sample(now_d).max(28.0);
            let dr = self.rig.drag_r.sample(now_d).min(dw.min(dh) * 0.5);
            let snap = self.snap_hint;
            let ring_col = if self.center_snapped {
                p.ok
            } else if snap.is_some() {
                p.accent
            } else {
                p.border_strong
            };
            let drag_shadow = vec![BoxShadow {
                color: if self.center_snapped {
                    rgba((0x34D399 << 8) | 0x48).into()
                } else if snap.is_some() {
                    p.accent_soft
                } else {
                    rgba(0x00000048).into()
                },
                offset: point(px(0.0), px(0.0)),
                blur_radius: px(4.0),
                spread_radius: px(0.0),
                inset: false,
            }];
            let is_vert = matches!(snap, Some(DockMode::Left) | Some(DockMode::Right));
            let lbl = match (snap, self.center_snapped) {
                (Some(DockMode::Top), true) => "TOP · CENTER",
                (Some(DockMode::Top), false) => "TOP EDGE",
                (Some(DockMode::Left), true) => "L·C",
                (Some(DockMode::Left), false) => "L",
                (Some(DockMode::Right), true) => "R·C",
                (Some(DockMode::Right), false) => "R",
                _ => "ORB",
            };
            let mut body = div()
                .w(px(dw))
                .h(px(dh))
                .bg(rgb(0x05070B))
                .border(px(if snap.is_some() { 1.75 } else { 1.5 }))
                .border_color(ring_col)
                .shadow(drag_shadow)
                .flex()
                .items_center()
                .justify_center()
                .gap(px(5.0));
            body = match snap {
                Some(DockMode::Left) => body.rounded_r(px(dr)).border_l_0(),
                Some(DockMode::Right) => body.rounded_l(px(dr)).border_r_0(),
                Some(DockMode::Top) if self.cfg.pure_black_notch => body.rounded_b(px(dr)).border_t_0(),
                _ => body.rounded(px(dr)),
            };
            if is_vert {
                body = body.flex_col().child(div().w(px(6.0)).h(px(6.0)).rounded(px(99.0)).bg(ring_col));
            } else {
                body = body
                    .child(div().w(px(7.0)).h(px(7.0)).rounded(px(99.0)).bg(ring_col))
                    .child(div().text_size(px(10.0)).font_weight(FontWeight::BOLD).text_color(ring_col).child(p.tr(lbl)));
            }
            if self.rig.drag_w.is_moving() || self.rig.drag_h.is_moving() || self.rig.drag_r.is_moving() {
                window.request_animation_frame();
            }
            return root.child(div().w(px(win_w)).h(px(win_h)).flex().items_center().justify_center().child(body));
        }

        // ---- RESTING / MORPHING ISLAND GEOMETRY FOR ALL 4 DOCK MODES ----
        let anim_panel_w = self.rig.panel_w.sample(now).clamp(360.0, 660.0);
        let anim_panel_h = self.rig.panel_h.sample(now).clamp(520.0, 1080.0);
        let target_w = anim_panel_w.min((win_w - 24.0).max(320.0));
        let target_h = anim_panel_h.min((win_h - 32.0).max(360.0));
        let w_clamped = w_raw.clamp(0.0, 1.0);
        let h_clamped = h_raw.clamp(0.0, 1.0);

        let notch = self.cfg.pure_black_notch;
        let (pill_w, pill_h, pill_rad) = match dock {
            DockMode::Right | DockMode::Left => (
                (if notch { 22.0 } else { 24.0 }) + 10.0 * pull.clamp(0.0, 1.15),
                (if notch { 92.0 } else { self.cfg.pill_height_px }) + 10.0 * pull.clamp(0.0, 1.15),
                if notch { 13.0 } else { 17.0 },
            ),
            DockMode::Top => (
                (if notch { 122.0 } else { 174.0 }) + 12.0 * pull.clamp(0.0, 1.15),
                (if notch { 30.0 } else { 32.0 }) + 5.0 * pull.clamp(0.0, 1.15),
                if notch { 14.0 } else { 16.0 },
            ),
            DockMode::Float => {
                let base = if notch { 48.0 } else { 56.0 };
                let d = base + 5.0 * orb_hov.clamp(0.0, 1.1);
                (d, d, d * 0.5)
            }
        };

        let cur_w = (pill_w + (target_w - pill_w) * w_raw).clamp(22.0, (target_w + 24.0).min(win_w));
        let cur_h = (pill_h + (target_h - pill_h) * h_raw).clamp(30.0, win_h - 10.0);
        let radius = (pill_rad + (22.0 - pill_rad) * w_clamped).min(cur_w.min(cur_h) * 0.5);

        // Compute capsule position inside the HWND so collapsed pill sits EXACTLY at `(orb_cx, orb_cy)`
        // and morphs smoothly into the expanded panel with 0px gap on Right / Left / Top edges!
        let hide_eff = if w_clamped > 0.05 { 1.0 } else { reveal };
        let invis_tucked = self.cfg.auto_hide_pill && self.cfg.auto_hide_invisible && dock != DockMode::Float && w_clamped < 0.05;
        let (cap_left, cap_top) = match dock {
            DockMode::Right => {
                let right_gap = 12.0 * w_clamped;
                let tuck = if invis_tucked { cur_w + 8.0 } else { (cur_w - 3.0).max(0.0) * (1.0 - hide_eff) };
                let left = win_w - right_gap - cur_w + tuck;
                let cy_rest = self.orb_cy.clamp(pill_h * 0.5 + 4.0, win_h - pill_h * 0.5 - 4.0);
                let cy = cy_rest + ((win_h * 0.5) - cy_rest) * h_clamped;
                (left, (cy - cur_h * 0.5).clamp(2.0, (win_h - cur_h - 2.0).max(2.0)))
            }
            DockMode::Left => {
                let left_gap = 12.0 * w_clamped;
                let tuck = if invis_tucked { cur_w + 8.0 } else { (cur_w - 3.0).max(0.0) * (1.0 - hide_eff) };
                let cy_rest = self.orb_cy.clamp(pill_h * 0.5 + 4.0, win_h - pill_h * 0.5 - 4.0);
                let cy = cy_rest + ((win_h * 0.5) - cy_rest) * h_clamped;
                (left_gap - tuck, (cy - cur_h * 0.5).clamp(2.0, (win_h - cur_h - 2.0).max(2.0)))
            }
            DockMode::Top => {
                let top_gap = 12.0 * w_clamped;
                let tuck = if invis_tucked { cur_h + 8.0 } else { (cur_h - 3.0).max(0.0) * (1.0 - hide_eff) };
                let cx_rest = self.orb_cx.clamp(pill_w * 0.5 + 4.0, win_w - pill_w * 0.5 - 4.0);
                let cx = cx_rest + ((win_w * 0.5) - cx_rest) * w_clamped;
                ((cx - cur_w * 0.5).clamp(2.0, (win_w - cur_w - 2.0).max(2.0)), top_gap - tuck)
            }
            DockMode::Float => {
                let cx_rest = self.orb_cx.clamp(pill_w * 0.5 + 4.0, win_w - pill_w * 0.5 - 4.0);
                let cy_rest = self.orb_cy.clamp(pill_h * 0.5 + 4.0, win_h - pill_h * 0.5 - 4.0);
                let cx = cx_rest + ((win_w * 0.5) - cx_rest) * w_clamped;
                let cy = cy_rest + ((win_h * 0.5) - cy_rest) * h_clamped;
                ((cx - cur_w * 0.5).clamp(2.0, (win_w - cur_w - 2.0).max(2.0)), (cy - cur_h * 0.5).clamp(2.0, (win_h - cur_h - 2.0).max(2.0)))
            }
        };
        self.last_capsule_rect = (cap_left, cap_top, cur_w, cur_h);
        if self.expanded
            && !self.dragging
            && !self.rig.island_moving()
            && self.active_slider.is_none()
        {
            let key = (
                cap_left.round() as i32,
                cap_top.round() as i32,
                cur_w.round() as i32,
                cur_h.round() as i32,
            );
            if self.last_expanded_clip != Some(key) {
                self.last_expanded_clip = Some(key);
                platform::set_expanded_clip_async(
                    self.hwnd,
                    dock,
                    cap_left,
                    cap_top,
                    cur_w,
                    cur_h,
                    window.scale_factor(),
                );
            }
        }

        let bloom_gate = ((w_raw - 0.34) / 0.56).clamp(0.0, 1.0);
        let content_alpha = (bloom_gate * c_t).clamp(0.0, 1.0);
        let panel_slide_x = match dock {
            DockMode::Left => 12.0 * (1.0 - content_alpha),
            DockMode::Right => -12.0 * (1.0 - content_alpha),
            _ => 0.0,
        };
        let pure_collapsed = notch && w_clamped < 0.24;
        let sc = window.scale_factor();
        let glass_active = if matches!(p.material, WindowMaterial::Glass | WindowMaterial::Acrylic) {
            let shape = if invis_tucked || pure_collapsed {
                Some([0.0, 0.0, 0.0, 0.0])
            } else {
                Some([cap_left * sc, cap_top * sc, cur_w * sc, cur_h * sc])
            };
            let want_shadow = !pure_collapsed && !invis_tucked && (w_clamped > 0.25 || dock == DockMode::Float);
            platform::sync_glass(self.hwnd, p.material, p.dark, p.glass_params, shape, radius * sc, want_shadow)
        } else {
            platform::detach_glass(self.hwnd);
            false
        };
        let capsule_bg = if pure_collapsed {
            rgb(0x000000).into()
        } else if w_clamped > 0.08 {
            if matches!(p.material, WindowMaterial::Glass | WindowMaterial::Acrylic) && !glass_active {
                let mut fb = p.panel_bg;
                fb.a = fb.a.max(0.88);
                fb
            } else {
                p.panel_bg
            }
        } else if matches!(p.material, WindowMaterial::Glass | WindowMaterial::Acrylic) && !glass_active {
            let mut fb = p.pill_bg;
            fb.a = fb.a.max(0.90);
            fb
        } else {
            p.pill_bg
        };
        let pill_border = if pure_collapsed {
            Hsla::from(rgba(0))
        } else if w_clamped < 0.3 && flash_t > 0.1 {
            p.ok
        } else if w_clamped > 0.3 {
            p.border_strong
        } else if dock == DockMode::Float && orb_hov > 0.2 {
            p.accent
        } else {
            p.accent_border
        };

        let aa_shadow = vec![BoxShadow {
            color: rgba(0x00000040).into(),
            offset: point(px(0.0), px(0.0)),
            blur_radius: px(4.0),
            spread_radius: px(0.0),
            inset: false,
        }];
        let mut capsule = div()
            .absolute()
            .left(px(cap_left))
            .top(px(cap_top))
            .w(px(cur_w))
            .h(px(cur_h))
            .when(invis_tucked, |el| el.opacity(0.0))
            .bg(capsule_bg)
            .when(!pure_collapsed, |el| el.border(px(1.5)).border_color(pill_border))
            .overflow_hidden()
            .when(!pure_collapsed && !glass_active && (w_clamped > 0.25 || dock == DockMode::Float), |el| el.shadow(aa_shadow));

        // Crisp flush corner rounding matching each dock edge (0px flat edge glued to screen!)
        capsule = match dock {
            DockMode::Right => capsule
                .rounded_l(px(radius))
                .when(w_clamped > 0.05, |el| el.rounded_r(px(radius)))
                .when(w_clamped < 0.05, |el| el.border_r_0()),
            DockMode::Left => capsule
                .rounded_r(px(radius))
                .when(w_clamped > 0.05, |el| el.rounded_l(px(radius)))
                .when(w_clamped < 0.05, |el| el.border_l_0()),
            DockMode::Top => capsule
                .rounded_b(px(radius))
                .when(w_clamped > 0.05, |el| el.rounded_t(px(radius)))
                .when(w_clamped < 0.05, |el| el.border_t_0()),
            DockMode::Float => capsule.rounded(px(radius)),
        };

        let out_root = root.child(
            capsule
                // Collapsed Island Content (adapts cleanly to Vertical Pill, Top Dynamic Island Notch, or Floating Circle!)
                .when(w_clamped < 0.24, |el| {
                    let pill_alpha = (1.0 - (w_clamped / 0.24)).clamp(0.0, 1.0);
                    let bar_thick = 2.8 + 1.4 * pull.clamp(0.0, 1.0);
                    let repo_short = self
                        .git_status
                        .as_ref()
                        .map(|s| s.repo_name.clone())
                        .unwrap_or_else(|| "HyperGit".into());

                    el.child(
                        div()
                            .id("pill-click")
                            .size_full()
                            .opacity(pill_alpha)
                            .relative()
                            .cursor_pointer()
                            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, _| {
                                this.drag_armed = Some(platform::cursor_pos());
                            }))
                            .on_click(cx.listener(|this, _, window, cx| {
                                if Instant::now() >= this.suppress_click_until {
                                    this.set_expanded(true, true, window, cx);
                                }
                            }))
                            // Right edge vertical pill
                            .when(dock == DockMode::Right, |c| {
                                c.flex()
                                    .flex_col()
                                    .items_center()
                                    .justify_center()
                                    .gap(px(if notch { 7.0 } else { 8.0 }))
                                    .when(!notch, |el| {
                                        el.child(
                                            div()
                                                .absolute()
                                                .right_0()
                                                .top(px(24.0 - 6.0 * pull.clamp(0.0, 1.0)))
                                                .bottom(px(24.0 - 6.0 * pull.clamp(0.0, 1.0)))
                                                .w(px(bar_thick))
                                                .rounded_l(px(3.0))
                                                .bg(if flash_t > 0.1 { p.ok } else { p.accent }),
                                        )
                                    })
                                    .child(vec_icon(IconName::GitBranch, if notch { 11.5 } else { 13.0 }, if notch && flash_t > 0.1 { p.ok } else if notch { rgba(0xFFFFFFD8).into() } else { p.text }))
                                    .when(total > 0, |b| {
                                        b.child(
                                            div()
                                                .px(px(if notch { 3.5 } else { 4.5 }))
                                                .py(px(0.5))
                                                .rounded(px(99.0))
                                                .bg(if notch { rgba(0xFFFFFF22).into() } else { p.accent })
                                                .text_color(if notch { rgb(0xFFFFFF).into() } else { p.accent_fg })
                                                .text_size(px(if notch { 8.5 } else { 9.0 }))
                                                .font_weight(FontWeight::BOLD)
                                                .child(if total > 99 { "99".into() } else { total.to_string() }),
                                        )
                                    })
                                    .child(div().w(px(5.5)).h(px(5.5)).rounded(px(99.0)).bg(status_dot))
                            })
                            // Left edge vertical pill
                            .when(dock == DockMode::Left, |c| {
                                c.flex()
                                    .flex_col()
                                    .items_center()
                                    .justify_center()
                                    .gap(px(if notch { 7.0 } else { 8.0 }))
                                    .when(!notch, |el| {
                                        el.child(
                                            div()
                                                .absolute()
                                                .left_0()
                                                .top(px(24.0 - 6.0 * pull.clamp(0.0, 1.0)))
                                                .bottom(px(24.0 - 6.0 * pull.clamp(0.0, 1.0)))
                                                .w(px(bar_thick))
                                                .rounded_r(px(3.0))
                                                .bg(if flash_t > 0.1 { p.ok } else { p.accent }),
                                        )
                                    })
                                    .child(vec_icon(IconName::GitBranch, if notch { 11.5 } else { 13.0 }, if notch && flash_t > 0.1 { p.ok } else if notch { rgba(0xFFFFFFD8).into() } else { p.text }))
                                    .when(total > 0, |b| {
                                        b.child(
                                            div()
                                                .px(px(if notch { 3.5 } else { 4.5 }))
                                                .py(px(0.5))
                                                .rounded(px(99.0))
                                                .bg(if notch { rgba(0xFFFFFF22).into() } else { p.accent })
                                                .text_color(if notch { rgb(0xFFFFFF).into() } else { p.accent_fg })
                                                .text_size(px(if notch { 8.5 } else { 9.0 }))
                                                .font_weight(FontWeight::BOLD)
                                                .child(if total > 99 { "99".into() } else { total.to_string() }),
                                        )
                                    })
                                    .child(div().w(px(5.5)).h(px(5.5)).rounded(px(99.0)).bg(status_dot))
                            })
                            // Top edge horizontal MacBook Notch / Dynamic Island pill!
                            .when(dock == DockMode::Top, |c| {
                                c.flex()
                                    .items_center()
                                    .justify_between()
                                    .px(px(if notch { 16.0 } else { 14.0 }))
                                    .gap(px(8.0))
                                    .when(!notch, |el| {
                                        el.child(
                                            div()
                                                .absolute()
                                                .top_0()
                                                .left(px(32.0 - 8.0 * pull.clamp(0.0, 1.0)))
                                                .right(px(32.0 - 8.0 * pull.clamp(0.0, 1.0)))
                                                .h(px(2.8))
                                                .rounded_b(px(3.0))
                                                .bg(if flash_t > 0.1 { p.ok } else { p.accent }),
                                        )
                                    })
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(6.0))
                                            .min_w_0()
                                            .child(vec_icon(IconName::GitBranch, if notch { 12.5 } else { 12.5 }, if notch && flash_t > 0.1 { p.ok } else if notch { rgba(0xFFFFFFDF).into() } else { p.accent }))
                                            .when(!notch, |el| {
                                                el.child(div().text_size(p.fs(11.0)).font_weight(FontWeight::SEMIBOLD).text_color(p.text).truncate().child(repo_short))
                                            }),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(if notch { 7.0 } else { 6.0 }))
                                            .when(total > 0, |b| {
                                                b.child(
                                                    div()
                                                        .px(px(5.0))
                                                        .py(px(0.5))
                                                        .rounded(px(99.0))
                                                        .bg(if notch { rgba(0xFFFFFF22).into() } else { p.accent })
                                                        .text_color(if notch { rgb(0xFFFFFF).into() } else { p.accent_fg })
                                                        .text_size(p.fs(9.0))
                                                        .font_weight(FontWeight::BOLD)
                                                        .child(if total > 99 { "99+".into() } else { total.to_string() }),
                                                )
                                            })
                                            .child(div().w(px(if notch { 6.5 } else { 6.0 })).h(px(if notch { 6.5 } else { 6.0 })).rounded(px(99.0)).bg(status_dot)),
                                    )
                            })
                            // Floating mini circle orb (pure black Dynamic Island dot when notch mode is ON!)
                            .when(dock == DockMode::Float, |c| {
                                c.flex()
                                    .items_center()
                                    .justify_center()
                                    .child(
                                        div()
                                            .relative()
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .child(vec_icon(IconName::GitBranch, if notch { 16.0 } else { 18.0 }, if flash_t > 0.1 { p.ok } else if notch { rgba(0xFFFFFFE5).into() } else { p.text }))
                                            .when(total > 0, |b| {
                                                b.child(
                                                    div()
                                                        .absolute()
                                                        .top(px(-8.0))
                                                        .right(px(-10.0))
                                                        .px(px(4.5))
                                                        .py(px(0.5))
                                                        .rounded(px(99.0))
                                                        .bg(if notch { rgba(0xFFFFFF28).into() } else { p.accent })
                                                        .text_color(if notch { rgb(0xFFFFFF).into() } else { p.accent_fg })
                                                        .text_size(p.fs(8.5))
                                                        .font_weight(FontWeight::BOLD)
                                                        .child(if total > 99 { "99".into() } else { total.to_string() }),
                                                )
                                            })
                                            .child(
                                                div()
                                                    .absolute()
                                                    .bottom(px(-8.0))
                                                    .w(px(6.0))
                                                    .h(px(6.0))
                                                    .rounded(px(99.0))
                                                    .bg(status_dot),
                                            ),
                                    )
                            }),
                    )
                })
                // Fixed-size inner panel (ZERO layout recalculation during 240Hz spring morph!)
                .when(content_alpha > 0.015, |el| {
                    el.child(
                        div()
                            .absolute()
                            .left(px((cur_w - target_w) * 0.5 + panel_slide_x))
                            .top(px((cur_h - target_h) * 0.5))
                            .w(px(target_w))
                            .h(px(target_h))
                            .child(self.render_panel(target_w, w_clamped, content_alpha, tab_x, tab_vel, tab_fade, pop_t, toast_t, celeb_t, surf_x, mode_x, mot_x, dock_x, op_val, sh_val, commit_focused, cx)),
                    )
                }),
        );

        // Check AFTER render_panel/render_settings_tab/render_history_tab so newly toggled
        // switches and newly clicked commit accordions kick off 240Hz frames on frame 0!
        if self.rig.any_moving()
            || self.commit_body_t.is_moving()
            || self.lang_picker_t.is_moving()
            || self.font_picker_t.is_moving()
            || self.theme_studio_t.is_moving()
            || self.settings_cat_fade.is_moving()
            || self.toast.is_some()
        {
            self.anim_frames += 1;
            window.request_animation_frame();
        }
        out_root
    }
}

pub(crate) fn repo_sort_key(
    pinned: bool,
    summary: Option<&RepoQuickSummary>,
    include_untracked: bool,
    orig_idx: usize,
) -> (u8, bool, std::cmp::Reverse<usize>, usize) {
    let (tier, mag) = match summary {
        Some(s) => {
            let pend = s.pending_count(include_untracked);
            if pend > 0 {
                (0u8, pend)
            } else if s.ahead + s.behind > 0 {
                (1u8, s.ahead + s.behind)
            } else {
                (2u8, 0)
            }
        }
        None => (3u8, 0),
    };
    (tier, !pinned, std::cmp::Reverse(mag), orig_idx)
}

#[cfg(test)]
mod tests {
    use super::repo_sort_key;
    use crate::git::RepoQuickSummary;

    #[test]
    fn repo_sort_key_orders_dirty_then_ahead_then_clean_then_unknown() {
        let dirty_2 = RepoQuickSummary { unstaged: 2, ..Default::default() };
        let dirty_7 = RepoQuickSummary { staged: 3, unstaged: 4, ..Default::default() };
        let ahead_1 = RepoQuickSummary { ahead: 1, ..Default::default() };
        let clean = RepoQuickSummary::default();

        let mut items = vec![
            ("unknown", false, None, 0),
            ("clean_pin", true, Some(&clean), 1),
            ("ahead", false, Some(&ahead_1), 2),
            ("dirty_2", false, Some(&dirty_2), 3),
            ("dirty_7", false, Some(&dirty_7), 4),
            ("dirty_2_pin", true, Some(&dirty_2), 5),
        ];
        items.sort_by_key(|(_, p, s, idx)| repo_sort_key(*p, *s, true, *idx));
        let names: Vec<&str> = items.into_iter().map(|(n, ..)| n).collect();
        assert_eq!(names, vec!["dirty_2_pin", "dirty_7", "dirty_2", "ahead", "clean_pin", "unknown"]);
    }
}
