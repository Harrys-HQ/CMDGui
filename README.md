<p align="center">
  <img src="packaging/cmdgui_icon_256.png" alt="CmdGUI" width="96" />
</p>

# CmdGUI

<a href="https://ko-fi.com/B0B21RXKG4"><img src="https://ko-fi.com/img/githubbutton_sm.svg" alt="ko-fi"></a>

**CmdGUI** is a native, GPU-accelerated developer workspace and terminal manager for Windows, rewritten from the ground up in **Rust** and **GPUI** (`gpui-kit`) with **`portable-pty`**, **`vt100`**, and **Windows DWM** integration. No WebView, no Chromium overhead—just a fast native binary built for multi-project CLI workflows.

## Key Features

- **Arc Studio UI & Native Backdrops:** Floating-card layout with 6 theme presets, Windows 11 **Mica / Acrylic / Solid** DWM backdrops, and live UI font scaling (`12px–22px`).
- **Multi-CLI & Modern TUI Protocol Support:** Built-in auto-detection and launcher profiles for `agy`, `claude`, `codex`, `gemini`, `opencode`, `aider`, and custom CLIs, with full bracketed paste, `Shift+Enter`/`Shift+Tab`, DECCKM, SGR mouse, alt-screen scrolling, DA1/DA2, OSC 10/11, DEC 2026 synchronized output, and a safe per-pane `YoloResponder`.
- **Direct GPU Terminal Painter & Ergonomics:** Custom GPUI canvas renderer with measured monospace metrics, configurable font family, live font zoom (`Ctrl+=` / `Ctrl+-` / `Ctrl+0`), double-click word & triple-click line selection, drag-and-drop external file path insertion, and 4-state tab status indicators.
- **Project-Centric Workspace:** Manage multiple repositories from a collapsible, resizable sidebar with drag-to-reorder projects and automatic tech-stack & script detection (`package.json`, `Cargo.toml`, Gradle, Python, Go, etc.).
- **Multi-Tab & Draggable Split Panes:** Horizontal/vertical splits with draggable dividers, pane zoom (`Ctrl+Shift+Z`), broadcast input (`Ctrl+Shift+B`), drag-to-reorder tabs, and full session + window geometry restore.
- **Unified Command Palette (`Ctrl+Shift+P` / `Ctrl+K`):** Multi-word fuzzy search across Actions, Projects, Scripts, Command History, Tech Stacks, and `.env` inspection.
- **Warp-Style Command Block Strip & Alerts:** Tracks recent commands with duration, Copy, and Rerun actions, plus a completion toast and taskbar flash for long-running commands (`>= 10s`).
- **Developer Panels:**
  - **File Explorer:** Browse, create, delete, reveal in Explorer, and copy paths.
  - **Git Manager & Worktrees:** Stage, unstage, commit, pull, push, switch worktrees (with auto-copy of `.env*` / `.worktreeinclude`), and inspect colorized inline diffs.
  - **Live Dev Port Badges:** Background polling (`:3000–9999`) with clickable `localhost` badges.
  - **`.env` Secret Inspector:** Masked environment variable viewer with one-click reveal and copy.
- **Quake Mode, YOLO Mode & Stay Awake:** Global `Ctrl+Alt+\`` Always-on-Top toggle, configurable auto-response prompts, system sleep prevention, and built-in update checking.

<details>
<summary><strong>FAQ: How is this different from Windows Terminal?</strong></summary>

- **CmdGUI (Project-Centric):** Acts as a **Workspace Manager** organized around your active repositories, scripts, Git status, files, and listening ports—like VS Code's terminal & sidebar detached into a lightweight native command center.
- **Windows Terminal (Shell-Centric):** Organizes around shell profiles rather than project folders, with no built-in project sidebar, script launcher, Git diff viewer, or port monitor.

</details>

## Tech Stack

- **Language:** Rust (Edition 2024)
- **UI & GPU Rendering:** GPUI (`gpui-kit`)
- **Terminal Emulation:** Windows ConPTY (`portable-pty`) + `vt100`
- **Platform Integration:** Windows 11 DWM (`Mica` / `Acrylic`), Win32 Global Hotkeys (`RegisterHotKey`), `SetThreadExecutionState` (Stay Awake)
- **Packaging:** NSIS (`CmdGUI_<version>_x64-setup.exe`) + standalone portable binary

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

This runs `cargo test --workspace`, compiles the release binary with LTO + strip, outputs the portable executable (`dist/CmdGUI_<version>_x64-portable.exe`), builds the NSIS installer (`dist/CmdGUI_<version>_x64-setup.exe`), and generates `dist/latest.json`.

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

## Workspace Crates

- `crates/app` — Windows desktop entrypoint, embedded icon/resources, single-instance & frameless window lifecycle
- `crates/workspace` — Activity Bar, resizable sidebar, split-pane tree, Command Palette, Command Block Strip, and keybindings
- `crates/terminal` — Windows ConPTY (`portable-pty`) + `vt100` renderer, mouse selection, `Ctrl+Click` URLs, search, YOLO auto-responder, and 6 terminal color schemes
- `crates/panels` — Project stack/script detection, File Explorer, Git & Worktree manager with inline diff, Listening Port monitor, and `.env` inspector
- `crates/settings` — JSON `ConfigStore`, `HistoryStore`, 6 UI theme presets, Windows DWM backdrop & Quake Mode hooks, 5-tab Settings dialog, and `UpdateManifest` checker
- `crates/shared` — Domain contracts (`Project`, `WorkspaceTab`, `PaneId`, `ShellKind`, `AppSettings`, `AppConfig`, `SavedLayout`, `CommandHistoryEntry`)
