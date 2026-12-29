use serde::{Deserialize, Serialize};

/// Stable identifier for a workspace project.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ProjectId(String);

impl ProjectId {
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Stable identifier for an open terminal/workspace tab.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TabId(String);

impl TabId {
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Stable identifier for a split terminal pane within a tab.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PaneId(String);

impl PaneId {
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Direction of a split pane container.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SplitDirection {
    Horizontal,
    Vertical,
}

/// Supported shell profiles for workspace sessions.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ShellKind {
    #[default]
    PowerShell,
    Cmd,
    Bash,
    Wsl,
}

impl ShellKind {
    pub const ALL: [Self; 4] = [Self::PowerShell, Self::Cmd, Self::Bash, Self::Wsl];

    pub fn label(&self) -> &'static str {
        match self {
            Self::PowerShell => "PowerShell",
            Self::Cmd => "Command Prompt",
            Self::Bash => "Git Bash",
            Self::Wsl => "WSL",
        }
    }
}

/// Configurable AI/TUI CLI launcher profile (built-in or user-defined).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CliProfile {
    pub id: String,
    pub name: String,
    pub program: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub yolo_args: Vec<String>,
    #[serde(default)]
    pub env: Vec<(String, String)>,
    #[serde(default)]
    pub builtin: bool,
}

impl CliProfile {
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        program: impl Into<String>,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            program: program.into(),
            args: Vec::new(),
            yolo_args: Vec::new(),
            env: Vec::new(),
            builtin: false,
        }
    }

    pub fn with_args(mut self, args: Vec<String>) -> Self {
        self.args = args;
        self
    }

    pub fn with_yolo_args(mut self, yolo_args: Vec<String>) -> Self {
        self.yolo_args = yolo_args;
        self
    }

    pub fn with_env(mut self, env: Vec<(String, String)>) -> Self {
        self.env = env;
        self
    }

    /// Built-in presets for popular AI coding CLIs.
    pub fn builtin_presets() -> Vec<Self> {
        vec![
            Self {
                id: "agy".to_string(),
                name: "Antigravity CLI".to_string(),
                program: "agy".to_string(),
                args: Vec::new(),
                yolo_args: Vec::new(),
                env: Vec::new(),
                builtin: true,
            },
            Self {
                id: "claude".to_string(),
                name: "Claude Code".to_string(),
                program: "claude".to_string(),
                args: Vec::new(),
                yolo_args: vec!["--dangerously-skip-permissions".to_string()],
                env: Vec::new(),
                builtin: true,
            },
            Self {
                id: "codex".to_string(),
                name: "OpenAI Codex".to_string(),
                program: "codex".to_string(),
                args: Vec::new(),
                yolo_args: vec!["--full-auto".to_string()],
                env: Vec::new(),
                builtin: true,
            },
            Self {
                id: "gemini".to_string(),
                name: "Gemini CLI".to_string(),
                program: "gemini".to_string(),
                args: Vec::new(),
                yolo_args: vec!["--yolo".to_string()],
                env: Vec::new(),
                builtin: true,
            },
            Self {
                id: "opencode".to_string(),
                name: "OpenCode".to_string(),
                program: "opencode".to_string(),
                args: Vec::new(),
                yolo_args: Vec::new(),
                env: Vec::new(),
                builtin: true,
            },
            Self {
                id: "aider".to_string(),
                name: "Aider".to_string(),
                program: "aider".to_string(),
                args: Vec::new(),
                yolo_args: vec!["--yes-always".to_string()],
                env: Vec::new(),
                builtin: true,
            },
        ]
    }
}

/// Persisted UI color theme preference.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ThemePreference {
    #[default]
    Dark,
    Light,
    Amoled,
    Nord,
    TokyoNight,
    Cyberpunk,
}

impl ThemePreference {
    pub const ALL: [Self; 6] = [
        Self::Dark,
        Self::Light,
        Self::Amoled,
        Self::Nord,
        Self::TokyoNight,
        Self::Cyberpunk,
    ];

    pub fn is_dark(&self) -> bool {
        !matches!(self, Self::Light)
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Dark => "Arc Studio",
            Self::Light => "Light",
            Self::Amoled => "AMOLED",
            Self::Nord => "Nord",
            Self::TokyoNight => "Tokyo Night",
            Self::Cyberpunk => "Cyberpunk",
        }
    }

    pub fn next(&self) -> Self {
        let idx = Self::ALL.iter().position(|t| t == self).unwrap_or(0);
        Self::ALL[(idx + 1) % Self::ALL.len()]
    }
}

