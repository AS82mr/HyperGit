<div align="center">

<img src="assets/banner.png" alt="HyperGit — Source Control Sidebar for rustyfiles" width="100%" />

<br />

[![Release](https://img.shields.io/github/v/release/AS82mr/HyperGit?style=flat-square&color=00B7C3&label=release)](https://github.com/AS82mr/HyperGit/releases/latest)
[![Platform](https://img.shields.io/badge/platform-windows--x64%20%7C%20arm64-1e293b?style=flat-square)](https://github.com/AS82mr/HyperGit/releases)
[![License](https://img.shields.io/badge/license-MIT-334155?style=flat-square)](LICENSE)

**A standalone Git source control sidebar that follows your active folder and look in rustyfiles.**  
Review and stage changes, inspect diffs without losing your scroll, commit, push, roll back single files from older commits, publish new repos to GitHub, and organize multiple projects — tucked neatly at the edge of your screen until you need it.

</div>

---

## Showcase Demo

<div align="center">
  <img src="assets/hypergit-demo.gif" alt="HyperGit Showcase Demo" width="720" />
</div>

> Covers live hover-to-expand, staging, commit celebration, History accordion + scroll-locked Hold-to-Preview diff, HyperGlass/themes + 6-token HSV Theme Studio, 4-way drag &amp; drop (Right Pill → Floating Orb → Top Dock), Repo Organizer, and the Guided Publish to GitHub wizard.

---

## Features

### Guided Publish to GitHub &amp; Repo Organizer
Start a project locally with `git init` and click **`Publish`** right from the top bar, Changes banner, or commit strip. The centered wizard opens GitHub's new-repo page in one click, auto-detects your stack for starter `.gitignore` / `README.md` / `LICENSE` (never overwrites existing files), flags `.env`, keys, and `>50 MB` files before you push, and links &amp; pushes in one step. Inside the **Repositories** popover, search live, pin favorites with **★ Stars**, filter by **`All` / `★ Starred` / `Work` / `Personal` / `OSS`**, and cycle group tags per repo.

<div align="center">
  <img src="assets/publish-and-organizer.png" alt="Guided Publish to GitHub wizard and Repo Organizer" width="96%" />
</div>

### 11-Language Interface &amp; Multi-Line Commits
Choose **`Auto (RustyFiles)`** (following `look.json` / `--lang`) or pick from **11 built-in languages** — English, Korean, Spanish, French, German, Simplified Chinese, Japanese, Portuguese, Turkish, Russian, and Hungarian — right inside **Settings › Behavior › Language** with live placeholder updates (special thanks to `@scarlel96-design` in [#2](https://github.com/AS82mr/HyperGit/pull/2) for Korean and `@sDominik01` in [#5](https://github.com/AS82mr/HyperGit/pull/5) for Hungarian). On the Changes tab, toggle **`Body`** beside `Amend` (or paste multi-line text) to write full subject + bulleted commit messages with a `72`-char hint, committed cleanly via `git commit -F -`.

### Categorized Settings, Scaling &amp; Custom Fonts
Settings are cleanly split into **`Appearance`**, **`Behavior`**, and **`System`** with independent scroll memory across collapse/expand and tab switches. Adjust **Font Size** (`80%`–`150%`), **Panel Width** (`360`–`660 px`), and **Panel Height** (`520`–`1080 px`) with zero-flicker live spring animation, and pick any installed Windows font directly inside **Display &amp; Typography**.

### History Accordion, Per-File Revert &amp; Pinnable Hold-to-Preview Diff
Click any commit to expand its changed files inline (no double scrollbars), revert a single file from an older commit (left unstaged for review) or the whole commit, or click any hash to open it in your browser. **Hold left-click on any `Diff` button** to pop open a centered diff viewer — move your cursor onto the popup to **automatically pin it**, scroll freely, click any line or **`Copy`** (`Ctrl+C`) to copy text, and close via `Esc`, `×`, or the optional **Auto-unpin diff when cursor leaves** toggle in Settings.

<div align="center">
  <img src="assets/history-hold-diff.png" alt="History commit accordion with center-screen hold-to-preview diff" width="96%" />
</div>

### Live rustyfiles Look Sync &amp; HyperGlass (`rf-glass`)
Out of the box, HyperGit reads `look.json` (from `RUSTYFILES_LOOK` or two folders above the executable) on launch and watches it live while running:
- **Themes &amp; colors:** `light`, `dark`, and opaque `black`, plus every palette color and accent
- **Typography:** interface font family and `text_percent` scaling (`87%`–`125%`)
- **Materials:** `mica`, `mica_alt`, `acrylic`, `solid`, and **HyperGlass** (`glass`) via rustyfiles' `rf-glass` crate (with automatic Acrylic/Solid fallback if unavailable). Surface finishes: `HyperGlass`, `Liquid`, `Obsidian`, `Solid`, and `OLED`.
- **Standalone fallback:** when run without rustyfiles, falls back to the Windows system theme or your own standalone themes &amp; 6-token HSV **Theme Studio** (`%APPDATA%\hypergit\themes\`)

<div align="center">
  <img src="assets/themes-studio.png" alt="Pitch Black theme and 6-token visual HSV Theme Studio" width="92%" />
</div>

### Live `dcIslands` Hub Sync (Optional Companion Integration)
When [dcIslands](https://github.com/AS82mr/dcIslands) is running alongside HyperGit, HyperGit automatically registers over localhost loopback (`127.0.0.1`, protocol v1) to stream your active repo/branch/dirty badge and forward commit, push, and error toast notifications. Toggle **Sync with dcIslands Hub** anytime inside **Settings › Behavior** (with live connected status).

### 4-Way Drag &amp; Drop, Invisible Auto-Hide &amp; Pure Black Notch
Grab the pill/orb or header grip handle and drag across single, ultrawide, or multi-monitor setups. Snap flush to **Top**, **Right**, or **Left** — or drop mid-screen as a **Floating Circle Orb**. Enable **Auto-hide edge capsule** (or **`Hide completely (no edge line)`**) or toggle **Pure black notch island** for a borderless `#000000` pill with minimal indicators only.

<div align="center">
  <img src="assets/notch-and-orb.png" alt="Pure Black Notch, Floating Circle Orb, and Right Edge Capsule" width="96%" />
</div>

---

## Privacy, Network &amp; External Changes

- **No telemetry, no background network calls, no self-updater:** updates are managed by rustyfiles (**Settings › Add-ons**).
- **Network usage:** strictly user-triggered `git.exe` operations (`fetch`, `pull`, `push`, `ls-remote`) and user-triggered Git Credential Manager OAuth sign-in when linking a GitHub account. Optional [dcIslands](https://github.com/AS82mr/dcIslands) Hub sync uses localhost loopback (`127.0.0.1`) only and can be toggled off in Settings.
- **Disk &amp; registry:** settings and custom themes stay in `%APPDATA%\hypergit\`. **Start with Windows** (`HKCU\Software\Microsoft\Windows\CurrentVersion\Run\HyperGitNative`) is **off by default** and removed automatically when `--uninstall` is run before removal.

---

## Install

Install from **rustyfiles › Settings › Add-ons**, or download the CI-built zip from [Releases](https://github.com/AS82mr/HyperGit/releases/latest) (all official releases are built and published from `vX.Y.Z` tags by GitHub Actions).

Optional CLI flags (unknown arguments are ignored quietly):
```powershell
hypergit.exe --theme <system|light|dark|black> --lang <code>
hypergit.exe --path "C:\path\to\repo" --show
hypergit.exe --accounts
hypergit.exe --hidden
hypergit.exe --config "C:\path\to\custom-config.json"
hypergit.exe --version
hypergit.exe --uninstall
```

## Shortcuts &amp; Controls

| Action | Shortcut / Gesture |
| :--- | :--- |
| Expand docked island | Hover edge pill (`Right` / `Left` / `Top`) or click |
| Expand floating orb | Click circle (hover glows) |
| Move / snap anywhere | Drag collapsed pill/orb or header grip handle |
| Hold-to-preview &amp; pin diff | Hold LMB on **Diff** eye button + scroll wheel; hover popup to pin (`Copy` / click line / `Ctrl+C`, `Esc` to close) |
| Multi-line commit body | Click **`Body`** next to `Amend` (or paste multi-line text into Subject) |
| Open commit on web | Click commit hash badge or external-link icon |
| Toggle from anywhere | `Ctrl + Alt + G` |
| Close popover / diff / collapse | `Esc` |
| Quick Commit | `Ctrl + Enter` |
| Commit &amp; Push | `Ctrl + Shift + Enter` |

## Build from Source

Requires Rust (`stable-x86_64-pc-windows-msvc`), MSVC build tools + Windows SDK `10.0.26100` (DirectX 11 shader compilation), and Git for Windows:

```powershell
cd hypergit-rs
cargo build --release --locked
```

## License

[MIT](LICENSE) © 2026 AS82mr
