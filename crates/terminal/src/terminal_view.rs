use cmdgui_shared::{CliProfile, ShellKind, TerminalColorScheme};
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::{
    ActiveTheme as _, Icon, IconName, Sizable as _, WindowExt as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    input::{Input, InputEvent, InputState},
    menu::{ContextMenuExt as _, PopupMenuItem},
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, AppContext as _, AsyncApp, Bounds, ClipboardItem, Context, Entity, FocusHandle, Hsla,
    InteractiveElement as _, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent,
    MouseMoveEvent, ParentElement as _, Pixels, Point, Render, ScrollDelta,
    ScrollEvent, SharedString, Styled as _, Subscription, Task, Window, div, px,
};
use std::num::NonZeroU16;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::cli::resolve_program_in_path;
use crate::colors::{palette_for_scheme, vt_color_to_hsla};
use crate::input::{TerminalInputMode, keystroke_to_bytes_with_mode};
use crate::painter::{
    PaintedRow, PaintedSpan, measure_monospace_cell_width, paint_terminal_rows,
};
use crate::pty::{PtyEvent, PtySession};
use crate::search::{FileTarget, SearchMatch, extract_file_target_at, extract_url_at, find_matches};
use crate::yolo::{YoloResponder, match_auto_response};

const DEFAULT_ROWS: u16 = 30;
const DEFAULT_COLS: u16 = 110;
const CHROME_HEIGHT_PX: f32 = 184.0;
const CANVAS_PADDING_PX: f32 = 24.0;

/// Live 4-state session activity for a terminal pane.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TerminalActivity {
    Blank,
    Running,
    NeedsConfirmation,
    Complete,
}

impl TerminalActivity {
    pub fn label(self) -> &'static str {
        match self {
            Self::Blank => "Blank",
            Self::Running => "RUN",
            Self::NeedsConfirmation => "CONFIRM",
            Self::Complete => "DONE",
        }
    }

    pub fn tooltip(self) -> &'static str {
        match self {
            Self::Blank => "Blank session",
            Self::Running => "Running...",
            Self::NeedsConfirmation => "Needs confirmation",
            Self::Complete => "Run complete",
        }
    }
}

/// Checks the last few non-empty visible lines for interactive confirmation prompts.
pub fn detects_confirmation_prompt(tail_lines: &[String]) -> bool {
    const CONFIRM_CUES: &[&str] = &[
        "do you want to",
        "allow once",
        "allow always",
        "approve",
        "confirm?",
        "yes / no",
        "y/n",
        "[y/n]",
        "(y/n)",
        "press enter",
        "waiting for confirmation",
    ];
    for line in tail_lines.iter().rev().take(4) {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if match_auto_response(trimmed).is_some() {
            return true;
        }
        let lower = trimmed.to_ascii_lowercase();
        if CONFIRM_CUES.iter().any(|cue| lower.contains(cue)) {
            return true;
        }
    }
    false
}

type OnOpenImageCallback = std::rc::Rc<dyn Fn(std::path::PathBuf, &mut Window, &mut App)>;

/// Formats dropped OS file paths for safe shell/CLI insertion (quoting paths with spaces).
pub fn format_dropped_paths(paths: &[std::path::PathBuf]) -> String {
    let mut parts = Vec::with_capacity(paths.len());
    for path in paths {
        let s = path.to_string_lossy();
        if s.contains(char::is_whitespace) {
            parts.push(format!("\"{s}\""));
        } else {
            parts.push(s.to_string());
        }
    }
    if parts.is_empty() {
        String::new()
    } else {
        format!("{} ", parts.join(" "))
    }
}

/// Returns inclusive `(start_col, end_col)` bounds for the word/path at `col`, if any.
pub fn word_bounds_at(row_text: &str, col: usize) -> Option<(u16, u16)> {
    let chars: Vec<char> = row_text.chars().collect();
    if col >= chars.len() {
        return None;
    }
    let is_word = |c: char| c.is_alphanumeric() || matches!(c, '_' | '-' | '.' | '/' | '\\');
    if !is_word(chars[col]) {
        return None;
    }
    let mut start = col;
    while start > 0 && is_word(chars[start - 1]) {
        start -= 1;
    }
    let mut end = col;
    while end + 1 < chars.len() && is_word(chars[end + 1]) {
        end += 1;
    }
    Some((start as u16, end as u16))
}

/// Detects a standalone BEL (`0x07`) byte that is not terminating an OSC (`\x1b]...`) sequence.
pub fn contains_standalone_bell(bytes: &[u8]) -> bool {
    let mut in_osc = false;
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == 0x1b && i + 1 < bytes.len() {
            if bytes[i + 1] == b']' {
                in_osc = true;
                i += 2;
                continue;
            }
            if bytes[i + 1] == b'\\' {
                in_osc = false;
                i += 2;
                continue;
            }
        }
        if bytes[i] == 0x07 {
            if in_osc {
                in_osc = false;
            } else {
                return true;
            }
        }
        i += 1;
    }
    false
}

#[derive(Clone, Debug)]
struct CommandBlock {
    command: String,
    duration_ms: Option<u64>,
    exit_code: Option<i32>,
    running: bool,
    started_at: std::time::Instant,
}

static NEXT_TERMINAL_ID: AtomicU64 = AtomicU64::new(1);

fn nz(value: u16) -> NonZeroU16 {
    NonZeroU16::new(value).unwrap_or(NonZeroU16::MIN)
}

#[derive(Clone, PartialEq)]
struct SpanStyle {
    fg: Option<Hsla>,
    bg: Option<Hsla>,
    bold: bool,
    italic: bool,
    underline: bool,
    is_cursor: bool,
    is_selected: bool,
    is_match: bool,
}

/// Interactive GPUI terminal view backed by a native ConPTY session and `vt100` parser.
pub struct TerminalView {
    id: SharedString,
    shell: ShellKind,
    cli_profile: Option<CliProfile>,
    cwd: String,
    font_size: f32,
    font_family: SharedString,
    measured_cell_width: Option<f32>,
    scrollback_len: usize,
    color_scheme: TerminalColorScheme,
    yolo_mode: bool,
    yolo_responder: YoloResponder,
    sidebar_visible: bool,
    sidebar_width_px: f32,
    split_divisor: f32,
    session: Option<PtySession>,
    parser: vt100::Parser,
    rows: u16,
    cols: u16,
    scrollback_offset: usize,
    received_output: bool,
    exited: bool,
    error: Option<String>,
    focus_handle: FocusHandle,
    selection: Option<((u16, u16), (u16, u16))>,
    dragging: bool,
    content_origin: Point<Pixels>,
    measured_grid_size: Option<(f32, f32)>,
    search_open: bool,
    search_input: Entity<InputState>,
    search_query: String,
    search_matches: Vec<SearchMatch>,
    search_index: usize,
    active_command: Option<(String, std::time::Instant)>,
    pending_completion_notice: Option<String>,
    command_blocks: Vec<CommandBlock>,
    typed_line: String,
    sync_output: bool,
    sync_started_at: Option<std::time::Instant>,
    last_notify_at: std::time::Instant,
    last_output_at: Option<std::time::Instant>,
    unseen_completion: bool,
    needs_input: bool,
    has_interacted: bool,
    had_activity_burst: bool,
    on_open_image: Option<OnOpenImageCallback>,
    _subscriptions: Vec<Subscription>,
    _reader_task: Option<Task<()>>,
}