/// Terminal-specific ANSI/background color scheme.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TerminalColorScheme {
    #[default]
    Default,
    Dracula,
    Catppuccin,
    OneDark,
    Solarized,
    Gruvbox,
}

impl TerminalColorScheme {
    pub const ALL: [Self; 6] = [
        Self::Default,
        Self::Dracula,
        Self::Catppuccin,
        Self::OneDark,
        Self::Solarized,
        Self::Gruvbox,
    ];

    pub fn label(&self) -> &'static str {
        match self {
            Self::Default => "Match UI Theme",
            Self::Dracula => "Dracula",
            Self::Catppuccin => "Catppuccin",
            Self::OneDark => "One Dark",
            Self::Solarized => "Solarized",
            Self::Gruvbox => "Gruvbox",
        }
    }
}

/// Persisted user preferences for appearance and terminal defaults.
/// Windows 11 DWM window backdrop preference.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum WindowBackdrop {
    #[default]
    Solid,
    Mica,
    Acrylic,
}

impl WindowBackdrop {
    pub const ALL: [Self; 3] = [Self::Solid, Self::Mica, Self::Acrylic];

    pub fn label(&self) -> &'static str {
        match self {
            Self::Solid => "Solid",
            Self::Mica => "Mica",
            Self::Acrylic => "Acrylic",
        }
    }
}

/// Reusable prompt or command snippet saved by the user.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandSnippet {
    pub id: String,
    pub name: String,
    pub text: String,
    #[serde(default)]
    pub auto_enter: bool,
}

impl CommandSnippet {
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        text: impl Into<String>,
        auto_enter: bool,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            text: text.into(),
            auto_enter,
        }
    }
}

fn default_true() -> bool {
    true
}

fn default_ui_font_size() -> u16 {
    16
}

fn default_font_family() -> String {
    "Consolas".to_string()
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    theme: ThemePreference,
    default_shell: ShellKind,
    font_size: u16,
    #[serde(default = "default_font_family")]
    font_family: String,
    #[serde(default = "default_ui_font_size")]
    ui_font_size: u16,
    terminal_scheme: TerminalColorScheme,
    scrollback_lines: usize,
    yolo_mode: bool,
    stay_awake: bool,
    quake_mode: bool,
    #[serde(default = "default_true")]
    show_top_tab_bar: bool,
    #[serde(default)]
    backdrop: WindowBackdrop,
    sidebar_width: u16,
    #[serde(default)]
    custom_cli_profiles: Vec<CliProfile>,
    #[serde(default)]
    snippets: Vec<CommandSnippet>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: ThemePreference::Dark,
            default_shell: ShellKind::PowerShell,
            font_size: 13,
            font_family: default_font_family(),
            ui_font_size: 16,
            terminal_scheme: TerminalColorScheme::Default,
            scrollback_lines: 2000,
            yolo_mode: false,
            stay_awake: false,
            quake_mode: false,
            show_top_tab_bar: true,
            backdrop: WindowBackdrop::Solid,
            sidebar_width: 260,
            custom_cli_profiles: Vec::new(),
            snippets: Vec::new(),
        }
    }
}

impl AppSettings {
    pub const MIN_FONT_SIZE: u16 = 10;
    pub const MAX_FONT_SIZE: u16 = 24;
    pub const FONT_PRESETS: [&'static str; 5] = [
        "Consolas",
        "Cascadia Code",
        "Cascadia Mono",
        "JetBrains Mono",
        "Fira Code",
    ];
    pub const MIN_UI_FONT_SIZE: u16 = 12;
    pub const MAX_UI_FONT_SIZE: u16 = 22;
    pub const MIN_SCROLLBACK: usize = 200;
    pub const MAX_SCROLLBACK: usize = 20_000;
    pub const MIN_SIDEBAR_WIDTH: u16 = 180;
    pub const MAX_SIDEBAR_WIDTH: u16 = 440;

    pub fn with_theme(mut self, theme: ThemePreference) -> Self {
        self.theme = theme;
        self
    }

    pub fn with_default_shell(mut self, shell: ShellKind) -> Self {
        self.default_shell = shell;
        self
    }

    pub fn with_font_size(mut self, font_size: u16) -> Self {
        self.set_font_size(font_size);
        self
    }

