<div align="center">

# HyperGit

**A 240 Hz native Rust + DirectX 11 Dynamic Island Source Control add-on for [RustyFiles](https://github.com/gelenmedya/rustyfiles).**

Standalone, borderless, spring-animated Git workflow that snaps flush to any monitor edge — or floats as a minimal orb on ultrawide and 4K displays.

[![Release](https://img.shields.io/github/v/release/AS82mr/HyperGit?style=flat-square&color=00B7C3&label=release)](https://github.com/AS82mr/HyperGit/releases/latest)
[![Platform](https://img.shields.io/badge/platform-windows--x64-1e293b?style=flat-square)](https://github.com/AS82mr/HyperGit/releases)
[![Engine](https://img.shields.io/badge/UI-rf--gpui%20%C2%B7%20DX11%20%C2%B7%20240Hz-0e7490?style=flat-square)](https://github.com/gelenmedya/rf-gpui)
[![License](https://img.shields.io/badge/license-MIT-334155?style=flat-square)](LICENSE)

<br />

<img src="assets/hero-changes.png" alt="HyperGit expanded Source Control sidebar" width="420" />

</div>

---

## Showcase

<table>
  <tr>
    <td align="center" width="58%">
      <img src="assets/history-hold-diff.png" alt="History commit accordion with center-screen hold-to-preview diff" /><br />
      <sub><b>History Accordion & Hold-to-Preview Diff</b> — Expand any older commit, revert a single file, click hashes to open on the web, or hold <b>Diff</b> to inspect &amp; scroll center-screen.</sub>
    </td>
    <td align="center" width="42%">
      <img src="assets/themes-studio.png" alt="Appearance, Honest Surface Styles & Custom Theme Studio" /><br />
      <sub><b>Theme Sync &amp; Custom Theme Studio</b> — Mirror RustyFiles theme packs or run completely standalone with built-in presets, custom <code>theme.toml</code> themes, and 5 honest surface finishes.</sub>
    </td>
  </tr>
  <tr>
    <td align="center" colspan="2">
      <img src="assets/notch-and-orb.png" alt="Pure Black MacBook Notch, Floating Circle Orb, and Right Edge Capsule" width="94%" /><br />
      <sub><b>4-Mode Drag &amp; Snap</b> — Dock flush to the <b>Top</b> (MacBook-style Pure Black Notch), <b>Right</b>, <b>Left</b>, or drop mid-screen as a <b>Floating Circle Orb</b>.</sub>
    </td>
  </tr>
</table>

---

## What's Inside

### Butter-Smooth 240 Hz Dynamic Island Motion
- Powered by RustyFiles' own [`rf-gpui`](https://github.com/gelenmedya/rf-gpui) DirectX 11 renderer with unthrottled display-rate frames (`inactive_frame_interval: None`).
- **Closed-form analytic damped springs** (`src/spring.rs`) — identical fluid physics across 60 / 144 / 240 Hz with velocity-preserving mid-flight reversals.
- Zero invisible Windows 11 DWM border (`WS_POPUP`, `DWMWA_BORDER_COLOR = NONE`, `DWMWA_NCRENDERING_POLICY = DISABLED`, tight `SetWindowRgn` click-through mask), razor-clean rounded corners with zero edge bleed.
- Virtualized `uniform_list` file list stays instant even on repos with thousands of modified files.
- Celebratory `Commit`, `CleanTree`, and `Push` notifications with expanding pulse halo, radial sparkle burst, shrinking countdown bar, and a pill flash.

### History Inspector, Per-File Revert & Hold-to-Preview Diff
- **Click any commit** to smoothly slide down an accordion listing every file added, modified, deleted, or renamed in that commit.
- **Per-file revert** (`Undo`) surgically undoes just that file's changes from an older commit into your working tree (left unstaged so you can review before committing) — or revert the entire commit from the accordion header.
- **Hold-to-Preview center-screen diff**: hold left-click on any `Diff` eye button (in History or Changes) to bloom open a centered non-activating diff viewer; **roll the scroll wheel** while holding to inspect up &amp; down; **release the mouse button** anywhere on screen to smoothly close it.
- **Click any commit hash or external-link icon** to open that exact commit in your default browser (GitHub, GitLab, Bitbucket, Codeberg, Gitea, and Forgejo HTTPS &amp; SSH remotes supported).

### 4-Way Drag &amp; Drop + Pure Black Notch
- Grab the collapsed pill/orb or the header grip handle and drag across single, ultrawide, or multi-monitor setups:
  - **Right / Left Edge** — `0 px` flush vertical capsule (hover to expand)
  - **Top Edge** — `0 px` flush horizontal Dynamic Island notch (hover to expand)
  - **Floating Circle** — compact orb anywhere mid-screen (hover glows, click expands, drag moves/snaps)
- Toggle **Pure Black Notch Island** for a `#000000` MacBook-style pill with zero borders and minimal indicators only.

### Honest Surface Styles, RustyFiles Theme Sync &amp; Standalone Custom Themes
- **5 distinct HyperGit surface finishes** (no fake copied backdrop names): `Obsidian`, `Frosted`, `Tint`, `Solid`, and `OLED`.
- **Single-switch RustyFiles Sync**: mirrors Dark/Light/System mode, installed theme pack (`%APPDATA%\rustyfiles\themes\*\theme.toml`), accent color, and UI font 1:1 from `%APPDATA%\rustyfiles\settings.toml`.
- **Runs great with or without RustyFiles**: ships with 4 built-in themes (`Default`, `Midnight`, `Amber`, `Emerald`) plus an inline **Custom Theme Studio** that saves editable/shareable `theme.toml` packs to `%APPDATA%\hypergit\themes\`.

### Full Source Control &amp; Encrypted GitHub Sign-In
- Merge Conflicts, Staged, Unstaged, and Untracked sections; stage/unstage/discard individually or in bulk (optional confirm guard).
- Commit, Amend, Commit &amp; Push (`Ctrl+Enter` / `Ctrl+Shift+Enter`), Pull, Push (auto `--set-upstream`), Fetch, Undo Last Commit, branch switcher/creator, stashes, and 1-click `git init`.
- Uses **Git Credential Manager** (Windows Credential Manager encrypted vault) — never stores plaintext passwords. Detects `credential.helper=store` overrides with a 1-click fix, supports browser OAuth, multi-account default or per-repo binding, direct-to-vault PAT entry, non-interactive **Test Auth**, SSH key detection, and 1-click **SSH → HTTPS** conversion.

---

## Install (Prebuilt Binary)

1. Download **`hypergit-0.7.0-x64.zip`** (or `hypergit.exe`) from [Releases](https://github.com/AS82mr/HyperGit/releases/latest).
2. Optional: verify the SHA-256 hash against `SHA256SUMS.txt`.
3. Launch `hypergit.exe` (single-instance, ~36 MB RAM, zero console window).
4. Optional CLI flags:
   ```powershell
   hypergit.exe --path "C:\path\to\repo" --show
   hypergit.exe --accounts
   hypergit.exe --hidden
   ```

## Shortcuts &amp; Controls

| Action | Shortcut / Gesture |
| :--- | :--- |
| Expand docked island | Hover edge pill (`Right` / `Left` / `Top`) or click |
| Expand floating orb | Click circle (hover glows) |
| Move / snap anywhere | Drag collapsed pill/orb or header grip handle |
| Hold-to-preview diff | Hold LMB on **Diff** eye button + scroll wheel; release to close |
| Open commit on web | Click commit hash badge or external-link icon |
| Toggle from anywhere | `Ctrl + Alt + G` |
| Close popover / diff / collapse | `Esc` |
| Quick Commit | `Ctrl + Enter` |
| Commit &amp; Push | `Ctrl + Shift + Enter` |

## Build from Source

Requires Rust (`stable-x86_64-pc-windows-msvc`), MSVC build tools + Windows SDK `10.0.26100` (DirectX 11 shader compilation), and Git for Windows:

```powershell
cd hypergit-rs
cargo build --release
```

Output: `hypergit-rs/target/release/hypergit.exe` (or run `hypergit-rs/build.ps1 -Mode release` when using a portable LLVM + `xwin` toolchain).

## RustyFiles Add-on Integration

See [`addon-manifest.json`](addon-manifest.json) for proposed `addons.json` metadata (`--path {folder} --show`, `git_repo` context, and `%APPDATA%\rustyfiles\settings.toml` theme sync).

## License

[MIT](LICENSE) © 2026 AS82mr