impl TerminalView {
    pub fn new(
        shell: ShellKind,
        cwd: impl Into<String>,
        font_size: u16,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        Self::new_with_cli(shell, None, false, cwd, font_size, "Consolas", window, cx)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn new_with_cli(
        shell: ShellKind,
        cli_profile: Option<CliProfile>,
        yolo_mode: bool,
        cwd: impl Into<String>,
        font_size: u16,
        font_family: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let id: SharedString = format!(
            "terminal-{}",
            NEXT_TERMINAL_ID.fetch_add(1, Ordering::Relaxed)
        )
        .into();
        let focus_handle = cx.focus_handle();
        window.focus(&focus_handle, cx);

        let search_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Find in terminal..."));
        let search_sub = cx.subscribe_in(&search_input, window, |this, state, event, _, cx| {
            match event {
                InputEvent::Change => {
                    this.search_query = state.read(cx).value().to_string();
                    this.recompute_search();
                    cx.notify();
                }
                InputEvent::PressEnter { .. } => {
                    this.next_match(cx);
                }
                _ => {}
            }
        });

        let has_cli = cli_profile.is_some();
        let mut view = Self {
            id,
            shell,
            cli_profile,
            cwd: cwd.into(),
            font_size: (font_size as f32).clamp(10.0, 24.0),
            font_family: font_family.into(),
            measured_cell_width: None,
            scrollback_len: 2000,
            color_scheme: TerminalColorScheme::Default,
            yolo_mode,
            yolo_responder: YoloResponder::default(),
            sidebar_visible: true,
            sidebar_width_px: 260.0,
            split_divisor: 1.0,
            session: None,
            parser: vt100::Parser::new(nz(DEFAULT_ROWS), nz(DEFAULT_COLS), 2000),
            rows: DEFAULT_ROWS,
            cols: DEFAULT_COLS,
            scrollback_offset: 0,
            received_output: false,
            exited: false,
            error: None,
            focus_handle,
            selection: None,
            dragging: false,
            content_origin: Point::default(),
            measured_grid_size: None,
            search_open: false,
            search_input,
            search_query: String::new(),
            search_matches: Vec::new(),
            search_index: 0,
            active_command: None,
            pending_completion_notice: None,
            command_blocks: Vec::new(),
            typed_line: String::new(),
            sync_output: false,
            sync_started_at: None,
            last_notify_at: std::time::Instant::now(),
            last_output_at: None,
            unseen_completion: false,
            needs_input: false,
            has_interacted: has_cli,
            had_activity_burst: false,
            on_open_image: None,
            _subscriptions: vec![search_sub],
            _reader_task: None,
        };
        view.sync_grid_size(window);
        view.spawn_session(cx);
        view
    }

    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        window.focus(&self.focus_handle, cx);
    }

    pub fn send_input_bytes(&mut self, bytes: &[u8]) {
        self.write_to_pty(bytes);
    }

    pub fn run_command(&mut self, command: &str) {
        self.has_interacted = true;
        self.needs_input = false;
        self.unseen_completion = false;
        self.active_command = Some((command.to_string(), std::time::Instant::now()));
        self.push_command_block(command.to_string());
        let mut payload = command.as_bytes().to_vec();
        payload.push(b'\r');
        self.write_to_pty(&payload);
    }

    fn push_command_block(&mut self, command: String) {
        self.finish_latest_block(Some(0));
        self.command_blocks.push(CommandBlock {
            command,
            duration_ms: None,
            exit_code: None,
            running: true,
            started_at: std::time::Instant::now(),
        });
        if self.command_blocks.len() > 20 {
            let drain = self.command_blocks.len() - 20;
            self.command_blocks.drain(0..drain);
        }
    }

    fn finish_latest_block(&mut self, exit_code: Option<i32>) {
        if let Some(last) = self.command_blocks.last_mut()
            && last.running
        {
            last.running = false;
            last.duration_ms = Some(last.started_at.elapsed().as_millis() as u64);
            last.exit_code = exit_code;
        }
    }

    pub fn set_font_size(&mut self, font_size: u16, window: &Window, cx: &mut Context<Self>) {
        let next = (font_size as f32).clamp(10.0, 24.0);
        if (self.font_size - next).abs() > f32::EPSILON {
            self.font_size = next;
            self.measured_cell_width = None;
            self.sync_grid_size(window);
            cx.notify();
        }
    }

    pub fn set_font_family(
        &mut self,
        font_family: impl Into<SharedString>,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let next = font_family.into();
        if self.font_family != next {
            self.font_family = next;
            self.measured_cell_width = None;
            self.sync_grid_size(window);
            cx.notify();
        }
    }

    pub fn set_color_scheme(&mut self, scheme: TerminalColorScheme, cx: &mut Context<Self>) {
        if self.color_scheme != scheme {
            self.color_scheme = scheme;
            cx.notify();
        }
    }

    pub fn set_yolo_mode(&mut self, enabled: bool) {
        self.yolo_mode = enabled;
    }

    pub fn yolo_mode(&self) -> bool {
        self.yolo_mode
    }

    pub fn toggle_yolo_mode(&mut self) -> bool {
        self.yolo_mode = !self.yolo_mode;
        if !self.yolo_mode {
            self.yolo_responder.reset();
        }
        self.yolo_mode
    }

    pub fn activity_state(&self) -> TerminalActivity {
        if self.needs_input {
            TerminalActivity::NeedsConfirmation
        } else if !self.exited
            && (self.command_blocks.last().is_some_and(|b| b.running)
                || (self.has_interacted
                    && self
                        .last_output_at
                        .is_some_and(|t| t.elapsed().as_millis() < 2000)))
        {
            TerminalActivity::Running
        } else if self.unseen_completion
            || self.exited
            || (self.had_activity_burst
                && self
                    .last_output_at
                    .is_some_and(|t| t.elapsed().as_millis() >= 2000))
        {
            TerminalActivity::Complete
        } else {
            TerminalActivity::Blank
        }
    }

    pub fn mark_seen(&mut self) {
        self.unseen_completion = false;
        self.needs_input = false;
    }

    pub fn set_on_open_image(&mut self, cb: OnOpenImageCallback) {
        self.on_open_image = Some(cb);
    }