    pub fn with_font_family(mut self, font_family: impl Into<String>) -> Self {
        self.set_font_family(font_family);
        self
    }

    pub fn with_ui_font_size(mut self, ui_font_size: u16) -> Self {
        self.set_ui_font_size(ui_font_size);
        self
    }

    pub fn with_terminal_scheme(mut self, scheme: TerminalColorScheme) -> Self {
        self.terminal_scheme = scheme;
        self
    }

    pub fn with_scrollback_lines(mut self, lines: usize) -> Self {
        self.set_scrollback_lines(lines);
        self
    }

    pub fn with_yolo_mode(mut self, enabled: bool) -> Self {
        self.yolo_mode = enabled;
        self
    }

    pub fn with_stay_awake(mut self, enabled: bool) -> Self {
        self.stay_awake = enabled;
        self
    }

    pub fn with_quake_mode(mut self, enabled: bool) -> Self {
        self.quake_mode = enabled;
        self
    }

    pub fn with_show_top_tab_bar(mut self, enabled: bool) -> Self {
        self.show_top_tab_bar = enabled;
        self
    }

    pub fn with_backdrop(mut self, backdrop: WindowBackdrop) -> Self {
        self.backdrop = backdrop;
        self
    }

    pub fn with_sidebar_width(mut self, width: u16) -> Self {
        self.set_sidebar_width(width);
        self
    }

    pub fn set_theme(&mut self, theme: ThemePreference) {
        self.theme = theme;
    }

    pub fn set_default_shell(&mut self, shell: ShellKind) {
        self.default_shell = shell;
    }

    pub fn set_font_size(&mut self, font_size: u16) {
        self.font_size = font_size.clamp(Self::MIN_FONT_SIZE, Self::MAX_FONT_SIZE);
    }

    pub fn set_font_family(&mut self, font_family: impl Into<String>) {
        let next = font_family.into();
        let trimmed = next.trim();
        self.font_family = if trimmed.is_empty() {
            default_font_family()
        } else {
            trimmed.to_string()
        };
    }

    pub fn set_custom_cli_profiles(&mut self, profiles: Vec<CliProfile>) {
        self.custom_cli_profiles = profiles;
    }

    pub fn add_custom_cli_profile(&mut self, profile: CliProfile) {
        self.custom_cli_profiles.retain(|p| p.id != profile.id);
        self.custom_cli_profiles.push(profile);
    }

    pub fn remove_custom_cli_profile(&mut self, id: &str) {
        self.custom_cli_profiles.retain(|p| p.id != id);
    }

    pub fn set_snippets(&mut self, snippets: Vec<CommandSnippet>) {
        self.snippets = snippets;
    }

    pub fn add_snippet(&mut self, snippet: CommandSnippet) {
        self.snippets.retain(|s| s.id != snippet.id);
        self.snippets.push(snippet);
    }

    pub fn remove_snippet(&mut self, id: &str) {
        self.snippets.retain(|s| s.id != id);
    }

    pub fn set_ui_font_size(&mut self, ui_font_size: u16) {
        self.ui_font_size = ui_font_size.clamp(Self::MIN_UI_FONT_SIZE, Self::MAX_UI_FONT_SIZE);
    }

    pub fn set_terminal_scheme(&mut self, scheme: TerminalColorScheme) {
        self.terminal_scheme = scheme;
    }

    pub fn set_scrollback_lines(&mut self, lines: usize) {
        self.scrollback_lines = lines.clamp(Self::MIN_SCROLLBACK, Self::MAX_SCROLLBACK);
    }

    pub fn set_yolo_mode(&mut self, enabled: bool) {
        self.yolo_mode = enabled;
    }

    pub fn set_stay_awake(&mut self, enabled: bool) {
        self.stay_awake = enabled;
    }

    pub fn set_quake_mode(&mut self, enabled: bool) {
        self.quake_mode = enabled;
    }

    pub fn set_show_top_tab_bar(&mut self, enabled: bool) {
        self.show_top_tab_bar = enabled;
    }

    pub fn set_backdrop(&mut self, backdrop: WindowBackdrop) {
        self.backdrop = backdrop;
    }

    pub fn set_sidebar_width(&mut self, width: u16) {
        self.sidebar_width = width.clamp(Self::MIN_SIDEBAR_WIDTH, Self::MAX_SIDEBAR_WIDTH);
    }

    pub fn theme(&self) -> ThemePreference {
        self.theme
    }

