<p align="center">
  <img src="packaging/cmdgui_icon_256.png" alt="CmdGUI" width="120" />
</p>

<h1 align="center">CmdGUI</h1>

<p align="center">
  <strong>Native GPU-accelerated developer workspace &amp; terminal manager for Windows</strong><br />
  Rewritten from the ground up in <strong>Rust</strong> and <strong>GPUI</strong> (<code>gpui-kit</code>) with <code>portable-pty</code>, <code>vt100</code>, and Windows DWM integration.
</p>

<p align="center">
  <a href="https://github.com/Harrys-HQ/CMDGui/releases"><img src="https://img.shields.io/github/v/release/Harrys-HQ/CMDGui?style=flat-square&color=6366f1" alt="Latest Release" /></a>
  <a href="https://github.com/Harrys-HQ/CMDGui/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/Harrys-HQ/CMDGui/ci.yml?branch=main&style=flat-square&label=CI" alt="CI Status" /></a>
  <img src="https://img.shields.io/badge/platform-Windows%2010%20%2F%2011%20x64-0ea5e9?style=flat-square" alt="Platform: Windows 10 / 11 x64" />
  <img src="https://img.shields.io/badge/stack-Rust%20%2B%20GPUI-f97316?style=flat-square" alt="Stack: Rust + GPUI" />
</p>

<p align="center">
  <a href="#download--install">Download</a> •
  <a href="#key-features">Features</a> •
  <a href="#performance--footprint-v263-tauri-vs-v300-gpui">Benchmarks</a> •
  <a href="#keyboard-shortcuts">Shortcuts</a> •
  <a href="#workspace-architecture">Architecture</a> •
  <a href="#getting-started">Build</a>
</p>

---

**CmdGUI** turns your multi-project CLI workflow into a fast, ~24.7 MB native desktop command center—no WebView, no Chromium, and no Electron/Node overhead.

## Download & Install

