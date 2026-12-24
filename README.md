<div align="center">

<img src="assets/banner.png" alt="HyperGit — 240 Hz Dynamic Island Source Control for RustyFiles" width="100%" />

<br />

[![Release](https://img.shields.io/github/v/release/AS82mr/HyperGit?style=flat-square&color=00B7C3&label=release)](https://github.com/AS82mr/HyperGit/releases/latest)
[![Platform](https://img.shields.io/badge/platform-windows--x64-1e293b?style=flat-square)](https://github.com/AS82mr/HyperGit/releases)
[![Engine](https://img.shields.io/badge/UI-rf--gpui%20%C2%B7%20DX11%20%C2%B7%20240Hz-0e7490?style=flat-square)](https://github.com/gelenmedya/rf-gpui)
[![License](https://img.shields.io/badge/license-MIT-334155?style=flat-square)](LICENSE)

**A standalone, whisper-light Git sidebar companion built on RustyFiles' own DirectX 11 engine.**  
Stage, diff, commit, push, roll back single files from older commits, and customize every pixel — all at a locked **240 Hz** with closed-form spring physics everywhere.

</div>

---

## Hero Preview

<div align="center">
  <img src="assets/hero-changes.png" alt="HyperGit expanded Source Control sidebar, centered" width="680" />
</div>

---

## Showcases

### Liquid Glass Surface &amp; Universal Spring DNA
Every segmented control (`SURFACE STYLE`, `MODE`, `Animation Feel`, `ISLAND POSITION`), the top tab bar, toggle switches (with pixel-perfect iOS thumb glide & elastic squish), popovers, accordions, and crystal droplet sliders run on closed-form damped springs at 240 Hz. Switch to **`Liquid`** for translucent optical glass with live **Glass Opacity** and **Refraction Sheen** magnifier sliders.

<div align="center">
  <img src="assets/liquid-glass.png" alt="HyperGit Liquid Glass surface with magnifier sliders" width="520" />
</div>

### History Accordion, Per-File Revert &amp; Scroll-Locked Hold-to-Preview Diff
Click any commit to expand its changed files, revert a single file from an older commit (left unstaged so you can review it), or click any commit hash to open it in your browser. **Hold left-click on any `Diff` button** to bloom open a centered diff viewer — the History scrollbar **locks completely** while you roll the scroll wheel anywhere over the panel, and releasing closes the preview instantly.

<div align="center">
  <img src="assets/history-hold-diff.png" alt="History commit accordion with center-screen hold-to-preview diff" width="96%" />
</div>

### RustyFiles Theme Sync &amp; Standalone Custom Theme Studio
One clean **`Sync with RustyFiles`** switch mirrors Dark/Light/System mode, installed theme packs, accent color, and UI font — or run **completely standalone** with 5 built-in themes (`Default`, `Pitch Black`, `Midnight`, `Amber`, `Emerald`), **OLED** mode (dark-locked with Light grayed out), and an inline **Custom Theme Studio** that saves editable `theme.toml` files to `%APPDATA%\hypergit\themes\`.

<div align="center">
  <img src="assets/themes-studio.png" alt="Appearance, Honest Surface Styles and Custom Theme Studio" width="92%" />
</div>

### 4-Way Drag &amp; Drop, Auto-Hide &amp; Pure Black MacBook Notch
Grab the pill/orb or header grip handle and drag across single, ultrawide, or multi-monitor setups. Snap flush (`0 px`) to **Top**, **Right**, or **Left** — or drop mid-screen as a **Floating Circle Orb**. Toggle **Pure Black Notch** for a `#000000` borderless island, or enable **Auto-hide edge capsule** (with an optional **`Hide completely (no edge line)`** sub-toggle for zero visible pixels until you touch that monitor's edge or press `Ctrl+Alt+G`).

<div align="center">
  <img src="assets/notch-and-orb.png" alt="Pure Black MacBook Notch, Floating Circle Orb, and Right Edge Capsule" width="96%" />
</div>

---

## Use Cases

| Workflow | How HyperGit Makes It Effortless |
| :--- | :--- |
| **Quick ship while coding** | Hover your edge pill (or press `Ctrl+Alt+G`), type a message, hit `Ctrl+Shift+Enter` — commit, push, sparkle halo, back to work. |
| **Surgical rollback of one file** | Open **History**, click an older commit to expand its accordion, hold **Diff** to inspect &amp; scroll, then hit **Undo** on just that single file without touching the rest of the commit. |
| **Zero-alt-tab code review** | Click any commit hash or external-link icon to jump straight to that commit on GitHub, GitLab, Bitbucket, Codeberg, Gitea, or Forgejo. |
| **Ultrawide / multi-monitor focus** | Dock as a sleek **Top Pure Black Notch** or park a minimal **Floating Circle Orb** wherever your eyes sit naturally. |
| **Multi-account GitHub dev** | Bind a work account to one repo and a personal account to another using encrypted Windows Credential Manager OAuth — zero password prompts. |
| **Guided Publish to GitHub** | Click **Publish** right in the top strip, Changes tab, or Repositories popover on any local/unlinked folder — 1-click GitHub new-repo link, auto-detected `.gitignore` / `README.md` / `LICENSE` (never overwrites), `.env` &amp; `>50 MB` safety scan, and atomic `Link & Push`. |
| **Repo Organizer** | Live search, **`All` / `★ Starred` / `Work` / `Personal` / `OSS`** filter chips, star pinning to float favorites, and clickable group tags inside the Repositories popover. |
| **Standalone (no RustyFiles)** | Runs smoothly on its own with built-in themes (incl. **Yellow + Black Pitch Black**), 5 surface styles (`Liquid`, `Obsidian`, `Tint`, `Solid`, `OLED`), and the **6-token HSV Custom Theme Studio**. |

---

## Install (Prebuilt Binary)

1. Download **`hypergit-1.0.3-x64.zip`** (or `hypergit.exe`) from [Releases](https://github.com/AS82mr/HyperGit/releases/latest).
2. Optional: verify the SHA-256 hash against `SHA256SUMS.txt`.
3. Launch `hypergit.exe` (single-instance, ~36 MB RAM, zero console window). Future updates install right from **Settings → Updates** (with optional auto-update & beta channel) without losing any settings, themes, or fonts.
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
| Hold-to-preview diff | Hold LMB on **Diff** eye button + scroll wheel (panel scroll auto-locks!); release to close |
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

Output binary: `hypergit-rs/target/release/hypergit.exe` (or run `hypergit-rs/build.ps1 -Mode release` when using a portable LLVM + `xwin` toolchain).

## RustyFiles Add-on Integration

See [`addon-manifest.json`](addon-manifest.json) for proposed `addons.json` metadata (`--path {folder} --show`, `git_repo` context, and `%APPDATA%\rustyfiles\settings.toml` theme sync).

## License

[MIT](LICENSE) © 2026 AS82mr