    pub fn default_shell(&self) -> ShellKind {
        self.default_shell
    }

    pub fn font_size(&self) -> u16 {
        self.font_size
    }

    pub fn font_family(&self) -> &str {
        &self.font_family
    }

    pub fn custom_cli_profiles(&self) -> &[CliProfile] {
        &self.custom_cli_profiles
    }

    pub fn snippets(&self) -> &[CommandSnippet] {
        &self.snippets
    }

    pub fn ui_font_size(&self) -> u16 {
        self.ui_font_size
    }

    pub fn terminal_scheme(&self) -> TerminalColorScheme {
        self.terminal_scheme
    }

    pub fn scrollback_lines(&self) -> usize {
        self.scrollback_lines
    }

    pub fn yolo_mode(&self) -> bool {
        self.yolo_mode
    }

    pub fn stay_awake(&self) -> bool {
        self.stay_awake
    }

    pub fn quake_mode(&self) -> bool {
        self.quake_mode
    }

    pub fn show_top_tab_bar(&self) -> bool {
        self.show_top_tab_bar
    }

    pub fn backdrop(&self) -> WindowBackdrop {
        self.backdrop
    }

    pub fn sidebar_width(&self) -> u16 {
        self.sidebar_width
    }
}

/// Named multi-workspace layout snapshot.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedLayout {
    name: String,
    project_ids: Vec<ProjectId>,
    #[serde(default)]
    commands: Vec<String>,
}

impl SavedLayout {
    pub fn new(name: impl Into<String>, project_ids: Vec<ProjectId>) -> Self {
        Self {
            name: name.into(),
            project_ids,
            commands: Vec::new(),
        }
    }

    pub fn with_commands(mut self, commands: Vec<String>) -> Self {
        self.commands = commands;
        self
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn project_ids(&self) -> &[ProjectId] {
        &self.project_ids
    }

    pub fn commands(&self) -> &[String] {
        &self.commands
    }
}

/// Recorded terminal command with bookmark status.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandHistoryEntry {
    command: String,
    bookmarked: bool,
    timestamp_secs: u64,
}

impl CommandHistoryEntry {
    pub fn new(command: impl Into<String>, timestamp_secs: u64) -> Self {
        Self {
            command: command.into(),
            bookmarked: false,
            timestamp_secs,
        }
    }

    pub fn command(&self) -> &str {
        &self.command
    }

    pub fn bookmarked(&self) -> bool {
        self.bookmarked
    }

    pub fn timestamp_secs(&self) -> u64 {
        self.timestamp_secs
    }

    pub fn toggle_bookmark(&mut self) {
        self.bookmarked = !self.bookmarked;
    }
}

/// Saved window position, size, and maximized state.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WindowGeometry {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    #[serde(default)]
    pub maximized: bool,
}

/// Lightweight snapshot of an open terminal tab for session restore.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionTab {
    pub project_id: ProjectId,
    pub title: String,
    pub shell: ShellKind,
    #[serde(default)]
    pub cli_profile_id: Option<String>,
}

/// Persisted application configuration (settings + registered workspaces + saved layouts).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    settings: AppSettings,
    projects: Vec<Project>,
    active_project_id: Option<ProjectId>,
    saved_layouts: Vec<SavedLayout>,
    window_geometry: Option<WindowGeometry>,
    open_tabs: Vec<SessionTab>,
    active_tab_index: Option<usize>,
}

impl AppConfig {
    pub fn new(
        settings: AppSettings,
        projects: Vec<Project>,
        active_project_id: Option<ProjectId>,
    ) -> Self {
        Self {
            settings,
            projects,
            active_project_id,
            saved_layouts: Vec::new(),
            window_geometry: None,
            open_tabs: Vec::new(),
            active_tab_index: None,
        }
    }

    pub fn with_saved_layouts(mut self, layouts: Vec<SavedLayout>) -> Self {
        self.saved_layouts = layouts;
        self
    }

    pub fn with_window_geometry(mut self, geometry: Option<WindowGeometry>) -> Self {
        self.window_geometry = geometry;
        self
    }

    pub fn with_session_tabs(
        mut self,
        open_tabs: Vec<SessionTab>,
        active_tab_index: Option<usize>,
    ) -> Self {
        self.open_tabs = open_tabs;
        self.active_tab_index = active_tab_index;
        self
    }