    pub fn set_scrollback_len(&mut self, lines: usize) {
        self.scrollback_len = lines.clamp(200, 20_000);
    }

    pub fn set_sidebar_layout(
        &mut self,
        visible: bool,
        width_px: u16,
        split_divisor: f32,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        self.sidebar_visible = visible;
        self.sidebar_width_px = width_px as f32;
        self.split_divisor = split_divisor.max(1.0);
        self.sync_grid_size(window);
        cx.notify();
    }

    pub fn toggle_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.search_open = !self.search_open;
        if self.search_open {
            self.search_input.update(cx, |s, cx| s.focus(window, cx));
            self.recompute_search();
        } else {
            self.search_matches.clear();
            window.focus(&self.focus_handle, cx);
        }
        cx.notify();
    }

    fn recompute_search(&mut self) {
        self.search_matches = find_matches(
            self.parser.screen(),
            self.rows,
            self.cols,
            &self.search_query,
        );
        self.search_index = 0;
    }

    fn next_match(&mut self, cx: &mut Context<Self>) {
        if !self.search_matches.is_empty() {
            self.search_index = (self.search_index + 1) % self.search_matches.len();
            cx.notify();
        }
    }

    fn prev_match(&mut self, cx: &mut Context<Self>) {
        if !self.search_matches.is_empty() {
            self.search_index = if self.search_index == 0 {
                self.search_matches.len() - 1
            } else {
                self.search_index - 1
            };
            cx.notify();
        }
    }

    fn cell_width_px(&self) -> f32 {
        self.measured_cell_width
            .unwrap_or_else(|| (self.font_size * 0.6).max(6.0))
    }

    fn cell_height_px(&self) -> f32 {
        (self.font_size * 1.38).round().max(14.0)
    }

    fn point_to_cell(&self, pos: Point<Pixels>) -> (u16, u16) {
        let dx = (f32::from(pos.x) - f32::from(self.content_origin.x)).max(0.0);
        let dy = (f32::from(pos.y) - f32::from(self.content_origin.y)).max(0.0);
        let col = ((dx / self.cell_width_px()).floor() as u16).min(self.cols.saturating_sub(1));
        let row = ((dy / self.cell_height_px()).floor() as u16).min(self.rows.saturating_sub(1));
        (row, col)
    }

    fn normalized_selection(&self) -> Option<((u16, u16), (u16, u16))> {
        let (a, b) = self.selection?;
        if a <= b { Some((a, b)) } else { Some((b, a)) }
    }

    fn selected_text(&self) -> Option<String> {
        let (start, end) = self.normalized_selection()?;
        if start == end {
            return None;
        }
        let screen = self.parser.screen();
        let mut lines = Vec::new();
        for row in start.0..=end.0 {
            let c_start = if row == start.0 { start.1 } else { 0 };
            let c_end = if row == end.0 { end.1 } else { self.cols.saturating_sub(1) };
            let mut line = String::new();
            for col in c_start..=c_end {
                let ch = screen
                    .cell(row, col)
                    .map(|c| {
                        let s = c.contents();
                        if s.is_empty() { " " } else { s }
                    })
                    .unwrap_or(" ");
                line.push_str(ch);
            }
            lines.push(line.trim_end().to_string());
        }
        let joined = lines.join("\n");
        (!joined.is_empty()).then_some(joined)
    }

    fn row_text(&self, row: u16) -> String {
        let screen = self.parser.screen();
        let mut line = String::with_capacity(self.cols as usize);
        for col in 0..self.cols {
            let ch = screen
                .cell(row, col)
                .map(|c| {
                    let s = c.contents();
                    if s.is_empty() { " " } else { s }
                })
                .unwrap_or(" ");
            line.push_str(ch);
        }
        line
    }

    fn handle_terminal_queries(&mut self, bytes: &[u8], default_fg: Hsla, default_bg: Hsla) {
        if bytes.windows(4).any(|w| w == b"\x1b[6n") {
            let (row, col) = self.parser.screen().cursor_position();
            let reply = format!("\x1b[{};{}R", row + 1, col + 1);
            self.write_to_pty(reply.as_bytes());
        }
        if bytes.windows(4).any(|w| w == b"\x1b[5n") {
            self.write_to_pty(b"\x1b[0n");
        }
        // DA1 (Primary Device Attributes)
        if bytes.windows(3).any(|w| w == b"\x1b[c") || bytes.windows(4).any(|w| w == b"\x1b[0c") {
            self.write_to_pty(b"\x1b[?62;22c");
        }
        // DA2 (Secondary Device Attributes)
        if bytes.windows(4).any(|w| w == b"\x1b[>c")
            || bytes.windows(5).any(|w| w == b"\x1b[>0c")
        {
            self.write_to_pty(b"\x1b[>0;10;1c");
        }
        // OSC 10 / 11 foreground & background color queries
        if bytes.windows(6).any(|w| w == b"\x1b]10;?") {
            let (r, g, b) = hsla_to_rgb16(default_fg);
            let reply = format!("\x1b]10;rgb:{r:04x}/{g:04x}/{b:04x}\x1b\\");
            self.write_to_pty(reply.as_bytes());
        }
        if bytes.windows(6).any(|w| w == b"\x1b]11;?") {
            let (r, g, b) = hsla_to_rgb16(default_bg);
            let reply = format!("\x1b]11;rgb:{r:04x}/{g:04x}/{b:04x}\x1b\\");
            self.write_to_pty(reply.as_bytes());
        }
    }

    fn update_sync_output_state(&mut self, bytes: &[u8]) {
        if bytes.windows(8).any(|w| w == b"\x1b[?2026h") {
            self.sync_output = true;
            self.sync_started_at = Some(std::time::Instant::now());
        }
        if bytes.windows(8).any(|w| w == b"\x1b[?2026l") {
            self.sync_output = false;
            self.sync_started_at = None;
        }
    }

    fn spawn_session(&mut self, cx: &mut Context<Self>) {
        self.exited = false;
        self.received_output = false;
        self.error = None;
        self.scrollback_offset = 0;
        self.selection = None;
        self.sync_output = false;
        self.sync_started_at = None;
        self.yolo_responder.reset();
        self.parser = vt100::Parser::new(nz(self.rows), nz(self.cols), self.scrollback_len);

        match PtySession::spawn_with_cli(
            self.shell,
            self.cli_profile.as_ref(),
            self.yolo_mode,
            Some(&self.cwd),
            self.rows,
            self.cols,
        ) {
            Ok((session, rx)) => {
                self.session = Some(session);
                self._reader_task = Some(cx.spawn(async move |this, cx: &mut AsyncApp| {
                    while let Ok(event) = rx.recv().await {
                        // Coalesce burst output for ~16ms (60Hz) to avoid redundant layout/paint passes
                        cx.background_executor()
                            .timer(std::time::Duration::from_millis(16))
                            .await;
                        let mut batches = vec![event];
                        while let Ok(more) = rx.try_recv() {
                            batches.push(more);
                            if batches.len() >= 64 {
                                break;
                            }
                        }

                        let keep_going = this
                            .update(cx, |view, cx| {
                                let theme = cx.theme().clone();
                                let palette = palette_for_scheme(view.color_scheme);
                                let default_fg = palette.fg.unwrap_or(theme.foreground);
                                let default_bg = palette.bg.unwrap_or(theme.background);
                                let mut had_exit = false;

                                for item in batches {
                                    match item {
                                        PtyEvent::Output(bytes) => {
                                            view.received_output = true;
                                            view.last_output_at = Some(std::time::Instant::now());
                                            view.unseen_completion = false;
                                            view.update_sync_output_state(&bytes);
                                            view.handle_terminal_queries(&bytes, default_fg, default_bg);
                                            view.parser.process(&bytes);
                                            view.scrollback_offset = 0;
                                            view.parser.screen_mut().set_scrollback(0);
                                            let (cur_row, _) = view.parser.screen().cursor_position();
                                            let cur_line = view.row_text(cur_row);
                                            let alt_screen = view.parser.screen().alternate_screen();

                                            let start_row = cur_row.saturating_sub(3);
                                            let tail_lines: Vec<String> = (start_row..=cur_row)
                                                .map(|r| view.row_text(r))
                                                .collect();
                                            if contains_standalone_bell(&bytes)
                                                || (view.has_interacted
                                                    && detects_confirmation_prompt(&tail_lines))
                                            {
                                                view.needs_input = true;
                                                flash_taskbar_if_inactive();
                                            } else if view.has_interacted {
                                                view.had_activity_burst = true;
                                                view.needs_input = false;
                                            }

                                            if view.yolo_mode
                                                && let Some(reply) = view.yolo_responder.evaluate(
                                                    cur_row,
                                                    &cur_line,
                                                    alt_screen,
                                                )
                                            {
                                                view.write_to_pty(reply);
                                            }

                                            let cur_trimmed = cur_line.trim_end();
                                            let prompt_returned = cur_trimmed.ends_with('>')
                                                || cur_trimmed.ends_with('$')
                                                || cur_trimmed.ends_with('#');

                                            if let Some(last) = view.command_blocks.last()
                                                && last.running
                                            {
                                                let tail = String::from_utf8_lossy(&bytes);
                                                if let Some(idx) = tail.find("\x1b]133;D;") {
                                                    let rest = &tail[idx + 8..];
                                                    let code = rest
                                                        .split(['\x07', '\x1b', ';'])
                                                        .next()
                                                        .and_then(|s| s.parse::<i32>().ok());
                                                    view.finish_latest_block(code);
                                                } else if prompt_returned {
                                                    view.finish_latest_block(Some(0));
                                                }
                                            }
                                            if prompt_returned && view.had_activity_burst {
                                                view.unseen_completion = true;
                                                view.had_activity_burst = false;
                                            }
                                            if let Some((cmd, started)) = &view.active_command
                                                && started.elapsed().as_secs() >= 10
                                                && prompt_returned
                                            {
                                                let secs = started.elapsed().as_secs();
                                                let msg = format!("Finished \"{cmd}\" in {secs}s");
                                                view.active_command = None;
                                                view.unseen_completion = true;
                                                view.pending_completion_notice = Some(msg);
                                                flash_taskbar_if_inactive();
                                            }
                                        }
                                        PtyEvent::Exited => {
                                            had_exit = true;
                                            view.exited = true;
                                            view.unseen_completion = true;
                                            view.sync_output = false;
                                            view.sync_started_at = None;
                                            view.session = None;
                                            view.finish_latest_block(Some(0));
                                            if let Some((cmd, started)) = view.active_command.take() {
                                                let secs = started.elapsed().as_secs();
                                                if secs >= 10 {
                                                    view.pending_completion_notice =
                                                        Some(format!("Finished \"{cmd}\" in {secs}s"));
                                                    flash_taskbar_if_inactive();
                                                }
                                            }
                                        }
                                    }
                                }
                                if view.search_open {
                                    view.recompute_search();
                                }

                                let sync_timed_out = view
                                    .sync_started_at
                                    .is_some_and(|t| t.elapsed().as_millis() >= 100);
                                if sync_timed_out {
                                    view.sync_output = false;
                                    view.sync_started_at = None;
                                }

                                if !view.sync_output || had_exit || view.last_notify_at.elapsed().as_millis() >= 16 {
                                    view.last_notify_at = std::time::Instant::now();
                                    cx.notify();
                                }
                            })
                            .is_ok();

                        if !keep_going {
                            break;
                        }
                    }
                }));
            }
            Err(err) => {
                self.error = Some(err);
                self.session = None;
                self._reader_task = None;
            }
        }
    }

    fn apply_measured_bounds(&mut self, bounds: Bounds<Pixels>, cx: &mut Context<Self>) {
        self.content_origin = bounds.origin;
        let w = f32::from(bounds.size.width);
        let h = f32::from(bounds.size.height);
        if w < 40.0 || h < 20.0 {
            return;
        }
        self.measured_grid_size = Some((w, h));
        let cols = ((w / self.cell_width_px()).floor() as u16).clamp(20, 240);
        let rows = ((h / self.cell_height_px()).floor() as u16).clamp(5, 100);
        if rows != self.rows || cols != self.cols {
            self.rows = rows;
            self.cols = cols;
            self.parser.screen_mut().set_size(nz(rows), nz(cols));
            if let Some(session) = &mut self.session {
                session.resize(rows, cols);
            }
            cx.notify();
        }
    }

    fn sync_grid_size(&mut self, window: &Window) {
        let (avail_w, avail_h) = if let Some((w, h)) = self.measured_grid_size {
            (w, h)
        } else {
            let viewport = window.viewport_size();
            let vw = f32::from(viewport.width);
            let vh = f32::from(viewport.height);
            if vw < 100.0 || vh < 100.0 {
                return;
            }
            let left_chrome = if self.sidebar_visible {
                48.0 + self.sidebar_width_px
            } else {
                48.0
            };
            (
                ((vw - left_chrome) / self.split_divisor - CANVAS_PADDING_PX).max(160.0),
                (vh - CHROME_HEIGHT_PX - CANVAS_PADDING_PX).max(90.0),
            )
        };

        let cols = ((avail_w / self.cell_width_px()).floor() as u16).clamp(20, 240);
        let rows = ((avail_h / self.cell_height_px()).floor() as u16).clamp(5, 100);

        if rows != self.rows || cols != self.cols {
            self.rows = rows;
            self.cols = cols;
            self.parser.screen_mut().set_size(nz(rows), nz(cols));
            if let Some(session) = &mut self.session {
                session.resize(rows, cols);
            }
        }
    }

    fn write_to_pty(&mut self, bytes: &[u8]) {
        if let Some(session) = &mut self.session
            && let Err(err) = session.write_bytes(bytes)
        {
            self.error = Some(err);
        }
    }

    pub fn copy_selection(&self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = self.selected_text() {
            cx.write_to_clipboard(ClipboardItem::new_string(text));
            window.push_notification("Copied selection", cx);
        }
    }

    fn open_file_target(
        &self,
        target: &FileTarget,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let raw = std::path::Path::new(&target.path);
        let resolved = if raw.is_absolute() {
            raw.to_path_buf()
        } else {
            std::path::Path::new(&self.cwd).join(raw)
        };
        if !resolved.exists() {
            return false;
        }
        let is_img = resolved
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|ext| {
                matches!(
                    ext.to_ascii_lowercase().as_str(),
                    "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "ico" | "svg"
                )
            });
        if is_img
            && let Some(cb) = &self.on_open_image
        {
            cb(resolved, window, cx);
            return true;
        }
        let path_str = resolved.to_string_lossy().to_string();
        if let Some(code) = resolve_program_in_path("code") {
            let goto = match (target.line, target.col) {
                (Some(l), Some(c)) => format!("{path_str}:{l}:{c}"),
                (Some(l), None) => format!("{path_str}:{l}"),
                _ => path_str.clone(),
            };
            let mut cmd = std::process::Command::new(code);
            cmd.args(["-g", &goto]);
            #[cfg(windows)]
            {
                use std::os::windows::process::CommandExt;
                cmd.creation_flags(0x08000000);
            }
            if cmd.spawn().is_ok() {
                window.push_notification(format!("Opened {}", target.path), cx);
                return true;
            }
        }
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            let _ = std::process::Command::new("explorer.exe")
                .arg(format!("/select,{path_str}"))
                .creation_flags(0x08000000)
                .spawn();
            window.push_notification(format!("Revealed {}", target.path), cx);
            true
        }
        #[cfg(not(windows))]
        {
            false
        }
    }

    fn paste_text_to_pty(&mut self, text: &str) {
        self.has_interacted = true;
        self.needs_input = false;
        self.unseen_completion = false;
        if self.parser.screen().bracketed_paste() {
            let mut framed = Vec::with_capacity(text.len() + 12);
            framed.extend_from_slice(b"\x1b[200~");
            framed.extend_from_slice(text.as_bytes());
            framed.extend_from_slice(b"\x1b[201~");
            self.write_to_pty(&framed);
        } else {
            self.write_to_pty(text.as_bytes());
        }
        self.yolo_responder.reset();
        self.scrollback_offset = 0;
        self.parser.screen_mut().set_scrollback(0);
    }

    pub fn paste_clipboard(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
            self.paste_text_to_pty(&text);
            window.focus(&self.focus_handle, cx);
            cx.notify();
        }
    }

    pub fn select_all(&mut self, cx: &mut Context<Self>) {
        let last_row = self.rows.saturating_sub(1);
        let last_col = self.cols.saturating_sub(1);
        self.selection = Some(((0, 0), (last_row, last_col)));
        cx.notify();
    }

    pub fn clear_terminal(&mut self, cx: &mut Context<Self>) {
        self.selection = None;
        self.scrollback_offset = 0;
        self.command_blocks.clear();
        self.parser = vt100::Parser::new(nz(self.rows), nz(self.cols), self.scrollback_len);
        cx.notify();
    }

    fn is_cell_selected(sel: Option<((u16, u16), (u16, u16))>, row: u16, col: u16) -> bool {
        let Some((start, end)) = sel else {
            return false;
        };
        if start == end {
            return false;
        }
        let pos = (row, col);
        pos >= start && pos <= end
    }

    fn is_cell_match(&self, row: u16, col: u16) -> bool {
        self.search_matches
            .iter()
            .any(|m| m.row == row && col >= m.col_start && col < m.col_end)
    }

    fn build_painted_rows(&self, is_focused: bool, cx: &Context<Self>) -> Vec<PaintedRow> {
        let theme = cx.theme();
        let palette = palette_for_scheme(self.color_scheme);
        let default_fg = palette.fg.unwrap_or(theme.foreground);
        let default_bg = palette.bg.unwrap_or(theme.background);
        let screen = self.parser.screen();
        let (cursor_row, cursor_col) = screen.cursor_position();
        let show_cursor = is_focused && !screen.hide_cursor() && self.scrollback_offset == 0;
        let selection = self.normalized_selection();

        let mut painted_rows = Vec::with_capacity(self.rows as usize);

        for row in 0..self.rows {
            let mut spans: Vec<(SpanStyle, u16, u16, String)> = Vec::new();

            for col in 0..self.cols {
                let is_cursor = show_cursor && row == cursor_row && col == cursor_col;
                let is_selected = Self::is_cell_selected(selection, row, col);
                let is_match = self.search_open && self.is_cell_match(row, col);

                let (style, ch_str) = if let Some(cell) = screen.cell(row, col) {
                    if cell.is_wide_continuation() {
                        continue;
                    }

                    let mut fg = vt_color_to_hsla(cell.fgcolor(), &palette.ansi_16);
                    let mut bg = vt_color_to_hsla(cell.bgcolor(), &palette.ansi_16);
                    if cell.inverse() {
                        let resolved_fg = fg.unwrap_or(default_fg);
                        let resolved_bg = bg.unwrap_or(default_bg);
                        fg = Some(resolved_bg);
                        bg = Some(resolved_fg);
                    }

                    let style = SpanStyle {
                        fg,
                        bg,
                        bold: cell.bold(),
                        italic: cell.italic(),
                        underline: cell.underline(),
                        is_cursor,
                        is_selected,
                        is_match,
                    };
                    let text = cell.contents();
                    let ch = if text.is_empty() { " " } else { text };
                    (style, ch)
                } else {
                    (
                        SpanStyle {
                            fg: None,
                            bg: None,
                            bold: false,
                            italic: false,
                            underline: false,
                            is_cursor,
                            is_selected,
                            is_match,
                        },
                        " ",
                    )
                };

                if let Some((last_style, _, count, last_text)) = spans.last_mut()
                    && *last_style == style
                {
                    *count += 1;
                    last_text.push_str(ch_str);
                } else {
                    spans.push((style, col, 1, ch_str.to_string()));
                }
            }

            let painted_spans = spans
                .into_iter()
                .map(|(style, col_start, cell_count, text)| {
                    let fg = if style.is_cursor {
                        default_bg
                    } else if style.is_selected {
                        theme.primary_foreground
                    } else {
                        style.fg.unwrap_or(default_fg)
                    };
                    let bg = if style.is_cursor {
                        Some(default_fg)
                    } else if style.is_selected {
                        Some(theme.primary)
                    } else if style.is_match {
                        Some(theme.warning)
                    } else {
                        style.bg
                    };
                    PaintedSpan {
                        text,
                        col_start,
                        cell_count,
                        fg,
                        bg,
                        bold: style.bold,
                        italic: style.italic,
                        underline: style.underline,
                    }
                })
                .collect();

            painted_rows.push(PaintedRow {
                row_index: row,
                spans: painted_spans,
            });
        }

        painted_rows
    }
}

