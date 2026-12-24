<div align="center">

<img src="assets/banner.png" alt="HyperGit — Dynamic Island Source Control for RustyFiles" width="100%" />

<br />

[![Release](https://img.shields.io/github/v/release/AS82mr/HyperGit?style=flat-square&color=00B7C3&label=release)](https://github.com/AS82mr/HyperGit/releases/latest)
[![Platform](https://img.shields.io/badge/platform-windows--x64-1e293b?style=flat-square)](https://github.com/AS82mr/HyperGit/releases)
[![License](https://img.shields.io/badge/license-MIT-334155?style=flat-square)](LICENSE)

**A standalone Git source control sidebar that follows your active folder in RustyFiles.**  
Review and stage changes, inspect diffs without losing your scroll, commit, push, roll back single files from older commits, publish new repos to GitHub, and organize multiple projects — tucked neatly at the edge of your screen until you need it.

</div>

---

## Hero Preview

<div align="center">
  <img src="assets/hero-changes.png" alt="HyperGit expanded Source Control sidebar, centered" width="680" />
</div>

---

## Showcases

### Guided Publish to GitHub &amp; Repo Organizer
Start a project locally with `git init` and click **`Publish`** right from the top bar, Changes banner, or commit strip — no digging through menus. The centered wizard opens GitHub's new-repo page in one click, auto-detects your stack for starter `.gitignore` / `README.md` / `LICENSE` (never overwrites existing files), flags `.env`, keys, and `>50 MB` files before you push, and links &amp; pushes in one step. Inside the **Repositories** popover, search live, pin favorites with **★ Stars**, filter by **`All` / `★ Starred` / `Work` / `Personal` / `OSS`**, and cycle group tags per repo.

<div align="center">
  <img src="assets/publish-and-organizer.png" alt="Guided Publish to GitHub wizard and Repo Organizer" width="96%" />
</div>

### History Accordion, Per-File Revert &amp; Scroll-Locked Hold-to-Preview Diff
Click any commit to expand its changed files inline (no double scrollbars), revert a single file from an older commit (left unstaged for review) or the whole commit, or click any hash to open it in your browser. **Hold left-click on any `Diff` button** to pop open a centered diff viewer — the History scrollbar locks while you scroll inside the preview, and releasing closes it.

<div align="center">
  <img src="assets/history-hold-diff.png" alt="History commit accordion with center-screen hold-to-preview diff" width="96%" />
</div>

### Liquid Glass Surface &amp; Responsive Controls
Choose between 5 distinct surface styles (**`Liquid`**, `Obsidian`, `Tint`, `Solid`, `OLED`) with live **Glass Opacity** and **Refraction Sheen** sliders, sliding pill controls across tabs and settings, and instant spring transitions throughout.

<div align="center">
  <img src="assets/liquid-glass.png" alt="HyperGit Liquid Glass surface with magnifier sliders" width="520" />
</div>

### Non-Destructive RustyFiles Sync &amp; 6-Token HSV Theme Studio
Toggle **`Sync with RustyFiles`** to mirror Dark/Light/System mode, installed theme packs, accent color, and UI font — toggling it back off cleanly restores your previous standalone theme. Or build your own theme from scratch with the **6-token visual HSV color picker** (`Accent`, `Window`, `Card`, `Input`, `Text`, `Border`), quick swatches, 1-click **`Harmonize`**, and a **Live 6-Token Preview** saved as editable `theme.toml` files in `%APPDATA%\hypergit\themes\`.

<div align="center">
  <img src="assets/themes-studio.png" alt="Yellow and Black Pitch Black theme and 6-token visual HSV Theme Studio" width="92%" />
</div>

### Invisible Auto-Hide &amp; Built-In Auto-Updater
Enable **Auto-hide edge capsule** to tuck the docked pill away until your cursor reaches that monitor's edge — or turn on the **`Hide completely (no edge line)`** sub-toggle for zero visible pixels until hovered (or toggled with `Ctrl+Alt+G`). Check for **Stable** or **Beta** updates right in **Settings → Updates**, with SHA-256 verification and atomic restarts that keep all your themes, fonts, and settings intact.

<div align="center">
  <img src="assets/updates-and-autohide.png" alt="Invisible auto-hide sub-toggle and built-in updater in Settings" width="92%" />
</div>

### 4-Way Drag &amp; Drop &amp; Pure Black Notch
Grab the pill/orb or header grip handle and drag across single, ultrawide, or multi-monitor setups. Snap flush to **Top**, **Right**, or **Left** — or drop mid-screen as a **Floating Circle Orb**. Toggle **Pure black notch island** for a borderless `#000000` pill with minimal indicators only.

<div align="center">
  <img src="assets/notch-and-orb.png" alt="Pure Black Notch, Floating Circle Orb, and Right Edge Capsule" width="96%" />
</div>

---

## Use Cases

| Workflow | How HyperGit Helps |
| :--- | :--- |
| **Quick commit &amp; push** | Hover your edge pill (or press `Ctrl+Alt+G`), write a message, hit `Ctrl+Shift+Enter` — stage, commit, and push without leaving your editor or RustyFiles. |
| **Publish a new folder to GitHub** | Click **Publish** on any local/unlinked folder — 1-click GitHub new-repo link, auto-detected `.gitignore` / `README.md` / `LICENSE` (never overwrites), `.env` &amp; `>50 MB` safety warnings, and one-click `Link & Push`. |
| **Surgical rollback of one file** | Open **History**, expand an older commit, hold **Diff** to inspect &amp; scroll, then hit **Undo** on just that file without touching the rest of the commit. |
| **Organize many repositories** | Search live across repos, pin favorites with **★ Stars**, filter by **`Work` / `Personal` / `OSS`**, and switch tabs seamlessly with instant state sync. |
| **Multi-account GitHub sign-in** | Sign in once via encrypted Windows Credential Manager OAuth and bind different GitHub accounts per repository — no password re-prompts. |
| **Zero-alt-tab code review** | Click any commit hash or external-link icon to open that commit on GitHub, GitLab, Bitbucket, Codeberg, Gitea, or Forgejo. |
| **Stay out of the way** | Dock flush on Right, Left, or Top, float as a mini orb on ultrawide displays, or enable **completely invisible auto-hide**. |

---

## Install (Prebuilt Binary)

1. Download **`hypergit-1.0.3-x64.zip`** (or `hypergit.exe`) from [Releases](https://github.com/AS82mr/HyperGit/releases/latest).
2. Optional: verify the SHA-256 hash against `SHA256SUMS.txt`.
3. Launch `hypergit.exe` (single-instance, zero console window). Future updates install directly from **Settings → Updates** (with optional auto-update &amp; beta channel) without losing your settings, themes, or fonts.
4. Optional CLI flags:
   ```powershell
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
| Hold-to-preview diff | Hold LMB on **Diff** eye button + scroll wheel (panel scroll locks); release to close |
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

See [`addon-manifest.json`](addon-manifest.json) for `addons.json` metadata (`--path {folder} --show`, `--uninstall`, icon, `git_repo` context, and `%APPDATA%\rustyfiles\settings.toml` theme sync).

## License

[MIT](LICENSE) © 2026 AS82mr