Grab the latest Windows x64 binaries from the [**GitHub Releases**](https://github.com/Harrys-HQ/CMDGui/releases) page:

- **Windows Installer (Recommended):** `CmdGUI_3.0.0_x64-setup.exe` — Installs to `%LOCALAPPDATA%\Programs\CmdGUI` with Start Menu & Desktop shortcuts, uninstaller, and in-app update checking.
- **Standalone Portable Binary:** `CmdGUI_3.0.0_x64-portable.exe` — Single self-contained executable; run anywhere with zero installation.

> **Upgrading from v2.x (Tauri)?** Because `v3.0.0` transitions from Tauri to the native Rust + GPUI binary, install `CmdGUI_3.0.0_x64-setup.exe` (or launch the portable `.exe`) once manually. In-app **Check for Updates** works automatically from `v3.0.0` onward. The legacy `v2.x` Tauri codebase remains archived on the [`legacy/tauri-v2`](https://github.com/Harrys-HQ/CMDGui/tree/legacy/tauri-v2) branch.

## Key Features

### Workspace & Native Windows UI
- **Arc Studio UI & DWM Backdrops:** Floating-card layout with 6 UI theme presets, 6 terminal color schemes, live UI font scaling (`12px–22px`), and Windows 11 **Mica / Acrylic / Solid** window backdrops.
- **Project-Centric Sidebar:** Collapsible, resizable sidebar with drag-to-reorder projects and automatic tech-stack & script detection (`package.json`, `Cargo.toml`, Gradle, Python, Go, and more).
- **Multi-Tab & Draggable Split Panes:** Horizontal and vertical splits with draggable dividers, pane zoom (`Ctrl+Shift+Z`), broadcast input (`Ctrl+Shift+B`), drag-to-reorder tabs, 4-state tab status indicators, and full session + window geometry restore.

### Built for Modern AI & TUI CLIs
- **Multi-CLI Auto-Discovery & Launcher:** Built-in profiles and auto-detection for `agy`, `claude`, `codex`, `gemini`, `opencode`, `aider`, and custom CLIs.
- **Full Modern Terminal Protocol Support:** Bracketed paste, `Shift+Enter` / `Shift+Tab`, DECCKM cursor keys, SGR mouse reporting, alternate-screen scrolling, DA1/DA2, OSC 10/11 color queries, and DEC 2026 synchronized output.
- **Safe Per-Pane YOLO Mode:** Configurable auto-responder (`YoloResponder`) evaluated post-parse on trimmed prompt lines with alternate-screen exclusion and cooldown protection.

### Direct GPU Terminal & Ergonomics
- **Custom GPUI Canvas Painter:** Direct GPU rendering with measured monospace metrics, configurable font family, and live font zoom (`Ctrl+=` / `Ctrl+-` / `Ctrl+0`).
- **Fast Navigation & Input:** Double-click word & triple-click line selection, `Ctrl+Click` URLs and file paths (`file:line:col`), and drag-and-drop external file path insertion.
- **Warp-Style Command Block Strip & Alerts:** Tracks recent commands with duration, Copy, and Rerun actions, plus a completion toast and taskbar flash for commands running `>= 10s`.

### Integrated Developer Panels
- **Unified Command Palette (`Ctrl+Shift+P` / `Ctrl+K`):** Multi-word fuzzy search across Actions, Projects, Scripts, Command History, Tech Stacks, and `.env` inspection.
- **File Explorer:** Browse, create, delete, preview, reveal in Explorer, and copy paths.
- **Git Manager & Worktrees:** Stage, unstage, commit, pull, push, switch or create worktrees (with automatic `.env*` & `.worktreeinclude` copying), and inspect colorized inline diffs.
- **Live Dev Port Badges:** Background polling (`:3000–9999`) with clickable `localhost` badges.
- **`.env` Secret Inspector:** Masked environment variable viewer with one-click reveal and copy.
- **Quake Mode & Stay Awake:** Global `Ctrl+Alt+\`` Always-on-Top toggle, system sleep prevention (`SetThreadExecutionState`), and built-in `latest.json` update checker.

<details>
<summary><strong>FAQ: How is CmdGUI different from Windows Terminal?</strong></summary>

- **CmdGUI (Project-Centric):** Acts as a **Workspace Manager** organized around your active repositories, scripts, Git status, files, and listening ports—like VS Code's terminal & sidebar detached into a lightweight native command center.
- **Windows Terminal (Shell-Centric):** Organizes around shell profiles rather than project folders, with no built-in project sidebar, script launcher, Git diff viewer, or port monitor.

</details>

## Performance & Footprint (v2.6.3 Tauri vs v3.0.0 GPUI)

Measured side-by-side on Windows with an identical shell session (app/UI overhead only, excluding child shell workload); the standalone binary grows from `5.57 MB` to `24.67 MB` because it bundles native GPU rendering with zero system WebView2 dependency.

| Metric | v2.6.3 (Tauri + WebView2) | v3.0.0 (Rust + GPUI) | Change |
| :--- | :---: | :---: | :---: |
| **OS Processes (UI + Host)** | `7` | `1` | **-86%** |
| **Working Set RAM** | `492.2 MB` | `83.8 MB` | **-83%** (~408 MB saved) |
| **Private Memory (Commit)** | `548.4 MB` | `114.1 MB` | **-79%** (~434 MB saved) |
| **OS Threads** | `199` | `25` | **-87%** |
| **OS Handles** | `4,407` | `1,302` | **-70%** |
| **Source Codebase** | `95 files / 20,281 LOC` | `33 files / 13,048 LOC` | **-36%** |
| **Release Binary Size** | `5.57 MB` (+ WebView2) | `24.67 MB` (self-contained) | Zero browser runtime |

## Keyboard Shortcuts

| Shortcut | Action |
| :--- | :--- |
| `Ctrl+Shift+P` / `Ctrl+K` | Open Command Palette |
| `Ctrl+Shift+T` | New Terminal Tab (in user home folder) |
| `Ctrl+Shift+W` | Close Active Tab |
| `Ctrl+Shift+D` / `Ctrl+Shift+E` | Split Pane Horizontally / Vertically |
| `Ctrl+Shift+X` | Close Active Pane |
| `Ctrl+Shift+Z` | Toggle Pane Zoom |
| `Ctrl+Shift+B` | Toggle Broadcast Mode |
| `Ctrl+Shift+F` | Find in Terminal |
| `Ctrl+Shift+C` / `Ctrl+Shift+V` | Copy Selection / Paste into Terminal |
| `Ctrl+=` / `Ctrl+-` / `Ctrl+0` | Zoom Terminal Font In / Out / Reset |
| `Ctrl+Tab` / `Ctrl+Shift+Tab` | Next / Previous Tab |
| `Ctrl+1` .. `Ctrl+4` | Switch Sidebar (`Projects`, `Files`, `Git`, `Ports`) |
| `Ctrl+,` | Open Settings |
| `Ctrl+Alt+\`` | Toggle Quake Mode (Global) |

## Workspace Architecture

- **Language & Rendering:** Rust (Edition 2024) + GPUI (`gpui-kit`)
- **Terminal & Platform:** Windows ConPTY (`portable-pty`), `vt100`, Windows 11 DWM (`Mica` / `Acrylic`), Win32 `RegisterHotKey` & `SetThreadExecutionState`

| Crate | Responsibility |
| :--- | :--- |
| `crates/app` | Windows desktop entrypoint, embedded icon/resources, single-instance & frameless window lifecycle |
| `crates/workspace` | Activity Bar, resizable sidebar, split-pane tree, Command Palette, Command Block Strip, and keybindings |
| `crates/terminal` | ConPTY (`portable-pty`) + `vt100` GPU painter, mouse selection, `Ctrl+Click` URLs, search, CLI profiles, and `YoloResponder` |
| `crates/panels` | Project stack/script detection, File Explorer, Git & Worktree manager with inline diff, Port monitor, and `.env` inspector |
| `crates/settings` | JSON `ConfigStore`, `HistoryStore`, 6 UI theme presets, DWM backdrop & Quake Mode hooks, 5-tab Settings dialog, and updater |
| `crates/shared` | Domain contracts (`Project`, `WorkspaceTab`, `PaneId`, `ShellKind`, `CliProfile`, `AppSettings`, `AppConfig`, `SavedLayout`) |

## Getting Started

### Prerequisites

- [Rust](https://rustup.rs/) (stable toolchain)
- [NSIS](https://nsis.sourceforge.io/) (`winget install NSIS.NSIS`) — optional, for building the `.exe` installer

### Development & Testing

```powershell
# Run the app
cargo run -p cmdgui-app

# Run the full workspace test suite
cargo test --workspace
```

### Release Packaging

```powershell
.\scripts\build-release.ps1 -Version "3.0.0"
```

This runs `cargo test --workspace`, compiles the release binary with LTO + strip, outputs `dist/CmdGUI_<version>_x64-portable.exe`, builds `dist/CmdGUI_<version>_x64-setup.exe`, and generates `dist/latest.json`.
