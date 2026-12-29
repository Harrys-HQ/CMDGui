## CmdGUI v3.0.0 — Ground-Up Rust + GPUI Rewrite

CmdGUI `v3.0.0` is a complete, ground-up rewrite of the application in **100% Rust** and **GPUI (`gpui-kit`)** for Windows—replacing the `v2.x` Tauri + React + WebView2 stack with a single, GPU-accelerated native binary (`24.67 MB` self-contained, zero WebView/Node overhead).

---

### Why We Transitioned from Tauri + WebView2 to Rust + GPUI

1. **Eliminating WebView2 Process & Memory Overhead:**
   In `v2.x`, running a single shell session required `7` OS processes (`cmdgui.exe` + 6 `msedgewebview2.exe` processes), consuming **492.2 MB Working Set RAM** (**548.4 MB** private commit), `199` threads, and `4,407` OS handles. Moving to native Rust + GPUI drops UI/host overhead to **1 process**, **83.8 MB Working Set RAM** (**-83%**), **114.1 MB** private commit (**-79%**), `25` threads (**-87%**), and `1,302` handles (**-70%**).
2. **Zero IPC & Browser Rendering Pipeline:**
   `v2.x` piped terminal output through Tauri JSON IPC -> WebView2 DOM -> `xterm.js` + React state updates. `v3.0.0` renders directly in-process via `portable-pty` -> `vt100` -> a custom **GPUI GPU canvas painter** with measured monospace metrics, bounded PTY channels, and 60Hz / DEC 2026 synchronized-output coalescing—eliminating serialization bottlenecks, React re-render cascades, and WebView2 quirks.
3. **Unified 100% Rust Codebase:**
   Consolidating from `95` mixed TypeScript, CSS, and Rust files (`20,281 LOC`) and Node/Vite build tooling into `6` focused Rust crates (`33` `.rs` files, `13,048 LOC`) delivers faster iteration, stronger compile-time guarantees, and simpler long-term maintenance.
4. **Native Windows 11 Integration:**
   Direct Win32 and DWM API access powers native **Mica / Acrylic / Solid** window backdrops, global **Quake Mode** hotkeys (`RegisterHotKey`), taskbar flash notifications, and **Stay Awake** (`SetThreadExecutionState`) without browser-host workarounds.