    pub fn settings(&self) -> &AppSettings {
        &self.settings
    }

    pub fn projects(&self) -> &[Project] {
        &self.projects
    }

    pub fn active_project_id(&self) -> Option<&ProjectId> {
        self.active_project_id.as_ref()
    }

    pub fn saved_layouts(&self) -> &[SavedLayout] {
        &self.saved_layouts
    }

    pub fn window_geometry(&self) -> Option<&WindowGeometry> {
        self.window_geometry.as_ref()
    }

    pub fn open_tabs(&self) -> &[SessionTab] {
        &self.open_tabs
    }

    pub fn active_tab_index(&self) -> Option<usize> {
        self.active_tab_index
    }
}

/// A registered workspace project with a root directory and default shell.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Project {
    id: ProjectId,
    name: String,
    root_path: String,
    default_shell: ShellKind,
}

impl Project {
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        root_path: impl Into<String>,
    ) -> Self {
        Self {
            id: ProjectId::new(id),
            name: name.into(),
            root_path: root_path.into(),
            default_shell: ShellKind::default(),
        }
    }

    pub fn with_default_shell(mut self, shell: ShellKind) -> Self {
        self.default_shell = shell;
        self
    }

    pub fn id(&self) -> &ProjectId {
        &self.id
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn root_path(&self) -> &str {
        &self.root_path
    }

    pub fn default_shell(&self) -> ShellKind {
        self.default_shell
    }
}

/// An open tab bound to a project and shell profile.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorkspaceTab {
    id: TabId,
    project_id: ProjectId,
    title: String,
    shell: ShellKind,
    #[serde(default)]
    cli_profile_id: Option<String>,
}

impl WorkspaceTab {
    pub fn new(
        id: impl Into<String>,
        project_id: ProjectId,
        title: impl Into<String>,
        shell: ShellKind,
    ) -> Self {
        Self {
            id: TabId::new(id),
            project_id,
            title: title.into(),
            shell,
            cli_profile_id: None,
        }
    }

    pub fn with_cli_profile(mut self, cli_profile_id: Option<String>) -> Self {
        self.cli_profile_id = cli_profile_id;
        self
    }

    pub fn id(&self) -> &TabId {
        &self.id
    }