impl Render for TerminalView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.measured_cell_width.is_none() {
            self.measured_cell_width = Some(measure_monospace_cell_width(
                self.font_family.as_ref(),
                self.font_size,
                window,
            ));
        }
        self.sync_grid_size(window);

        if let Some(notice) = self.pending_completion_notice.take() {
            window.push_notification(notice, cx);
        }
        let is_focused = self.focus_handle.is_focused(window);
        let theme = cx.theme().clone();
        let palette = palette_for_scheme(self.color_scheme);
        let term_bg = palette.bg.unwrap_or(theme.background);
        let cell_width = self.cell_width_px();
        let cell_height = self.cell_height_px();
        let font_size = self.font_size;
        let font_family = self.font_family.clone();
        let painted_rows = self.build_painted_rows(is_focused, cx);
        let view_handle = cx.entity();
        let menu_view = cx.entity();
        let has_selection = self.selected_text().is_some();
        let yolo_enabled = self.yolo_mode;
        let session_label = self
            .cli_profile
            .as_ref()
            .map(|c| c.name.as_str())
            .unwrap_or_else(|| self.shell.label())
            .to_string();

        div()
            .id(self.id.clone())
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .size_full()
            .overflow_hidden()
            .bg(term_bg)
            .p_3()
            .font_family(font_family.clone())
            .text_size(px(self.font_size))
            .line_height(px(cell_height))
            .track_focus(&self.focus_handle)
            .drag_over::<gpui_kit::ExternalPaths>(|style, _, _, cx| {
                style.border_2().border_color(cx.theme().primary)
            })
            .on_drop(cx.listener(|this, paths: &gpui_kit::ExternalPaths, window, cx| {
                let raw_paths = paths.paths();
                if raw_paths.is_empty() {
                    return;
                }
                let formatted = format_dropped_paths(raw_paths);
                if !formatted.is_empty() {
                    this.paste_text_to_pty(&formatted);
                    window.focus(&this.focus_handle, cx);
                    window.push_notification(
                        format!("Inserted {} dropped path(s)", raw_paths.len()),
                        cx,
                    );
                    cx.notify();
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, window, cx| {
                    window.focus(&this.focus_handle, cx);
                    let cell = this.point_to_cell(event.position);
                    if !event.modifiers.shift
                        && this.parser.screen().mouse_protocol_mode()
                            != vt100::MouseProtocolMode::None
                    {
                        let seq = format!("\x1b[<0;{};{}M", cell.1 + 1, cell.0 + 1);
                        this.write_to_pty(seq.as_bytes());
                        return;
                    }
                    if event.modifiers.control {
                        let row_text = this.row_text(cell.0);
                        if let Some(url) = extract_url_at(&row_text, cell.1 as usize) {
                            cx.open_url(&url);
                            return;
                        }
                        if let Some(target) = extract_file_target_at(&row_text, cell.1 as usize)
                            && this.open_file_target(&target, window, cx)
                        {
                            return;
                        }
                    }
                    if event.click_count >= 3 {
                        this.selection =
                            Some(((cell.0, 0), (cell.0, this.cols.saturating_sub(1))));
                        this.dragging = false;
                        cx.notify();
                        return;
                    }
                    if event.click_count == 2 {
                        let row_text = this.row_text(cell.0);
                        if let Some((start_col, end_col)) =
                            word_bounds_at(&row_text, cell.1 as usize)
                        {
                            this.selection = Some(((cell.0, start_col), (cell.0, end_col)));
                            this.dragging = false;
                            cx.notify();
                            return;
                        }
                    }
                    this.selection = Some((cell, cell));
                    this.dragging = true;
                    cx.notify();
                }),
            )
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _, cx| {
                if this.dragging {
                    let cell = this.point_to_cell(event.position);
                    if let Some((start, _)) = this.selection {
                        this.selection = Some((start, cell));
                        cx.notify();
                    }
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, event: &gpui_kit::MouseUpEvent, _, cx| {
                    if this.dragging {
                        this.dragging = false;
                        cx.notify();
                    } else if !event.modifiers.shift
                        && this.parser.screen().mouse_protocol_mode()
                            != vt100::MouseProtocolMode::None
                    {
                        let cell = this.point_to_cell(event.position);
                        let seq = format!("\x1b[<0;{};{}m", cell.1 + 1, cell.0 + 1);
                        this.write_to_pty(seq.as_bytes());
                    }
                }),
            )
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                let mods = event.keystroke.modifiers;
                if mods.control && mods.shift && event.keystroke.key.eq_ignore_ascii_case("v") {
                    if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                        this.paste_text_to_pty(&text);
                        cx.notify();
                    }
                    return;
                }
                if mods.control && mods.shift && event.keystroke.key.eq_ignore_ascii_case("c") {
                    if let Some(text) = this.selected_text() {
                        cx.write_to_clipboard(ClipboardItem::new_string(text));
                        window.push_notification("Copied selection", cx);
                    }
                    return;
                }
                if mods.control && !mods.alt && !mods.platform {
                    let k = event.keystroke.key.as_str();
                    let kc = event.keystroke.key_char.as_deref();
                    if k == "=" || k == "+" || kc == Some("=") || kc == Some("+") {
                        let next = (this.font_size as u16).saturating_add(1);
                        this.set_font_size(next, window, cx);
                        return;
                    }
                    if k == "-" || kc == Some("-") {
                        let next = (this.font_size as u16).saturating_sub(1);
                        this.set_font_size(next, window, cx);
                        return;
                    }
                    if k == "0" || kc == Some("0") {
                        this.set_font_size(13, window, cx);
                        return;
                    }
                }

                let alt_screen = this.parser.screen().alternate_screen();
                if !mods.control && !mods.alt && !alt_screen && this.cli_profile.is_none() {
                    if event.keystroke.key == "enter" {
                        let mut cmd = this.typed_line.trim().to_string();
                        this.typed_line.clear();
                        if cmd.is_empty() {
                            let (cur_row, _) = this.parser.screen().cursor_position();
                            let row_str = this.row_text(cur_row);
                            if let Some((_, after)) = row_str.rsplit_once('>') {
                                cmd = after.trim().to_string();
                            }
                            if cmd.is_empty() {
                                cmd = "command".to_string();
                            }
                        }
                        this.active_command = Some((cmd.clone(), std::time::Instant::now()));
                        this.push_command_block(cmd);
                    } else if event.keystroke.key == "backspace" {
                        this.typed_line.pop();
                    } else if let Some(ch) = &event.keystroke.key_char
                        && !ch.chars().any(|c| c.is_control())
                    {
                        this.typed_line.push_str(ch);
                    }
                }

                let input_mode = TerminalInputMode {
                    application_cursor: this.parser.screen().application_cursor(),
                };
                if let Some(bytes) = keystroke_to_bytes_with_mode(&event.keystroke, input_mode) {
                    this.selection = None;
                    this.has_interacted = true;
                    this.needs_input = false;
                    this.unseen_completion = false;
                    this.yolo_responder.reset();
                    this.write_to_pty(&bytes);
                    this.scrollback_offset = 0;
                    this.parser.screen_mut().set_scrollback(0);
                    cx.notify();
                }
            }))
            .on_scroll(cx.listener(move |this, event: &ScrollEvent, _, cx| {
                let delta_lines = match event.delta {
                    ScrollDelta::Lines(point) => (point.y * 3.0).round() as isize,
                    ScrollDelta::Pixels(point) => (f32::from(point.y) / cell_height).round() as isize,
                };
                if delta_lines == 0 {
                    return;
                }
                let mouse_mode = this.parser.screen().mouse_protocol_mode();
                if mouse_mode != vt100::MouseProtocolMode::None {
                    let cell = this.point_to_cell(event.position);
                    let btn = if delta_lines > 0 { 64 } else { 65 };
                    let count = delta_lines.unsigned_abs().clamp(1, 5);
                    let mut seq = String::new();
                    for _ in 0..count {
                        seq.push_str(&format!("\x1b[<{btn};{};{}M", cell.1 + 1, cell.0 + 1));
                    }
                    this.write_to_pty(seq.as_bytes());
                    return;
                }
                if this.parser.screen().alternate_screen() {
                    let app_cursor = this.parser.screen().application_cursor();
                    let seq: &[u8] = match (delta_lines > 0, app_cursor) {
                        (true, true) => b"\x1bOA",
                        (true, false) => b"\x1b[A",
                        (false, true) => b"\x1bOB",
                        (false, false) => b"\x1b[B",
                    };
                    let count = delta_lines.unsigned_abs().clamp(1, 5);
                    let mut payload = Vec::with_capacity(seq.len() * count);
                    for _ in 0..count {
                        payload.extend_from_slice(seq);
                    }
                    this.write_to_pty(&payload);
                    return;
                }
                let next = (this.scrollback_offset as isize + delta_lines)
                    .clamp(0, this.scrollback_len as isize) as usize;
                this.scrollback_offset = next;
                this.parser.screen_mut().set_scrollback(next);
                cx.notify();
            }))
            .when(self.search_open, |el| {
                let match_label = if self.search_matches.is_empty() {
                    "0/0".to_string()
                } else {
                    format!("{}/{}", self.search_index + 1, self.search_matches.len())
                };
                el.child(
                    h_flex()
                        .w_full()
                        .pb_2()
                        .gap_2()
                        .flex_shrink_0()
                        .child(
                            div()
                                .w(px(240.))
                                .child(Input::new(&self.search_input).small().prefix(Icon::new(IconName::Search).small())),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child(match_label),
                        )
                        .child(
                            Button::new("term-search-prev")
                                .xsmall()
                                .outline()
                                .label("Prev")
                                .on_click(cx.listener(|this, _, _, cx| this.prev_match(cx))),
                        )
                        .child(
                            Button::new("term-search-next")
                                .xsmall()
                                .outline()
                                .label("Next")
                                .on_click(cx.listener(|this, _, _, cx| this.next_match(cx))),
                        )
                        .child(
                            Button::new("term-search-close")
                                .xsmall()
                                .ghost()
                                .icon(IconName::Close)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.toggle_search(window, cx);
                                })),
                        ),
                )
            })
            .when_some(self.command_blocks.last().cloned(), |el, block| {
                let status_color = if block.running {
                    theme.primary
                } else if block.exit_code.unwrap_or(0) == 0 {
                    theme.success
                } else {
                    theme.danger
                };
                let duration_label = if block.running {
                    "Running".to_string()
                } else {
                    let ms = block.duration_ms.unwrap_or(0);
                    if ms >= 1000 {
                        format!("{:.1}s", ms as f64 / 1000.0)
                    } else {
                        format!("{ms}ms")
                    }
                };
                let copy_cmd = block.command.clone();
                let rerun_cmd = block.command.clone();
                el.child(
                    h_flex()
                        .h(px(28.))
                        .w_full()
                        .flex_shrink_0()
                        .mb_2()
                        .px_2p5()
                        .justify_between()
                        .items_center()
                        .rounded_lg()
                        .bg(theme.secondary.opacity(0.75))
                        .border_1()
                        .border_color(theme.border)
                        .child(
                            h_flex()
                                .flex_1()
                                .min_w_0()
                                .gap_2()
                                .items_center()
                                .overflow_hidden()
                                .child(
                                    div()
                                        .w(px(6.))
                                        .h(px(6.))
                                        .flex_shrink_0()
                                        .rounded_full()
                                        .bg(status_color),
                                )
                                .child(
                                    div()
                                        .font_family("Consolas")
                                        .text_xs()
                                        .text_color(theme.foreground)
                                        .child(block.command),
                                ),
                        )
                        .child(
                            h_flex()
                                .gap_1()
                                .items_center()
                                .flex_shrink_0()
                                .child(
                                    div()
                                        .px_1p5()
                                        .py_0p5()
                                        .rounded_md()
                                        .bg(theme.background.opacity(0.7))
                                        .text_xs()
                                        .text_color(theme.muted_foreground)
                                        .child(duration_label),
                                )
                                .child(
                                    Button::new("cmd-block-copy")
                                        .xsmall()
                                        .ghost()
                                        .icon(LucideIcon::Copy)
                                        .tooltip("Copy Command")
                                        .on_click(cx.listener(move |_, _, window, cx| {
                                            cx.write_to_clipboard(ClipboardItem::new_string(
                                                copy_cmd.clone(),
                                            ));
                                            window.push_notification("Copied command", cx);
                                        })),
                                )
                                .child(
                                    Button::new("cmd-block-rerun")
                                        .xsmall()
                                        .ghost()
                                        .icon(LucideIcon::Play)
                                        .tooltip("Rerun Command")
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.run_command(&rerun_cmd);
                                            window.focus(&this.focus_handle, cx);
                                            cx.notify();
                                        })),
                                ),
                        ),
                )
            })
            .when(!self.received_output && !self.exited && self.error.is_none(), |el| {
                el.child(
                    div()
                        .pb_2()
                        .text_xs()
                        .text_color(theme.muted_foreground)
                        .child(format!("Starting {session_label}...")),
                )
            })
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .overflow_hidden()
                    .child(
                        gpui_kit::canvas(
                            move |bounds: Bounds<Pixels>, _, cx| {
                                view_handle.update(cx, |this, cx| {
                                    this.apply_measured_bounds(bounds, cx);
                                });
                            },
                            move |bounds: Bounds<Pixels>, _, window, cx| {
                                paint_terminal_rows(
                                    bounds.origin,
                                    &painted_rows,
                                    &font_family,
                                    font_size,
                                    cell_width,
                                    cell_height,
                                    window,
                                    cx,
                                );
                            },
                        )
                        .size_full(),
                    ),
            )
            .when(self.exited || self.error.is_some(), |container| {
                let message = self
                    .error
                    .clone()
                    .unwrap_or_else(|| format!("{session_label} exited."));
                container.child(
                    h_flex()
                        .w_full()
                        .flex_shrink_0()
                        .px_3()
                        .py_2()
                        .mt_2()
                        .justify_between()
                        .rounded_md()
                        .border_1()
                        .border_color(theme.border)
                        .bg(theme.muted)
                        .child(
                            div()
                                .text_xs()
                                .text_color(theme.muted_foreground)
                                .child(message),
                        )
                        .child(
                            Button::new("restart-shell")
                                .small()
                                .primary()
                                .label("Restart Shell")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.spawn_session(cx);
                                    window.focus(&this.focus_handle, cx);
                                    cx.notify();
                                })),
                        ),
                )
            })
            .context_menu(move |menu, _, _| {
                let copy_view = menu_view.clone();
                let paste_view = menu_view.clone();
                let select_view = menu_view.clone();
                let find_view = menu_view.clone();
                let yolo_view = menu_view.clone();
                let clear_view = menu_view.clone();
                let yolo_label = if yolo_enabled {
                    "YOLO Auto-Confirm: On"
                } else {
                    "YOLO Auto-Confirm: Off"
                };
                menu.item(
                    PopupMenuItem::new("Copy")
                        .disabled(!has_selection)
                        .on_click(move |_, window, cx| {
                            copy_view.update(cx, |t, cx| t.copy_selection(window, cx));
                        }),
                )
                .item(PopupMenuItem::new("Paste").on_click(move |_, window, cx| {
                    paste_view.update(cx, |t, cx| t.paste_clipboard(window, cx));
                }))
                .item(
                    PopupMenuItem::new("Select All").on_click(move |_, _, cx| {
                        select_view.update(cx, |t, cx| t.select_all(cx));
                    }),
                )
                .separator()
                .item(
                    PopupMenuItem::new(yolo_label).on_click(move |_, window, cx| {
                        yolo_view.update(cx, |t, cx| {
                            let next = t.toggle_yolo_mode();
                            window.push_notification(
                                if next {
                                    "Pane YOLO mode enabled"
                                } else {
                                    "Pane YOLO mode disabled"
                                },
                                cx,
                            );
                            cx.notify();
                        });
                    }),
                )
                .item(
                    PopupMenuItem::new("Find in Terminal").on_click(move |_, window, cx| {
                        find_view.update(cx, |t, cx| t.toggle_search(window, cx));
                    }),
                )
                .item(
                    PopupMenuItem::new("Clear Terminal").on_click(move |_, _, cx| {
                        clear_view.update(cx, |t, cx| t.clear_terminal(cx));
                    }),
                )
            })
            .flex_1()
            .size_full()
    }
}