5. **Trade-offs & Legacy Archive:**
   - The standalone executable grows from `5.57 MB` to `24.67 MB` because it bundles native GPU rendering with zero dependency on a system WebView2 runtime.
   - `v3.0.0` intentionally focuses on a lean, Windows-native workspace & terminal manager; the `v2.x` Dual-Brain Mission Control Studio panes and experimental Linux PTY support are not part of `v3.0.0`. The full `v2.x` Tauri codebase remains archived on the [`legacy/tauri-v2`](https://github.com/Harrys-HQ/CMDGui/tree/legacy/tauri-v2) branch.

---

### Performance & Resource Comparison (v2.6.3 Tauri vs v3.0.0 GPUI)

Measured side-by-side on Windows with an identical active shell session (app and UI host overhead only, excluding child shell processes):

| Metric | v2.6.3 (Tauri + WebView2) | v3.0.0 (Rust + GPUI) | Improvement |
| :--- | :---: | :---: | :---: |
| **OS Processes (UI + Host)** | `7` (`cmdgui.exe` + 6 WebView2) | `1` (`cmdgui-app.exe`) | **-86%** |
| **Working Set RAM** | `492.2 MB` | `83.8 MB` | **-83%** (~408 MB saved) |
| **Private Memory (Commit)** | `548.4 MB` | `114.1 MB` | **-79%** (~434 MB saved) |
| **OS Threads** | `199` | `25` | **-87%** |
| **OS Handles** | `4,407` | `1,302` | **-70%** |
| **Source Codebase** | `95 files / 20,281 LOC` (TS, CSS, Rust) | `33 files / 13,048 LOC` (100% Rust, 6 crates) | **-36%** |
| **Release Binary Size** | `5.57 MB` (+ system WebView2 runtime) | `24.67 MB` (self-contained, zero browser runtime) | Self-contained |

---

### Complete v3.0.0 Changelog

#### UI, Themes & Windows 11 Integration
- **Arc Studio Layout:** Floating-card workspace UI with collapsible, resizable sidebar and frameless custom title bar (including Win32 `SW_RESTORE` window geometry persistence).
- **Theming & Typography:** 6 UI theme presets, 6 terminal color schemes, live UI font scaling (`12px–22px`), and configurable terminal font family.
- **Windows 11 DWM Backdrops:** Native **Mica**, **Acrylic**, and **Solid** window backdrop modes selectable in Settings.

#### Terminal Engine & Modern AI/TUI CLI Support
- **Custom GPUI Canvas Painter:** Direct GPU rendering with measured monospace cell metrics, live font zoom (`Ctrl+=` / `Ctrl+-` / `Ctrl+0`), and 60Hz / DEC 2026 synchronized-output coalescing over bounded `portable-pty` channels (`32 KiB` reads).
- **Multi-CLI Auto-Discovery & Profiles:** Built-in launcher profiles and detection for `agy`, `claude`, `codex`, `gemini`, `opencode`, `aider`, and custom CLIs.
- **Modern Terminal Protocols:** Bracketed paste, `Shift+Enter` / `Shift+Tab`, DECCKM cursor keys, SGR mouse reporting, alternate-screen scrolling, DA1/DA2 responses, and OSC 10/11 color queries.
- **Safe Per-Pane `YoloResponder`:** Post-parse confirmation prompt matching on trimmed cursor lines with alternate-screen exclusion, row deduplication, and `1500ms` cooldown.
- **Selection, Links & Drag-and-Drop:** Double-click word & triple-click line selection, `Ctrl+Click` URLs and `file:line:col` targets, in-terminal search (`Ctrl+Shift+F`), and drag-and-drop external file path insertion with automatic quoting.

#### Workspace, Tabs & Split Panes
- **Project-Centric Organization:** Drag-to-reorder projects and tabs, 4-state tab status indicators, home-directory default for standalone new tabs (`Ctrl+Shift+T`), and automatic tech-stack & script detection (`package.json`, `Cargo.toml`, Gradle, Python, Go, etc.).
- **Split Panes & Session Restore:** Horizontal/vertical splits with draggable dividers, pane zoom (`Ctrl+Shift+Z`), broadcast input (`Ctrl+Shift+B`), saved layouts, and full session + window geometry restore.

#### Command Palette, Command Blocks & Alerts
- **Unified Command Palette (`Ctrl+Shift+P` / `Ctrl+K`):** Multi-word fuzzy search across Actions, Projects, Scripts, Command History, Tech Stacks, and `.env` Secret Inspector.
- **Warp-Style Command Block Strip:** Tracks recent commands with duration, **Copy**, and **Rerun** actions.
- **Long-Command Alerts:** Completion toast and Windows taskbar flash for commands running `>= 10s`.

#### Integrated Developer Panels
- **File Explorer:** Directory browsing, file/folder creation and deletion, text/image preview, reveal in Explorer, and copy path.
- **Git Manager & Worktrees:** Stage, unstage, commit, pull, push, inline colorized diff viewer, and Git worktree switching/creation with automatic `.env*` and `.worktreeinclude` copying.
- **Live Dev Port Badges:** Background port polling (`:3000–9999`) with clickable `localhost` badges.
- **`.env` Secret Inspector:** Masked environment variable viewer with one-click reveal and copy.

#### Power Controls, Packaging & Updater
- **Quake Mode & Stay Awake:** Global `Ctrl+Alt+\`` Always-on-Top toggle (`RegisterHotKey`) and system sleep prevention (`SetThreadExecutionState`).
- **Release Packaging & Auto-Updater:** NSIS Windows installer (`CmdGUI_3.0.0_x64-setup.exe`), standalone portable binary (`CmdGUI_3.0.0_x64-portable.exe`), and built-in `latest.json` update checker (backwards-compatible with legacy Tauri manifests).

---

### Release Assets & Upgrading

- **`CmdGUI_3.0.0_x64-setup.exe`** — Windows NSIS installer (recommended; installs to `%LOCALAPPDATA%\Programs\CmdGUI` with Start Menu & Desktop shortcuts and uninstaller).
- **`CmdGUI_3.0.0_x64-portable.exe`** — Standalone portable executable (zero installation).
- **`latest.json`** — Updater manifest used by in-app **Check for Updates**.

> **Upgrading from v2.x (Tauri):** Because `v3.0.0` transitions from the Tauri updater format to the native GPUI binary and NSIS installer, please install `CmdGUI_3.0.0_x64-setup.exe` (or run `CmdGUI_3.0.0_x64-portable.exe`) once manually. In-app **Check for Updates** works automatically from `v3.0.0` onward.
