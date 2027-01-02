//! Closed-form analytic damped springs for Apple Dynamic Island–grade 240 Hz motion.
//!
//! Evaluating the exact analytical solution `x(t), v(t)` against monotonic wall-clock time
//! guarantees silky, frame-rate-independent curves at 60–240 Hz with velocity-preserving
//! mid-flight reversals (hover in -> leave -> hover in).

use std::collections::HashMap;
use std::time::Instant;

const REST_DISTANCE: f64 = 4e-4;
const REST_SPEED: f64 = 4e-3;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpringSpec {
    /// Natural angular frequency in rad/s (higher = quicker response).
    pub omega: f64,
    /// Damping ratio (< 1.0 = organic Apple bounce, 1.0 = critically damped, > 1.0 = overdamped).
    pub zeta: f64,
}

impl SpringSpec {
    pub const fn new(omega: f64, zeta: f64) -> Self {
        Self { omega, zeta }
    }

    pub const fn critical(omega: f64) -> Self {
        Self { omega, zeta: 1.0 }
    }

    pub fn eval(self, x0: f64, v0: f64, target: f64, t: f64) -> (f64, f64) {
        let t = t.max(0.0);
        let a = x0 - target;
        let (w, z) = (self.omega.max(1e-6), self.zeta.max(1e-6));
        if (z - 1.0).abs() < 1e-6 {
            let b = v0 + w * a;
            let e = (-w * t).exp();
            return (target + (a + b * t) * e, (b - w * (a + b * t)) * e);
        }
        if z < 1.0 {
            let wd = w * (1.0 - z * z).sqrt();
            let k = z * w;
            let b = (v0 + k * a) / wd;
            let e = (-k * t).exp();
            let (s, c) = (wd * t).sin_cos();
            let x = target + e * (a * c + b * s);
            let v = e * ((b * wd - k * a) * c - (a * wd + k * b) * s);
            return (x, v);
        }
        let root = (z * z - 1.0).sqrt();
        let (r1, r2) = (-w * (z - root), -w * (z + root));
        let c2 = (v0 - r1 * a) / (r2 - r1);
        let c1 = a - c2;
        let (e1, e2) = ((r1 * t).exp(), (r2 * t).exp());
        (target + c1 * e1 + c2 * e2, c1 * r1 * e1 + c2 * r2 * e2)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Motion {
    spec: SpringSpec,
    from: f64,
    speed: f64,
    target: f64,
    start: f64,
    settled: bool,
}

impl Motion {
    pub fn at(spec: SpringSpec, value: f32) -> Self {
        let v = value as f64;
        Self { spec, from: v, speed: 0.0, target: v, start: 0.0, settled: true }
    }

    pub fn snap_and_animate(&mut self, from: f32, target: f32, spec: SpringSpec, now: f64, animate: bool) {
        if !animate {
            self.spec = spec;
            self.from = target as f64;
            self.speed = 0.0;
            self.target = target as f64;
            self.start = now;
            self.settled = true;
            return;
        }
        self.spec = spec;
        self.from = from as f64;
        self.speed = 0.0;
        self.target = target as f64;
        self.start = now;
        self.settled = false;
    }

    pub fn set_target_with(&mut self, target: f32, spec: SpringSpec, now: f64, animate: bool) {
        let tgt = target as f64;
        if !animate {
            self.spec = spec;
            self.from = tgt;
            self.speed = 0.0;
            self.target = tgt;
            self.start = now;
            self.settled = true;
            return;
        }
        if (tgt - self.target).abs() < 1e-6 && self.spec == spec {
            return;
        }
        let (cur, vel) = self.eval_raw(now);
        self.spec = spec;
        self.from = cur;
        self.speed = vel;
        self.target = tgt;
        self.start = now;
        self.settled = false;
    }

    pub fn set_target(&mut self, target: f32, now: f64, animate: bool) {
        self.set_target_with(target, self.spec, now, animate);
    }

    fn eval_raw(&self, now: f64) -> (f64, f64) {
        if self.settled {
            return (self.target, 0.0);
        }
        let t = (now - self.start).max(0.0);
        self.spec.eval(self.from, self.speed, self.target, t)
    }

    pub fn sample(&mut self, now: f64) -> f32 {
        if self.settled {
            return self.target as f32;
        }
        let (x, v) = self.eval_raw(now);
        if (x - self.target).abs() < REST_DISTANCE && v.abs() < REST_SPEED {
            self.from = self.target;
            self.speed = 0.0;
            self.settled = true;
            return self.target as f32;
        }
        x as f32
    }

    pub fn is_moving(&self) -> bool {
        !self.settled
    }

    pub fn target(&self) -> f32 {
        self.target as f32
    }

    pub fn remaining_delta(&self, now: f64) -> f32 {
        if self.settled {
            return 0.0;
        }
        (self.target - self.eval_raw(now).0).abs() as f32
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MotionPreset {
    DynamicIsland,
    Snappy,
    Reduced,
}

impl MotionPreset {
    pub fn from_str(s: &str) -> Self {
        match s {
            "snappy" => Self::Snappy,
            "reduced" => Self::Reduced,
            _ => Self::DynamicIsland,
        }
    }
}

/// All choreographed UI springs for HyperGit, evaluated off one monotonic clock.
pub struct IslandRig {
    epoch: Instant,
    /// Magnetic hover anticipation on the collapsed edge pill / floating orb (0.0 -> 1.0).
    pub pill_pull: Motion,
    /// Horizontal liquid bloom (leads slightly with authentic Apple Dynamic Island overshoot).
    pub width: Motion,
    /// Vertical liquid stretch (trails width slightly for organic capsule morph).
    pub height: Motion,
    /// Inner content opacity & glide (gated on capsule bloom; dissolves swiftly on collapse).
    pub content: Motion,
    /// Sliding segmented tab highlight (0.0, 1.0, 2.0, 3.0).
    pub tab_index: Motion,
    /// Smooth tab pane crossfade + directional micro-slide (0.0 -> 1.0).
    pub tab_fade: Motion,
    pub tab_dir: f32,
    /// Active popover (repo/branch switcher) bloom (0.0 -> 1.0).
    pub popover: Motion,
    /// Rich notification banner float-in (0.0 -> 1.0 with Apple bounce).
    pub toast: Motion,
    /// Celebratory particle burst & halo ring progression (0.0 -> 1.0).
    pub celebrate: Motion,
    /// Collapsed pill/orb emerald halo flash after commit/push (1.0 -> 0.0).
    pub pill_flash: Motion,
    /// Floating orb hover/drag scale feel (0.0 -> 1.0).
    pub orb_hover: Motion,
    /// Live drag shape morphing springs (orb <-> top pill <-> side capsule).
    pub drag_w: Motion,
    pub drag_h: Motion,
    pub drag_r: Motion,
    /// Collapsed edge capsule auto-hide slide (0.0 = tucked off edge, 1.0 = visible).
    pub pill_reveal: Motion,
    /// History commit list reveal animation when switching repos (0.0 -> 1.0).
    pub history_reveal: Motion,
    /// Per-commit accordion expand/collapse springs keyed by commit hash.
    pub commit_accordions: HashMap<String, Motion>,
    /// Universal sliding segmented pill springs (Surface, Mode, Motion, Dock).
    pub surface_idx: Motion,
    pub mode_idx: Motion,
    pub motion_idx: Motion,
    pub dock_idx: Motion,
    pub settings_cat_idx: Motion,
    /// Liquid Glass magnifier slider thumb springs.
    pub glass_opacity: Motion,
    pub glass_sheen: Motion,
    /// Smoothly animated live panel dimensions (logical px).
    pub panel_w: Motion,
    pub panel_h: Motion,
    /// Per-toggle switch glide springs keyed by toggle id.
    pub toggle_springs: HashMap<String, Motion>,
}

impl IslandRig {
    pub fn new(start_expanded: bool, start_tab_idx: f32) -> Self {
        let v = if start_expanded { 1.0 } else { 0.0 };
        Self {
            epoch: Instant::now(),
            pill_pull: Motion::at(SpringSpec::new(36.0, 0.78), 0.0),
            width: Motion::at(SpringSpec::new(25.0, 0.74), v),
            height: Motion::at(SpringSpec::new(19.5, 0.82), v),
            content: Motion::at(SpringSpec::critical(26.0), v),
            tab_index: Motion::at(SpringSpec::new(34.0, 0.80), start_tab_idx),
            tab_fade: Motion::at(SpringSpec::new(36.0, 0.94), 1.0),
            tab_dir: 1.0,
            popover: Motion::at(SpringSpec::new(24.0, 0.80), 0.0),
            toast: Motion::at(SpringSpec::new(26.0, 0.68), 0.0),
            celebrate: Motion::at(SpringSpec::new(9.5, 0.78), 1.0),
            pill_flash: Motion::at(SpringSpec::critical(5.5), 0.0),
            orb_hover: Motion::at(SpringSpec::new(34.0, 0.74), 0.0),
            drag_w: Motion::at(SpringSpec::new(28.0, 0.78), 64.0),
            drag_h: Motion::at(SpringSpec::new(28.0, 0.78), 64.0),
            drag_r: Motion::at(SpringSpec::new(28.0, 0.84), 32.0),
            pill_reveal: Motion::at(SpringSpec::new(34.0, 0.80), 1.0),
            history_reveal: Motion::at(SpringSpec::new(28.0, 0.86), 1.0),
            commit_accordions: HashMap::new(),
            surface_idx: Motion::at(SpringSpec::new(34.0, 0.78), 0.0),
            mode_idx: Motion::at(SpringSpec::new(34.0, 0.78), 0.0),
            motion_idx: Motion::at(SpringSpec::new(34.0, 0.78), 0.0),
            dock_idx: Motion::at(SpringSpec::new(34.0, 0.78), 0.0),
            settings_cat_idx: Motion::at(SpringSpec::new(34.0, 0.80), 0.0),
            glass_opacity: Motion::at(SpringSpec::new(40.0, 0.86), 0.78),
            glass_sheen: Motion::at(SpringSpec::new(40.0, 0.86), 0.68),
            panel_w: Motion::at(SpringSpec::new(28.0, 0.86), 414.0),
            panel_h: Motion::at(SpringSpec::new(28.0, 0.86), 778.0),
            toggle_springs: HashMap::new(),
        }
    }

    pub fn now(&self) -> f64 {
        self.epoch.elapsed().as_secs_f64()
    }

    pub fn set_expanded(&mut self, expand: bool, preset: MotionPreset) {
        let now = self.now();
        let animate = preset != MotionPreset::Reduced;
        match (expand, preset) {
            (true, MotionPreset::DynamicIsland) => {
                self.width.set_target_with(1.0, SpringSpec::new(25.0, 0.74), now, true);
                self.height.set_target_with(1.0, SpringSpec::new(19.5, 0.82), now, true);
                self.content.set_target_with(1.0, SpringSpec::critical(24.0), now, true);
                self.pill_pull.set_target(0.0, now, true);
            }
            (false, MotionPreset::DynamicIsland) => {
                self.content.set_target_with(0.0, SpringSpec::critical(64.0), now, true);
                self.height.set_target_with(0.0, SpringSpec::new(25.0, 0.88), now, true);
                self.width.set_target_with(0.0, SpringSpec::new(29.0, 0.86), now, true);
            }
            (true, MotionPreset::Snappy) => {
                self.width.set_target_with(1.0, SpringSpec::new(36.0, 0.92), now, true);
                self.height.set_target_with(1.0, SpringSpec::new(32.0, 0.95), now, true);
                self.content.set_target_with(1.0, SpringSpec::critical(38.0), now, true);
                self.pill_pull.set_target(0.0, now, true);
            }
            (false, MotionPreset::Snappy) => {
                self.content.set_target_with(0.0, SpringSpec::critical(72.0), now, true);
                self.height.set_target_with(0.0, SpringSpec::critical(38.0), now, true);
                self.width.set_target_with(0.0, SpringSpec::critical(42.0), now, true);
            }
            (target, MotionPreset::Reduced) => {
                let v = if target { 1.0 } else { 0.0 };
                self.width.set_target(v, now, animate);
                self.height.set_target(v, now, animate);
                self.content.set_target(v, now, animate);
                self.pill_pull.set_target(0.0, now, false);
            }
        }
    }

    pub fn set_pill_pull(&mut self, amount: f32, preset: MotionPreset) {
        let now = self.now();
        self.pill_pull.set_target(amount.clamp(0.0, 1.0), now, preset != MotionPreset::Reduced);
    }

    pub fn set_orb_hover(&mut self, amount: f32, preset: MotionPreset) {
        let now = self.now();
        self.orb_hover.set_target(amount.clamp(0.0, 1.0), now, preset != MotionPreset::Reduced);
    }

    pub fn set_tab(&mut self, index: usize, preset: MotionPreset) {
        let now = self.now();
        let animate = preset != MotionPreset::Reduced;
        let prev = self.tab_index.target();
        let next = index as f32;
        if (next - prev).abs() > 0.01 {
            self.tab_dir = if next > prev { 1.0 } else { -1.0 };
            self.tab_index.set_target(next, now, animate);
            self.tab_fade.snap_and_animate(0.0, 1.0, SpringSpec::new(36.0, 0.94), now, animate);
        }
    }

    pub fn set_popover_open(&mut self, open: bool, preset: MotionPreset) {
        let now = self.now();
        let animate = preset != MotionPreset::Reduced;
        if open {
            self.popover.set_target_with(1.0, SpringSpec::new(24.0, 0.80), now, animate);
        } else {
            self.popover.set_target_with(0.0, SpringSpec::critical(34.0), now, animate);
        }
    }

    pub fn set_toast_visible(&mut self, visible: bool, preset: MotionPreset) {
        let now = self.now();
        let animate = preset != MotionPreset::Reduced;
        if visible {
            self.toast.set_target_with(1.0, SpringSpec::new(26.0, 0.68), now, animate);
        } else {
            self.toast.set_target_with(0.0, SpringSpec::critical(44.0), now, animate);
        }
    }

    pub fn trigger_celebration(&mut self, preset: MotionPreset) {
        let now = self.now();
        let animate = preset != MotionPreset::Reduced;
        self.celebrate.snap_and_animate(0.0, 1.0, SpringSpec::new(5.8, 0.88), now, animate);
        self.pill_flash.snap_and_animate(1.0, 0.0, SpringSpec::critical(4.6), now, animate);
    }

    pub fn set_pill_reveal(&mut self, amount: f32, preset: MotionPreset) {
        let now = self.now();
        self.pill_reveal.set_target(amount.clamp(0.0, 1.0), now, preset != MotionPreset::Reduced);
    }

    pub fn trigger_history_reveal(&mut self, preset: MotionPreset) {
        let now = self.now();
        self.history_reveal.snap_and_animate(0.0, 1.0, SpringSpec::new(28.0, 0.86), now, preset != MotionPreset::Reduced);
    }

    pub fn sample_accordion(&mut self, hash: &str, open: bool, preset: MotionPreset, now: f64) -> f32 {
        let target = if open { 1.0 } else { 0.0 };
        let entry = self
            .commit_accordions
            .entry(hash.to_string())
            .or_insert_with(|| Motion::at(SpringSpec::new(28.0, 0.82), 0.0));
        if (entry.target() - target).abs() > 0.01 {
            entry.set_target(target, now, preset != MotionPreset::Reduced);
        }
        entry.sample(now)
    }

    pub fn prune_accordions(&mut self) {
        if self.commit_accordions.len() > 36 {
            self.commit_accordions.retain(|_, m| m.target() > 0.5 || m.is_moving());
        }
    }

    pub fn set_surface_idx(&mut self, idx: usize, preset: MotionPreset) {
        let now = self.now();
        self.surface_idx.set_target(idx as f32, now, preset != MotionPreset::Reduced);
    }

    pub fn set_mode_idx(&mut self, idx: usize, preset: MotionPreset) {
        let now = self.now();
        self.mode_idx.set_target(idx as f32, now, preset != MotionPreset::Reduced);
    }

    pub fn set_motion_idx(&mut self, idx: usize, preset: MotionPreset) {
        let now = self.now();
        self.motion_idx.set_target(idx as f32, now, preset != MotionPreset::Reduced);
    }

    pub fn set_dock_idx(&mut self, idx: usize, preset: MotionPreset) {
        let now = self.now();
        self.dock_idx.set_target(idx as f32, now, preset != MotionPreset::Reduced);
    }

    pub fn set_settings_cat_idx(&mut self, idx: usize, preset: MotionPreset) {
        let now = self.now();
        self.settings_cat_idx.set_target(idx as f32, now, preset != MotionPreset::Reduced);
    }

    pub fn set_glass_opacity(&mut self, v: f32, preset: MotionPreset) {
        let now = self.now();
        self.glass_opacity.set_target(v.clamp(0.52, 0.96), now, preset != MotionPreset::Reduced);
    }

    pub fn set_glass_sheen(&mut self, v: f32, preset: MotionPreset) {
        let now = self.now();
        self.glass_sheen.set_target(v.clamp(0.0, 1.0), now, preset != MotionPreset::Reduced);
    }

    pub fn snap_panel_size(&mut self, w: f32, h: f32) {
        let now = self.now();
        self.panel_w.set_target(w.clamp(360.0, 660.0), now, false);
        self.panel_h.set_target(h.clamp(520.0, 1080.0), now, false);
    }

    pub fn set_panel_size(&mut self, w: f32, h: f32, preset: MotionPreset) {
        let now = self.now();
        let animate = preset != MotionPreset::Reduced;
        let spec = match preset {
            MotionPreset::Snappy => SpringSpec::new(36.0, 0.92),
            _ => SpringSpec::new(28.0, 0.86),
        };
        self.panel_w.set_target_with(w.clamp(360.0, 660.0), spec, now, animate);
        self.panel_h.set_target_with(h.clamp(520.0, 1080.0), spec, now, animate);
    }

    pub fn snap_settings(&mut self, surface: usize, mode: usize, motion: usize, dock: usize, opacity: f32, sheen: f32) {
        let now = self.now();
        self.surface_idx.set_target(surface as f32, now, false);
        self.mode_idx.set_target(mode as f32, now, false);
        self.motion_idx.set_target(motion as f32, now, false);
        self.dock_idx.set_target(dock as f32, now, false);
        self.glass_opacity.set_target(opacity.clamp(0.52, 0.96), now, false);
        self.glass_sheen.set_target(sheen.clamp(0.0, 1.0), now, false);
    }

    pub fn sample_toggle(&mut self, key: &str, checked: bool, preset: MotionPreset, now: f64) -> f32 {
        let target = if checked { 1.0 } else { 0.0 };
        let entry = self
            .toggle_springs
            .entry(key.to_string())
            .or_insert_with(|| Motion::at(SpringSpec::new(42.0, 0.78), target));
        if (entry.target() - target).abs() > 0.01 {
            entry.set_target(target, now, preset != MotionPreset::Reduced);
        }
        entry.sample(now)
    }

    pub fn any_moving(&self) -> bool {
        self.pill_pull.is_moving()
            || self.width.is_moving()
            || self.height.is_moving()
            || self.content.is_moving()
            || self.tab_index.is_moving()
            || self.tab_fade.is_moving()
            || self.popover.is_moving()
            || self.toast.is_moving()
            || self.celebrate.is_moving()
            || self.pill_flash.is_moving()
            || self.orb_hover.is_moving()
            || self.drag_w.is_moving()
            || self.drag_h.is_moving()
            || self.drag_r.is_moving()
            || self.pill_reveal.is_moving()
            || self.history_reveal.is_moving()
            || self.commit_accordions.values().any(|m| m.is_moving())
            || self.surface_idx.is_moving()
            || self.mode_idx.is_moving()
            || self.motion_idx.is_moving()
            || self.dock_idx.is_moving()
            || self.settings_cat_idx.is_moving()
            || self.glass_opacity.is_moving()
            || self.glass_sheen.is_moving()
            || self.panel_w.is_moving()
            || self.panel_h.is_moving()
            || self.toggle_springs.values().any(|m| m.is_moving())
    }

    pub fn island_moving(&self) -> bool {
        self.width.is_moving()
            || self.height.is_moving()
            || self.content.is_moving()
            || self.panel_w.is_moving()
            || self.panel_h.is_moving()
    }
}
