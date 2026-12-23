# HyperGit

A **240 Hz native Rust + GPUI (`rf-gpui` DirectX 11)** Dynamic Island Source Control companion add-on for **[RustyFiles](https://github.com/gelenmedya/rustyfiles)**.

Runs completely standalone alongside RustyFiles — zero fork needed — docking smoothly on any edge of your monitor or floating as a compact circular mini-island on ultrawide/4K displays.

---

## Highlights

- **Butter-Smooth 240 Hz Dynamic Island Motion**
  - Built on RustyFiles' own [`gelenmedya/rf-gpui`](https://github.com/gelenmedya/rf-gpui) DirectX 11 engine with unthrottled display-rate rendering (`inactive_frame_interval: None`).
  - **Closed-form analytic damped springs** (`src/spring.rs`) — identical silky physics at 60 / 144 / 240 Hz with velocity-preserving mid-flight reversals.
  - Staggered horizontal bloom + vertical liquid stretch, magnetic edge pull, sliding segmented tabs with directional crossfades, animated slide-over diff drawer, virtualized `uniform_list` file scrolling, and crisp bundled Lucide SVG icons.
  - Zero invisible 1px Windows 11 DWM border (`WS_POPUP`, `DWMWA_BORDER_COLOR = NONE`, `DWMWA_NCRENDERING_POLICY = DISABLED`, tight `SetWindowRgn` click-through mask).
- **Drag & Drop Anywhere + Magnetic Edge Snapping**
  - Grab the **collapsed pill/circle** or the **6-dot header grip** and drag anywhere across single, ultrawide, or multi-monitor setups:
    - **Right Edge** (`0 px` flush vertical capsule, hover to expand)
    - **Left Edge** (`0 px` flush vertical capsule, hover to expand)
    - **Top Edge** (`0 px` flush horizontal Dynamic Island notch, hover to expand)
    - **Floating Circle** (compact `56×56` orb anywhere mid-screen — hover glows, click expands, drag moves/snaps!)
  - Live directional snap preview (`SNAP L` / `SNAP R` / `TOP` / `FLOAT`) and persistent placement across restarts.
- **Rewarding Push & Commit Notifications**
  - Spring-bounced floating banners with distinct `Commit`, `CleanTree`, `Push`, `Success`, `Info`, and `Error` states.
  - Radiating pulse halo ring, 10-particle radial sparkle burst, live shrinking countdown progress bar, and an emerald pulse flash on the collapsed pill/orb.
- **Live RustyFiles Folder & Theme Sync**
  - Automatically tracks the active folder viewed in RustyFiles (`rustyfiles.exe` window title + `%LOCALAPPDATA%\rustyfiles\folder_history.json`).
  - Live-watches `%APPDATA%\rustyfiles\settings.toml` (`theme`, `theme_folder`, `accent_color`, `font`) and parses full `[dark]`/`[light]` palettes from installed RustyFiles theme packs (`%APPDATA%\rustyfiles\themes\*\theme.toml`).
  - Settings include **Auto / Dark / Light**, full **Background Material** parity (`Auto (RF)`, `Mica`, `Mica Alt`, `Acrylic`, `Solid`, `HyperGlass`, `OLED Black`), **Pure Black Notch Island** toggle (MacBook-style `#000000`, zero edges, minimal indicators only), installed theme pack swatches, **Match RustyFiles UI Font**, and **Animation Feel** (`Dynamic Island` / `Snappy` / `Reduced`).
- **Full VS Code–Style Source Control**
  - Merge Conflicts, Staged, Unstaged, and Untracked sections
  - Stage / Unstage / Discard individual files or in bulk (with optional confirmation)
  - Quick Commit, Amend, Commit & Push (`Ctrl+Enter` / `Ctrl+Shift+Enter`), Pull, Push (auto `--set-upstream`), Fetch, Undo Last Commit
  - Syntax-colored slide-over Diff Viewer (including untracked files)
  - Branch switcher & creator, recent commit history, Stash push/pop/drop, and 1-click `git init`
- **Solid GitHub Account Linking (Zero Password Prompts)**
  - Uses **Git Credential Manager** (Windows Credential Manager encrypted vault) — never writes plaintext credentials.
  - Detects when `credential.helper=store` overrides GCM and offers a 1-click **Use Secure Vault** switch + plaintext `~/.git-credentials` archiver.
  - Browser OAuth login, multi-account default or per-repo binding, direct-to-vault PAT entry, non-interactive **Test Auth** (`git ls-remote`), SSH key detection & **Test SSH**, 1-click **SSH → HTTPS** converter, and commit identity editor.

---

## Install (Prebuilt Binary)

1. Download **`hypergit-0.6.0-x64.zip`** (or `hypergit.exe`) from the [Releases](https://github.com/AS82mr/HyperGit/releases) page.
2. Verify the SHA-256 checksum against `SHA256SUMS.txt` if desired.
3. Run `hypergit.exe` (single-instance, ~36 MB RAM, zero console window).
4. Optional launch flags:
   ```powershell
   hypergit.exe --path "C:\path\to\repo" --show
   hypergit.exe --accounts
   hypergit.exe --hidden
   ```

## Shortcuts & Controls

| Action | Shortcut / Gesture |
| :--- | :--- |
| Expand docked island | Hover edge pill (`Right` / `Left` / `Top`) or click |
| Expand floating orb | Click circle (hover glows) |
| Move / snap anywhere | Drag collapsed pill/circle or header grip handle |
| Toggle from anywhere | `Ctrl + Alt + G` |
| Close popover / diff / collapse | `Esc` |
| Quick Commit | `Ctrl + Enter` |
| Commit & Push | `Ctrl + Shift + Enter` |

## Build from Source

Requires Rust (`stable-x86_64-pc-windows-msvc`), MSVC build tools + Windows SDK `10.0.26100` (for `d3dcompiler_47` / DirectX 11 shaders), and Git for Windows:

```powershell
cd hypergit-rs
cargo build --release
```

Output binary: `hypergit-rs/target/release/hypergit.exe`.
(Or use `hypergit-rs/build.ps1 -Mode release` if using a portable LLVM + `xwin` toolchain.)

## RustyFiles Add-on Integration

See [`addon-manifest.json`](addon-manifest.json) for proposed `addons.json` metadata (`--path {folder} --show`, `git_repo` context, and `%APPDATA%\rustyfiles\settings.toml` theme sync).

## License

[MIT](LICENSE) © 2026 AS82mr