    pub fn project_id(&self) -> &ProjectId {
        &self.project_id
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn set_title(&mut self, title: impl Into<String>) {
        self.title = title.into();
    }

    pub fn shell(&self) -> ShellKind {
        self.shell
    }

    pub fn cli_profile_id(&self) -> Option<&str> {
        self.cli_profile_id.as_deref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_builder_and_readers_work() {
        let project = Project::new("proj-1", "CMDGui", r"C:\Users\HarrysHQ\Documents\App-Dev\CMDGui")
            .with_default_shell(ShellKind::Bash);

        assert_eq!(project.id().as_str(), "proj-1");
        assert_eq!(project.name(), "CMDGui");
        assert_eq!(project.root_path(), r"C:\Users\HarrysHQ\Documents\App-Dev\CMDGui");
        assert_eq!(project.default_shell(), ShellKind::Bash);
    }

    #[test]
    fn tab_builder_and_readers_work() {
        let project_id = ProjectId::new("proj-1");
        let mut tab = WorkspaceTab::new("tab-1", project_id.clone(), "CMDGui #1", ShellKind::Wsl);

        assert_eq!(tab.id().as_str(), "tab-1");
        assert_eq!(tab.project_id(), &project_id);
        assert_eq!(tab.title(), "CMDGui #1");
        assert_eq!(tab.shell(), ShellKind::Wsl);

        tab.set_title("Renamed Tab");
        assert_eq!(tab.title(), "Renamed Tab");
    }

    #[test]
    fn shell_kind_labels_match_expected() {
        assert_eq!(ShellKind::PowerShell.label(), "PowerShell");
        assert_eq!(ShellKind::Cmd.label(), "Command Prompt");
        assert_eq!(ShellKind::Bash.label(), "Git Bash");
        assert_eq!(ShellKind::Wsl.label(), "WSL");
    }

    #[test]
    fn app_settings_defaults_and_clamping() {
        let defaults = AppSettings::default();
        assert_eq!(defaults.theme(), ThemePreference::Dark);
        assert_eq!(defaults.default_shell(), ShellKind::PowerShell);
        assert_eq!(defaults.font_size(), 13);
        assert_eq!(defaults.ui_font_size(), 16);
        assert_eq!(defaults.terminal_scheme(), TerminalColorScheme::Default);
        assert_eq!(defaults.scrollback_lines(), 2000);
        assert!(!defaults.yolo_mode());
        assert!(!defaults.stay_awake());
        assert!(!defaults.quake_mode());
        assert!(defaults.show_top_tab_bar());
        assert_eq!(defaults.sidebar_width(), 260);

        let clamped = AppSettings::default()
            .with_font_size(99)
            .with_ui_font_size(99)
            .with_scrollback_lines(10)
            .with_sidebar_width(900);
        assert_eq!(clamped.font_size(), AppSettings::MAX_FONT_SIZE);
        assert_eq!(clamped.ui_font_size(), AppSettings::MAX_UI_FONT_SIZE);
        assert_eq!(clamped.scrollback_lines(), AppSettings::MIN_SCROLLBACK);
        assert_eq!(clamped.sidebar_width(), AppSettings::MAX_SIDEBAR_WIDTH);
    }

    #[test]
    fn command_history_entry_toggles_bookmark() {
        let mut entry = CommandHistoryEntry::new("cargo test", 12345);
        assert_eq!(entry.command(), "cargo test");
        assert!(!entry.bookmarked());
        entry.toggle_bookmark();
        assert!(entry.bookmarked());
    }

    #[test]
    fn app_config_session_and_window_geometry_builders_work() {
        let geom = WindowGeometry {
            x: 120.0,
            y: 80.0,
            width: 1440.0,
            height: 900.0,
            maximized: false,
        };
        let tabs = vec![SessionTab {
            project_id: ProjectId::new("cmdgui"),
            title: "CMDGui #1".to_string(),
            shell: ShellKind::PowerShell,
            cli_profile_id: Some("claude".to_string()),
        }];
        let cfg = AppConfig::default()
            .with_window_geometry(Some(geom.clone()))
            .with_session_tabs(tabs.clone(), Some(0));
        assert_eq!(cfg.window_geometry(), Some(&geom));
        assert_eq!(cfg.open_tabs(), tabs.as_slice());
        assert_eq!(cfg.active_tab_index(), Some(0));
    }

    #[test]
    fn cli_profile_presets_and_settings_backwards_compat() {
        let presets = CliProfile::builtin_presets();
        assert!(presets.iter().any(|p| p.id == "agy"));
        assert!(presets.iter().any(|p| p.id == "claude" && !p.yolo_args.is_empty()));
        assert!(presets.iter().any(|p| p.id == "codex" && !p.yolo_args.is_empty()));

        // Legacy JSON without font_family or custom_cli_profiles must deserialize cleanly
        let legacy_json = r#"{"font_size":14,"yolo_mode":true}"#;
        let parsed: AppSettings = serde_json::from_str(legacy_json).expect("deserialize legacy");
        assert_eq!(parsed.font_size(), 14);
        assert_eq!(parsed.font_family(), "Consolas");
        assert!(parsed.custom_cli_profiles().is_empty());

        let tab = WorkspaceTab::new("t1", ProjectId::new("p1"), "Claude", ShellKind::PowerShell)
            .with_cli_profile(Some("claude".to_string()));
        assert_eq!(tab.cli_profile_id(), Some("claude"));
    }

    #[test]
    fn command_snippet_add_remove_and_serde() {
        let mut settings = AppSettings::default();
        settings.add_snippet(CommandSnippet::new(
            "review",
            "Review Diff",
            "Review my staged diff for bugs",
            false,
        ));
        assert_eq!(settings.snippets().len(), 1);
        assert_eq!(settings.snippets()[0].name, "Review Diff");
        settings.remove_snippet("review");
        assert!(settings.snippets().is_empty());
    }

    #[test]
    fn saved_layout_and_window_backdrop_work() {
        let layout = SavedLayout::new("Dev Stack", vec![ProjectId::new("cmdgui")])
            .with_commands(vec!["npm run dev".to_string()]);
        assert_eq!(layout.name(), "Dev Stack");
        assert_eq!(layout.commands(), &["npm run dev".to_string()]);

        assert_eq!(WindowBackdrop::default(), WindowBackdrop::Solid);
        assert_eq!(WindowBackdrop::Solid.label(), "Solid");
        assert_eq!(WindowBackdrop::Mica.label(), "Mica");
        assert_eq!(WindowBackdrop::Acrylic.label(), "Acrylic");
    }
}