fn hsla_to_rgb16(color: Hsla) -> (u16, u16, u16) {
    let rgba = color.to_rgb();
    let r = (rgba.r.clamp(0.0, 1.0) * 65535.0).round() as u16;
    let g = (rgba.g.clamp(0.0, 1.0) * 65535.0).round() as u16;
    let b = (rgba.b.clamp(0.0, 1.0) * 65535.0).round() as u16;
    (r, g, b)
}

fn flash_taskbar_if_inactive() {
    #[cfg(windows)]
    {
        #[repr(C)]
        struct FlashWInfo {
            cb_size: u32,
            hwnd: isize,
            dw_flags: u32,
            u_count: u32,
            dw_timeout: u32,
        }
        const FLASHW_ALL: u32 = 3;
        const FLASHW_TIMERNOFG: u32 = 12;
        unsafe extern "system" {
            fn GetActiveWindow() -> isize;
            fn FlashWindowEx(pfwi: *mut FlashWInfo) -> i32;
        }
        unsafe {
            let hwnd = GetActiveWindow();
            if hwnd != 0 {
                let mut info = FlashWInfo {
                    cb_size: std::mem::size_of::<FlashWInfo>() as u32,
                    hwnd,
                    dw_flags: FLASHW_ALL | FLASHW_TIMERNOFG,
                    u_count: 3,
                    dw_timeout: 0,
                };
                FlashWindowEx(&mut info);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn format_dropped_paths_quotes_spaces_and_joins() {
        let paths = vec![
            PathBuf::from(r"C:\dev\main.rs"),
            PathBuf::from(r"C:\My Docs\shot 1.png"),
        ];
        assert_eq!(
            format_dropped_paths(&paths),
            r#"C:\dev\main.rs "C:\My Docs\shot 1.png" "#
        );
        assert_eq!(format_dropped_paths(&[]), "");
    }

    #[test]
    fn contains_standalone_bell_ignores_osc_terminators() {
        assert!(!contains_standalone_bell(b"\x1b]0;PowerShell\x07"));
        assert!(!contains_standalone_bell(b"\x1b]133;D;0\x07prompt> "));
        assert!(contains_standalone_bell(b"Waiting for approval\x07"));
        assert!(contains_standalone_bell(b"\x1b]0;Title\x07\x07"));
    }

    #[test]
    fn word_bounds_at_selects_identifiers_and_paths() {
        let row = "  cargo test crates/terminal/src/pty.rs  ";
        assert_eq!(word_bounds_at(row, 4), Some((2, 6)));
        assert_eq!(word_bounds_at(row, 16), Some((13, 38)));
        assert_eq!(word_bounds_at(row, 0), None);
    }

    #[test]
    fn detects_confirmation_prompt_matches_cues_and_ignores_logs() {
        assert!(detects_confirmation_prompt(&[
            "Do you want to allow this tool call?".to_string()
        ]));
        assert!(detects_confirmation_prompt(&[
            "Run cargo test? [y/n]".to_string()
        ]));
        assert!(!detects_confirmation_prompt(&[
            "Compiling cmdgui-terminal v3.0.0".to_string(),
            "Finished dev target in 1.2s".to_string(),
        ]));
    }
}
