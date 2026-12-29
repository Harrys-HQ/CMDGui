## Release CmdGUI v3.0.0

**Ground-Up Rust + GPUI Rewrite**

CmdGUI `v3.0.0` replaces the Tauri + React + WebView2 stack with a pure **Rust + GPUI (`gpui-kit`)** native desktop application for Windows (~24.7 MB single binary, zero WebView/Node overhead).

### Highlights
- **Arc Studio UI & Windows 11 Backdrops:** Floating-card layout with 6 UI themes, 6 terminal color schemes, live UI font scaling (`12px–22px`), and Windows 11 DWM **Mica / Acrylic / Solid** window backdrops.
- **Project-Centric Workspace:** Drag-to-reorder projects and tabs, resizable sidebar, automatic tech-stack & script detection, draggable split-pane dividers, pane zoom, broadcast mode, and automatic session + window geometry restore.
- **Unified Command Palette (`Ctrl+Shift+P` / `Ctrl+K`):** Multi-word search across Actions, Projects, Scripts, History, Stacks, and `.env` Secret Inspector.
- **Warp-Style Command Block Strip & Alerts:** Tracks recent commands with duration, Copy, and Rerun actions, plus a completion toast and taskbar flash for commands running `>= 10s`.
- **Live Dev Tools:** Background port polling (`:3000–9999`) with clickable `localhost` badges, inline colorized Git Diff & Worktree manager, and masked `.env` Secret Inspector.
- **Multi-CLI & Modern TUI Protocol Support:** Built-in auto-detection and launcher profiles for `agy`, `claude`, `codex`, `gemini`, `opencode`, `aider`, and custom CLIs, with full bracketed paste, `Shift+Enter`/`Shift+Tab`, DECCKM, SGR mouse, alt-screen scrolling, DA1/DA2, OSC 10/11, DEC 2026 synchronized output, and a safe per-pane `YoloResponder`.
- **Direct GPU Terminal Painter & Ergonomics:** Custom GPUI canvas renderer with measured monospace metrics, configurable font family, live font zoom (`Ctrl+=` / `Ctrl+-` / `Ctrl+0`), double-click word & triple-click line selection, drag-and-drop external file path insertion, 4-state tab status indicators, and auto-copy of `.env*` / `.worktreeinclude` on Git worktree creation.
- **Quake Mode & Power Controls:** Global `Ctrl+Alt+\`` Always-on-Top toggle, YOLO auto-responder, Stay Awake, and built-in `latest.json` update checker.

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

### Architecture & Trade-offs

- **Zero IPC / WebView2 Overhead:** Direct in-process `portable-pty` -> `vt100` -> GPUI GPU rendering replaces the Tauri JSON IPC + WebView2 + `xterm.js` pipeline, eliminating WebView2 quirks and React re-render cascades.
- **Intentional Scope Changes:** `v3.0.0` focuses on a lean, Windows-native terminal and workspace manager; the `v2.x` Dual-Brain Mission Control Studio / AI orchestration panes and experimental Linux PTY support are not part of `v3.0.0`.

> **Upgrading from v2.x (Tauri):** Because `v3.0.0` transitions from the Tauri updater format to the native GPUI binary and NSIS installer, please install `CmdGUI_3.0.0_x64-setup.exe` (or run `CmdGUI_3.0.0_x64-portable.exe`) once manually. In-app **Check for Updates** works automatically from `v3.0.0` onward.
