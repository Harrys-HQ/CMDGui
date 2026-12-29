use cmdgui_panels::{
    FileExplorerView, GitPanelView, PortPanelView, ProjectInfo, ProjectStack, detect_project_info,
    is_image_path, reveal_in_explorer,
};
use cmdgui_settings::{
    ConfigStore, HistoryStore, apply_quake_mode, apply_stay_awake, apply_theme_preset,
    apply_ui_font_size, apply_window_backdrop, open_settings_dialog,
};
use cmdgui_shared::{CliProfile, PaneId, ProjectId, SplitDirection, TabId, WindowGeometry};
use cmdgui_terminal::{DetectedCli, TerminalActivity, TerminalView, detect_available_clis};
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::{
    ActiveTheme as _, Icon, IconName, Sizable as _, WindowExt as _,
    button::{Button, ButtonVariants as _},
    dialog::{DialogClose, DialogFooter},
    h_flex,
    input::{Input, InputState},
    menu::{ContextMenuExt as _, PopupMenuItem},
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AppContext as _, ClipboardItem, Context, Entity, FocusHandle, InteractiveElement as _,
    IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, ParentElement as _,
    PathPromptOptions, Render, SharedString, StatefulInteractiveElement as _, Styled as _,
    StyledImage as _, Task, Window, WindowBounds, div, px,
};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use crate::command_palette::{PaletteAction, PaletteCommand, open_command_palette};
use crate::commands::{
    AddWorkspace, ClosePane, CloseTab, FindInTerminal, NewTab, NextTab, OpenCommandPalette,
    OpenSettings, PrevTab, ShowFilesPanel, ShowGitPanel, ShowPortsPanel, ShowProjectsPanel,
    SplitHorizontal, SplitVertical, ToggleBroadcast, ToggleTheme, ToggleZoomPane,
    WORKSPACE_KEY_CONTEXT,
};
use crate::model::{HOME_PROJECT_ID, WorkspaceModel, user_home_dir};
use crate::pane_tree::PaneNode;
use crate::title_bar::render_title_bar;
use crate::welcome_view::render_welcome_dashboard;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SidebarPanel {
    Workspaces,
    Files,
    Git,
    Ports,
}

impl SidebarPanel {
    const ALL: [Self; 4] = [Self::Workspaces, Self::Files, Self::Git, Self::Ports];

    fn title(&self) -> &'static str {
        match self {
            Self::Workspaces => "WORKSPACES",
            Self::Files => "EXPLORER",
            Self::Git => "SOURCE CONTROL",
            Self::Ports => "ACTIVE PORTS",
        }
    }
}

#[derive(Clone)]
struct DraggedProject {
    id: ProjectId,
    name: String,
}

#[derive(Clone)]
struct DraggedTab {
    id: TabId,
    title: String,
}

struct DragPreview(String);

impl Render for DragPreview {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        h_flex()
            .px_2p5()
            .py_1()
            .rounded_lg()
            .bg(theme.secondary)
            .border_1()
            .border_color(theme.primary)
            .shadow_md()
            .child(
                div()
                    .text_xs()
                    .font_medium()
                    .text_color(theme.foreground)
                    .child(self.0.clone()),
            )
    }
}

#[derive(Clone, Debug)]
enum PreviewPane {
    Image(PathBuf),
    Text {
        path: PathBuf,
        content: String,
        lines: Vec<String>,
        truncated: bool,
    },
}

impl PreviewPane {
    fn path(&self) -> &PathBuf {
        match self {
            Self::Image(p) | Self::Text { path: p, .. } => p,
        }
    }
}

/// Root workspace view for CMDGui-GPUI.
pub struct WorkspaceView {
    store: ConfigStore,
    history_store: HistoryStore,
    model: WorkspaceModel,
    terminals: HashMap<PaneId, Entity<TerminalView>>,
    preview_panes: HashMap<PaneId, PreviewPane>,
    project_info_cache: HashMap<ProjectId, ProjectInfo>,
    collapsed_groups: HashSet<String>,
    sidebar_panel: SidebarPanel,
    sidebar_visible: bool,
    file_explorer: Entity<FileExplorerView>,
    git_panel: Entity<GitPanelView>,
    port_panel: Entity<PortPanelView>,
    resizing_sidebar: bool,
    resize_start_x: f32,
    resize_start_width: u16,
    resizing_split: Option<SplitResizeState>,
    active_dev_ports: Vec<u16>,
    _port_poll_task: Option<Task<()>>,
    detected_clis: Vec<DetectedCli>,
    last_geometry_save: Option<std::time::Instant>,
    focus_handle: FocusHandle,
}

struct SplitResizeState {
    path: Vec<bool>,
    direction: SplitDirection,
    start_pos: f32,
    start_ratio: f32,
}

impl WorkspaceView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let store = ConfigStore::default_location();
        let history_store = HistoryStore::beside_config(store.path());
        let config = store.load_or_default();
        let model = WorkspaceModel::from_config(config);

        let initial_root = model
            .active_project()
            .map(|p| PathBuf::from(p.root_path()))
            .unwrap_or_else(|| PathBuf::from("."));

        let view_handle = cx.entity();
        let file_explorer_view = cx.entity();
        let file_explorer_text_view = cx.entity();
        let file_explorer = cx.new(|cx| {
            let mut explorer = FileExplorerView::new(initial_root.clone(), cx);
            explorer.set_on_open_image(std::rc::Rc::new(move |path, window, cx| {
                let workspace = file_explorer_view.clone();
                window.defer(cx, move |window, cx| {
                    workspace.update(cx, |this, cx| {
                        this.open_image_split_pane(path, window, cx);
                    });
                });
            }));
            explorer.set_on_open_file(std::rc::Rc::new(move |path, window, cx| {
                let workspace = file_explorer_text_view.clone();
                window.defer(cx, move |window, cx| {
                    workspace.update(cx, |this, cx| {
                        this.open_file_preview_split_pane(path, window, cx);
                    });
                });
            }));
            explorer
        });
        let git_panel = cx.new(|cx| {
            let on_open = std::rc::Rc::new(move |wt_path: PathBuf, branch: String, window: &mut Window, cx: &mut gpui_kit::App| {
                view_handle.update(cx, |this, cx| {
                    let name = wt_path
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or(&branch)
                        .to_string();
                    let path_str = wt_path.to_string_lossy().to_string();
                    let pid = this.model.add_project(name, path_str);
                    this.refresh_project_info_cache(cx);
                    let tab_id = this.model.open_tab(&pid);
                    this.spawn_initial_pane_for_tab(&tab_id, window, cx);
                    this.sync_panels_to_active_project(cx);
                    this.persist();
                    window.push_notification(format!("Opened worktree \"{branch}\""), cx);
                    cx.notify();
                });
            });
            GitPanelView::new(initial_root, Some(on_open), window, cx)
        });
        let view_cli_wt = cx.entity();
        git_panel.update(cx, |panel, _| {
            panel.set_on_open_worktree_cli(std::rc::Rc::new(
                move |wt_path: PathBuf,
                      branch: String,
                      cli_id: Option<String>,
                      window: &mut Window,
                      cx: &mut gpui_kit::App| {
                    view_cli_wt.update(cx, |this, cx| {
                        let name = wt_path
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or(&branch)
                            .to_string();
                        let path_str = wt_path.to_string_lossy().to_string();
                        let pid = this.model.add_project(name, path_str);
                        this.refresh_project_info_cache(cx);
                        let target_cli = cli_id.or_else(|| {
                            this.detected_clis
                                .iter()
                                .find(|d| d.available)
                                .map(|d| d.profile.id.clone())
                        });
                        if let Some(cid) = target_cli {
                            this.open_cli_tab_in_project(&pid, &cid, window, cx);
                            window.push_notification(
                                format!("Opened worktree \"{branch}\" with {cid}"),
                                cx,
                            );
                        } else {
                            let tab_id = this.model.open_tab(&pid);
                            this.spawn_initial_pane_for_tab(&tab_id, window, cx);
                            this.sync_panels_to_active_project(cx);
                            this.persist();
                            cx.notify();
                        }
                    });
                },
            ));
        });
        let port_panel = cx.new(PortPanelView::new);

        let mut view = Self {
            store,
            history_store,
            model,
            terminals: HashMap::new(),
            preview_panes: HashMap::new(),
            project_info_cache: HashMap::new(),
            collapsed_groups: HashSet::new(),
            sidebar_panel: SidebarPanel::Workspaces,
            sidebar_visible: true,
            file_explorer,
            git_panel,
            port_panel,
            resizing_sidebar: false,
            resize_start_x: 0.0,
            resize_start_width: 260,
            resizing_split: None,
            active_dev_ports: Vec::new(),
            _port_poll_task: None,
            detected_clis: Vec::new(),
            last_geometry_save: None,
            focus_handle: cx.focus_handle(),
        };
        view.start_port_poller(cx);
        view.refresh_detected_clis(cx);
        view.refresh_project_info_cache(cx);
        let tab_ids: Vec<TabId> = view.model.tabs().iter().map(|t| t.id().clone()).collect();
        for tab_id in tab_ids {
            view.spawn_initial_pane_for_tab(&tab_id, window, cx);
        }
        if let Some(pane_id) = view.model.active_pane_id()
            && let Some(term) = view.terminals.get(&pane_id)
        {
            term.update(cx, |t, cx| t.focus(window, cx));
        }
        apply_stay_awake(view.model.settings().stay_awake());
        apply_quake_mode(view.model.settings().quake_mode());
        apply_window_backdrop(view.model.settings().backdrop());
        view
    }

    fn persist(&self) {
        let _ = self.store.save(&self.model.to_config());
    }

    fn start_port_poller(&mut self, cx: &mut Context<Self>) {
        self._port_poll_task = Some(cx.spawn(async move |this, cx| {
            loop {
                let ports = cx
                    .background_executor()
                    .spawn(async {
                        let mut dev_ports: Vec<u16> = cmdgui_panels::list_listening_ports()
                            .unwrap_or_default()
                            .into_iter()
                            .map(|p| p.port())
                            .filter(|&port| (3000..=9999).contains(&port))
                            .collect();
                        dev_ports.sort_unstable();
                        dev_ports.dedup();
                        dev_ports.truncate(4);
                        dev_ports
                    })
                    .await;

                if this
                    .update(cx, |view, cx| {
                        if view.active_dev_ports != ports {
                            view.active_dev_ports = ports;
                            cx.notify();
                        }
                    })
                    .is_err()
                {
                    break;
                }
                cx.background_executor()
                    .timer(std::time::Duration::from_secs(6))
                    .await;
            }
        }));
    }

    fn sync_window_geometry(&mut self, window: &Window) {
        let (bounds, maximized) = match window.window_bounds() {
            WindowBounds::Windowed(b) => (b, false),
            WindowBounds::Maximized(b) | WindowBounds::Fullscreen(b) => (b, true),
        };
        let next = WindowGeometry {
            x: f32::from(bounds.origin.x),
            y: f32::from(bounds.origin.y),
            width: f32::from(bounds.size.width),
            height: f32::from(bounds.size.height),
            maximized,
        };
        if next.width < 320.0 || next.height < 240.0 {
            return;
        }
        let changed = match self.model.window_geometry() {
            Some(prev) => {
                (prev.x - next.x).abs() > 2.0
                    || (prev.y - next.y).abs() > 2.0
                    || (prev.width - next.width).abs() > 2.0
                    || (prev.height - next.height).abs() > 2.0
                    || prev.maximized != next.maximized
            }
            None => true,
        };
        if changed {
            self.model.set_window_geometry(next);
            let should_save = self
                .last_geometry_save
                .is_none_or(|t| t.elapsed().as_millis() >= 500);
            if should_save {
                self.last_geometry_save = Some(std::time::Instant::now());
                self.persist();
            }
        }
    }

    fn refresh_detected_clis(&mut self, cx: &mut Context<Self>) {
        let custom = self.model.settings().custom_cli_profiles().to_vec();
        cx.spawn(async move |this, cx| {
            let detected = cx
                .background_executor()
                .spawn(async move { detect_available_clis(&custom) })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.detected_clis = detected;
                cx.notify();
            });
        })
        .detach();
    }

    fn resolve_cli_profile(&self, id: &str) -> Option<CliProfile> {
        self.detected_clis
            .iter()
            .find(|d| d.profile.id == id)
            .map(|d| d.profile.clone())
            .or_else(|| {
                self.model
                    .settings()
                    .custom_cli_profiles()
                    .iter()
                    .chain(CliProfile::builtin_presets().iter())
                    .find(|p| p.id == id)
                    .cloned()
            })
    }

    fn refresh_project_info_cache(&mut self, cx: &mut Context<Self>) {
        let projects: Vec<(ProjectId, PathBuf)> = self
            .model
            .projects()
            .iter()
            .map(|p| (p.id().clone(), PathBuf::from(p.root_path())))
            .collect();
        cx.spawn(async move |this, cx| {
            let results = cx
                .background_executor()
                .spawn(async move {
                    projects
                        .into_iter()
                        .map(|(id, path)| (id, detect_project_info(&path)))
                        .collect::<Vec<_>>()
                })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.project_info_cache = results.into_iter().collect();
                cx.notify();
            });
        })
        .detach();
    }

    fn sync_panels_to_active_project(&self, cx: &mut Context<Self>) {
        if let Some(project) = self.model.active_project() {
            let root = PathBuf::from(project.root_path());
            self.file_explorer
                .update(cx, |panel, cx| panel.set_root(root.clone(), cx));
            self.git_panel
                .update(cx, |panel, cx| panel.set_root(root, cx));
        }
    }

    fn refresh_panel(&self, panel: SidebarPanel, cx: &mut Context<Self>) {
        match panel {
            SidebarPanel::Workspaces => {}
            SidebarPanel::Files => self.file_explorer.update(cx, |p, cx| p.refresh(cx)),
            SidebarPanel::Git => self.git_panel.update(cx, |p, cx| p.refresh(cx)),
            SidebarPanel::Ports => self.port_panel.update(cx, |p, cx| p.refresh(cx)),
        }
    }

    fn sync_terminal_layouts(&self, window: &Window, cx: &mut Context<Self>) {
        let visible = self.sidebar_visible;
        let width = self.model.settings().sidebar_width();
        let divisor = if self.model.zoomed_pane_id().is_some() {
            1.0
        } else {
            (self.model.active_tab_pane_ids().len().max(1) as f32).min(2.0)
        };
        for terminal in self.terminals.values() {
            terminal.update(cx, |term, cx| {
                term.set_sidebar_layout(visible, width, divisor, window, cx);
            });
        }
    }

    fn click_activity_item(&mut self, panel: SidebarPanel, window: &mut Window, cx: &mut Context<Self>) {
        if self.sidebar_panel == panel {
            self.sidebar_visible = !self.sidebar_visible;
        } else {
            self.sidebar_panel = panel;
            self.sidebar_visible = true;
            self.refresh_panel(panel, cx);
        }
        self.sync_terminal_layouts(window, cx);
        cx.notify();
    }

    fn switch_sidebar_panel(&mut self, panel: SidebarPanel, cx: &mut Context<Self>) {
        self.sidebar_panel = panel;
        self.sidebar_visible = true;
        self.refresh_panel(panel, cx);
        cx.notify();
    }

    fn spawn_terminal_for_pane(
        &mut self,
        pane_id: &PaneId,
        tab_id: &TabId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tab) = self.model.tabs().iter().find(|t| t.id() == tab_id).cloned() else {
            return;
        };
        let cwd = if tab.project_id().as_str() == HOME_PROJECT_ID {
            user_home_dir()
        } else {
            self.model
                .projects()
                .iter()
                .find(|p| p.id() == tab.project_id())
                .map(|p| p.root_path().to_string())
                .unwrap_or_else(user_home_dir)
        };
        let shell = tab.shell();
        let cli_profile = tab
            .cli_profile_id()
            .and_then(|id| self.resolve_cli_profile(id));
        let settings = self.model.settings().clone();
        let visible = self.sidebar_visible;

        let view_img = cx.entity();
        let terminal = cx.new(|cx| {
            let mut view = TerminalView::new_with_cli(
                shell,
                cli_profile,
                settings.yolo_mode(),
                cwd,
                settings.font_size(),
                settings.font_family().to_string(),
                window,
                cx,
            );
            view.set_color_scheme(settings.terminal_scheme(), cx);
            view.set_scrollback_len(settings.scrollback_lines());
            view.set_sidebar_layout(visible, settings.sidebar_width(), 1.0, window, cx);
            view.set_on_open_image(std::rc::Rc::new(move |path, window, cx| {
                let workspace = view_img.clone();
                window.defer(cx, move |window, cx| {
                    workspace.update(cx, |this, cx| {
                        this.open_image_split_pane(path, window, cx);
                    });
                });
            }));
            view
        });
        self.terminals.insert(pane_id.clone(), terminal);
    }

    pub(crate) fn open_image_split_pane(
        &mut self,
        path: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_file_preview_split_pane(path, window, cx);
    }

    pub(crate) fn open_file_preview_split_pane(
        &mut self,
        path: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.model.active_tab_id().is_none() {
            self.open_new_tab(window, cx);
        }
        let preview = if is_image_path(&path) {
            PreviewPane::Image(path)
        } else {
            use std::io::Read as _;
            const MAX_BYTES: usize = 128 * 1024;
            const MAX_LINES: usize = 600;
            let mut buf = Vec::new();
            let mut truncated = false;
            if let Ok(file) = std::fs::File::open(&path) {
                let mut limited = file.take((MAX_BYTES + 1) as u64);
                let _ = limited.read_to_end(&mut buf);
                if buf.len() > MAX_BYTES {
                    buf.truncate(MAX_BYTES);
                    truncated = true;
                }
            }
            let content = String::from_utf8_lossy(&buf).to_string();
            let mut lines: Vec<String> = content.lines().take(MAX_LINES).map(ToString::to_string).collect();
            if content.lines().count() > MAX_LINES {
                truncated = true;
            }
            if lines.is_empty() {
                lines.push(String::new());
            }
            PreviewPane::Text {
                path,
                content,
                lines,
                truncated,
            }
        };
        let Some(new_pane_id) = self.model.split_active_pane(SplitDirection::Horizontal) else {
            return;
        };
        self.preview_panes.insert(new_pane_id, preview);
        self.sync_terminal_layouts(window, cx);
        cx.notify();
    }

    pub(crate) fn open_cli_tab_in_active_project(
        &mut self,
        profile_id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let project_id = self
            .model
            .active_project_id()
            .cloned()
            .unwrap_or_else(|| ProjectId::new(HOME_PROJECT_ID));
        self.open_cli_tab_in_project(&project_id, profile_id, window, cx);
    }

    pub(crate) fn open_cli_tab_in_project(
        &mut self,
        project_id: &ProjectId,
        profile_id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(profile) = self.resolve_cli_profile(profile_id) else {
            return;
        };
        let tab_id = self.model.open_cli_tab(project_id, &profile);
        self.spawn_initial_pane_for_tab(&tab_id, window, cx);
        self.sync_panels_to_active_project(cx);
        self.persist();
        cx.notify();
    }

    fn spawn_initial_pane_for_tab(&mut self, tab_id: &TabId, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(tree) = self.model.tab_pane_tree(tab_id)
            && let Some(first_pane) = tree.pane_ids().into_iter().next()
        {
            self.spawn_terminal_for_pane(&first_pane, tab_id, window, cx);
        }
    }

    pub(crate) fn open_new_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let tab_id = self.model.open_home_tab();
        self.spawn_initial_pane_for_tab(&tab_id, window, cx);
        self.persist();
        cx.notify();
    }

    pub(crate) fn open_tab_in_project(
        &mut self,
        project_id: &ProjectId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.model.select_project(project_id);
        let tab_id = self.model.open_tab(project_id);
        self.spawn_initial_pane_for_tab(&tab_id, window, cx);
        self.sync_panels_to_active_project(cx);
        self.persist();
        cx.notify();
    }

    fn activate_or_open_project(
        &mut self,
        project_id: &ProjectId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(existing_tab) = self
            .model
            .tabs()
            .iter()
            .find(|t| t.project_id() == project_id)
            .map(|t| t.id().clone())
        {
            self.select_tab(&existing_tab, window, cx);
        } else {
            self.open_tab_in_project(project_id, window, cx);
        }
    }

    fn run_task_in_project(
        &mut self,
        project_id: &ProjectId,
        command: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_tab_in_project(project_id, window, cx);
        self.run_command_in_active(command, window, cx);
    }

    pub(crate) fn load_saved_layout(
        &mut self,
        project_ids: &[ProjectId],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        for pid in project_ids {
            if self.model.projects().iter().any(|p| p.id() == pid) {
                let tab_id = self.model.open_tab(pid);
                self.spawn_initial_pane_for_tab(&tab_id, window, cx);
            }
        }
        self.sync_panels_to_active_project(cx);
        self.persist();
        cx.notify();
    }

    pub(crate) fn split_active_pane(
        &mut self,
        direction: SplitDirection,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(tab_id) = self.model.active_tab_id().cloned() else {
            return;
        };
        if let Some(new_pane) = self.model.split_active_pane(direction) {
            self.spawn_terminal_for_pane(&new_pane, &tab_id, window, cx);
            self.sync_terminal_layouts(window, cx);
            cx.notify();
        }
    }

    fn close_active_pane(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(closed_pane) = self.model.close_active_pane() {
            self.terminals.remove(&closed_pane);
            self.preview_panes.remove(&closed_pane);
            if let Some(next_pane) = self.model.active_pane_id()
                && let Some(term) = self.terminals.get(&next_pane)
            {
                term.update(cx, |t, cx| t.focus(window, cx));
            }
            self.sync_terminal_layouts(window, cx);
            cx.notify();
        }
    }

    fn close_pane(&mut self, pane_id: &PaneId, window: &mut Window, cx: &mut Context<Self>) {
        self.model.set_active_pane(pane_id);
        self.close_active_pane(window, cx);
    }

    pub(crate) fn toggle_zoom_pane(&mut self, cx: &mut Context<Self>) {
        self.model.toggle_zoom_active_pane();
        cx.notify();
    }

    pub(crate) fn toggle_broadcast(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let active = self.model.toggle_broadcast_mode();
        window.push_notification(
            if active {
                "Broadcast mode enabled"
            } else {
                "Broadcast mode disabled"
            },
            cx,
        );
        cx.notify();
    }

    fn run_command_in_active(&mut self, command: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.model.active_pane_id().is_none() {
            self.open_new_tab(window, cx);
        }
        let mut entries = self.history_store.load_or_default();
        HistoryStore::record_command(&mut entries, command);
        let _ = self.history_store.save(&entries);

        if self.model.broadcast_mode() {
            for pane_id in self.model.active_tab_pane_ids() {
                if let Some(term) = self.terminals.get(&pane_id) {
                    term.update(cx, |t, _| t.run_command(command));
                }
            }
        } else if let Some(pane_id) = self.model.active_pane_id()
            && let Some(term) = self.terminals.get(&pane_id)
        {
            term.update(cx, |t, cx| {
                t.run_command(command);
                t.focus(window, cx);
            });
        }
    }

    fn select_tab(&mut self, tab_id: &TabId, window: &mut Window, cx: &mut Context<Self>) {
        self.model.select_tab(tab_id);
        for pane_id in self.model.active_tab_pane_ids() {
            if let Some(terminal) = self.terminals.get(&pane_id) {
                terminal.update(cx, |term, _| term.mark_seen());
            }
        }
        if let Some(pane_id) = self.model.active_pane_id()
            && let Some(terminal) = self.terminals.get(&pane_id)
        {
            terminal.update(cx, |term, cx| term.focus(window, cx));
        }
        self.sync_panels_to_active_project(cx);
        self.persist();
        cx.notify();
    }

    fn close_tab(&mut self, tab_id: &TabId, window: &mut Window, cx: &mut Context<Self>) {
        for pane_id in self.model.close_tab(tab_id) {
            self.terminals.remove(&pane_id);
            self.preview_panes.remove(&pane_id);
        }
        if let Some(pane_id) = self.model.active_pane_id()
            && let Some(terminal) = self.terminals.get(&pane_id)
        {
            terminal.update(cx, |term, cx| term.focus(window, cx));
        }
        self.sync_panels_to_active_project(cx);
        self.persist();
        cx.notify();
    }

    pub(crate) fn prompt_add_workspace(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Select Workspace Folder".into()),
        });

        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = rx.await else {
                return;
            };
            let Some(path) = paths.into_iter().next() else {
                return;
            };
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .filter(|n| !n.is_empty())
                .unwrap_or("Workspace")
                .to_string();
            let root_path = path.to_string_lossy().to_string();

            this.update_in(cx, |view, window, cx| {
                let project_id = view.model.add_project(name.clone(), root_path);
                view.refresh_project_info_cache(cx);
                let tab_id = view.model.open_tab(&project_id);
                view.spawn_initial_pane_for_tab(&tab_id, window, cx);
                view.sync_panels_to_active_project(cx);
                view.persist();
                window.push_notification(format!("Added workspace \"{name}\""), cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn confirm_remove_project(
        &self,
        project_id: ProjectId,
        project_name: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let view = cx.entity();
        let desc_color = cx.theme().muted_foreground;
        window.open_dialog(cx, move |dialog, _, _| {
            let view = view.clone();
            let project_id = project_id.clone();
            let project_name_note = project_name.clone();
            dialog
                .title(format!("Remove \"{project_name}\"?"))
                .child(
                    div()
                        .text_sm()
                        .text_color(desc_color)
                        .child("This removes the workspace from CMDGui. Files on disk will not be deleted."),
                )
                .footer(
                    DialogFooter::new()
                        .gap_2()
                        .child(
                            DialogClose::new().child(
                                Button::new("remove-project-cancel")
                                    .outline()
                                    .label("Cancel"),
                            ),
                        )
                        .child(
                            Button::new("remove-project-confirm")
                                .danger()
                                .label("Remove")
                                .on_click(move |_, window, cx| {
                                    view.update(cx, |this, cx| {
                                        let tabs_to_close: Vec<TabId> = this
                                            .model
                                            .tabs()
                                            .iter()
                                            .filter(|t| t.project_id() == &project_id)
                                            .map(|t| t.id().clone())
                                            .collect();
                                        for tab_id in tabs_to_close {
                                            this.close_tab(&tab_id, window, cx);
                                        }
                                        if this.model.remove_project(&project_id) {
                                            this.refresh_project_info_cache(cx);
                                            this.sync_panels_to_active_project(cx);
                                            this.persist();
                                            window.push_notification(
                                                format!("Removed \"{project_name_note}\""),
                                                cx,
                                            );
                                            cx.notify();
                                        }
                                    });
                                    window.close_dialog(cx);
                                }),
                        ),
                )
        });
    }

    fn prompt_rename_active_tab(&self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab_id) = self.model.active_tab_id().cloned() else {
            return;
        };
        let current_title = self
            .model
            .active_tab()
            .map(|t| t.title().to_string())
            .unwrap_or_default();
        let view = cx.entity();
        let input = cx.new(|cx| InputState::new(window, cx).default_value(current_title));
        input.update(cx, |s, cx| s.focus(window, cx));

        window.open_dialog(cx, move |dialog, _, _| {
            let view = view.clone();
            let input_clone = input.clone();
            let tab_id = tab_id.clone();
            dialog
                .title("Rename Tab")
                .child(Input::new(&input))
                .footer(
                    DialogFooter::new()
                        .gap_2()
                        .child(DialogClose::new().child(Button::new("rename-cancel").outline().label("Cancel")))
                        .child(
                            Button::new("rename-save")
                                .primary()
                                .label("Rename")
                                .on_click(move |_, window, cx| {
                                    let title = input_clone.read(cx).value().to_string();
                                    view.update(cx, |this, cx| {
                                        this.model.rename_tab(&tab_id, title);
                                        this.persist();
                                        cx.notify();
                                    });
                                    window.close_dialog(cx);
                                }),
                        ),
                )
        });
    }

    fn prompt_save_layout(&self, window: &mut Window, cx: &mut Context<Self>) {
        let view = cx.entity();
        let input = cx.new(|cx| InputState::new(window, cx).placeholder("Layout name..."));
        input.update(cx, |s, cx| s.focus(window, cx));

        window.open_dialog(cx, move |dialog, _, _| {
            let view = view.clone();
            let input_clone = input.clone();
            dialog
                .title("Save Workspace Layout")
                .child(Input::new(&input))
                .footer(
                    DialogFooter::new()
                        .gap_2()
                        .child(DialogClose::new().child(Button::new("layout-cancel").outline().label("Cancel")))
                        .child(
                            Button::new("layout-save")
                                .primary()
                                .label("Save")
                                .on_click(move |_, window, cx| {
                                    let name = input_clone.read(cx).value().to_string();
                                    view.update(cx, |this, cx| {
                                        this.model.save_layout(name.clone());
                                        this.persist();
                                        cx.notify();
                                    });
                                    window.close_dialog(cx);
                                    window.push_notification(format!("Saved layout \"{name}\""), cx);
                                }),
                        ),
                )
        });
    }

    fn open_env_inspector(
        &self,
        project_id: &ProjectId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(project) = self.model.projects().iter().find(|p| p.id() == project_id) else {
            return;
        };
        let project_name = project.name().to_string();
        let root = PathBuf::from(project.root_path());
        let env_path = [".env", ".env.local"]
            .into_iter()
            .map(|f| root.join(f))
            .find(|p| p.is_file());

        let mut entries: Vec<(String, String)> = Vec::new();
        let file_label = env_path
            .as_ref()
            .and_then(|p| p.file_name())
            .and_then(|n| n.to_str())
            .unwrap_or(".env")
            .to_string();

        if let Some(path) = env_path
            && let Ok(content) = std::fs::read_to_string(path)
        {
            for line in content.lines() {
                let trimmed = line.trim();
                if trimmed.is_empty() || trimmed.starts_with('#') {
                    continue;
                }
                if let Some((k, v)) = trimmed.split_once('=') {
                    entries.push((k.trim().to_string(), v.trim().to_string()));
                }
            }
        }

        let revealed = std::rc::Rc::new(std::cell::RefCell::new(HashSet::<usize>::new()));
        window.open_dialog(cx, move |dialog, _, cx| {
            let theme = cx.theme();
            let fg = theme.foreground;
            let muted = theme.muted_foreground;
            let row_bg = theme.secondary.opacity(0.6);
            let entries = entries.clone();
            let revealed = revealed.clone();

            dialog
                .w(px(580.))
                .title(format!("{project_name} — {file_label}"))
                .child(
                    v_flex()
                        .id("env-inspector-scroll")
                        .max_h(px(360.))
                        .overflow_y_scroll()
                        .gap_1p5()
                        .children(entries.is_empty().then(|| {
                            div()
                                .py_4()
                                .text_xs()
                                .text_color(muted)
                                .child("No .env or .env.local variables found in this workspace.")
                        }))
                        .children(entries.into_iter().enumerate().map(|(idx, (k, v))| {
                            let is_revealed = revealed.borrow().contains(&idx);
                            let display_val = if is_revealed {
                                v.clone()
                            } else {
                                "••••••••••••".to_string()
                            };
                            let rev_toggle = revealed.clone();
                            let copy_val = v.clone();
                            let key_copy = k.clone();

                            h_flex()
                                .w_full()
                                .px_2p5()
                                .py_1p5()
                                .justify_between()
                                .items_center()
                                .gap_2()
                                .rounded_lg()
                                .bg(row_bg)
                                .child(
                                    v_flex()
                                        .flex_1()
                                        .min_w_0()
                                        .child(
                                            div()
                                                .font_family("Consolas")
                                                .text_xs()
                                                .font_semibold()
                                                .text_color(fg)
                                                .child(k),
                                        )
                                        .child(
                                            div()
                                                .font_family("Consolas")
                                                .text_xs()
                                                .text_color(muted)
                                                .child(display_val),
                                        ),
                                )
                                .child(
                                    h_flex()
                                        .gap_1()
                                        .child(
                                            Button::new(SharedString::from(format!("env-rev-{idx}")))
                                                .xsmall()
                                                .ghost()
                                                .label(if is_revealed { "Hide" } else { "Reveal" })
                                                .on_click(move |_, _, cx| {
                                                    let mut set = rev_toggle.borrow_mut();
                                                    if !set.remove(&idx) {
                                                        set.insert(idx);
                                                    }
                                                    cx.refresh_windows();
                                                }),
                                        )
                                        .child(
                                            Button::new(SharedString::from(format!("env-copy-{idx}")))
                                                .xsmall()
                                                .outline()
                                                .label("Copy")
                                                .on_click(move |_, window, cx| {
                                                    cx.write_to_clipboard(ClipboardItem::new_string(
                                                        copy_val.clone(),
                                                    ));
                                                    window.push_notification(
                                                        format!("Copied {key_copy}"),
                                                        cx,
                                                    );
                                                }),
                                        ),
                                )
                        })),
                )
                .footer(
                    DialogFooter::new().child(
                        DialogClose::new().child(Button::new("env-close").primary().label("Close")),
                    ),
                )
        });
    }

    fn open_settings(&self, window: &mut Window, cx: &mut Context<Self>) {
        let view = cx.entity();
        let view_for_change = view.clone();
        let initial = self.model.settings().clone();
        let history = self.history_store.load_or_default();
        let history_store = self.history_store.clone();
        let available_cli_ids: HashSet<String> = self
            .detected_clis
            .iter()
            .filter(|d| d.available)
            .map(|d| d.profile.id.clone())
            .collect();

        open_settings_dialog(
            initial,
            history,
            available_cli_ids,
            window,
            cx,
            move |next_settings, window, cx| {
                apply_theme_preset(next_settings.theme(), cx);
                apply_ui_font_size(next_settings.ui_font_size(), cx);
                apply_stay_awake(next_settings.stay_awake());
                apply_quake_mode(next_settings.quake_mode());
                apply_window_backdrop(next_settings.backdrop());
                let font_size = next_settings.font_size();
                let font_family = next_settings.font_family().to_string();
                let scheme = next_settings.terminal_scheme();
                let yolo = next_settings.yolo_mode();
                let scrollback = next_settings.scrollback_lines();
                view_for_change.update(cx, |this, cx| {
                    let cli_changed = this.model.settings().custom_cli_profiles()
                        != next_settings.custom_cli_profiles();
                    this.model.set_settings(next_settings);
                    for terminal in this.terminals.values() {
                        terminal.update(cx, |term, cx| {
                            term.set_font_size(font_size, window, cx);
                            term.set_font_family(font_family.clone(), window, cx);
                            term.set_color_scheme(scheme, cx);
                            term.set_yolo_mode(yolo);
                            term.set_scrollback_len(scrollback);
                        });
                    }
                    if cli_changed {
                        this.refresh_detected_clis(cx);
                    }
                    this.sync_terminal_layouts(window, cx);
                    this.persist();
                    cx.notify();
                });
            },
            {
                let view = view.clone();
                move |cmd, window, cx| {
                    view.update(cx, |this, cx| {
                        this.run_command_in_active(&cmd, window, cx);
                    });
                }
            },
            move |_| {
                let _ = history_store.save(&[]);
            },
        );
    }

    pub(crate) fn cycle_theme(&mut self, cx: &mut Context<Self>) {
        let next = self.model.settings().theme().next();
        let mut updated = self.model.settings().clone();
        updated.set_theme(next);
        self.model.set_settings(updated);
        apply_theme_preset(next, cx);
        apply_ui_font_size(self.model.settings().ui_font_size(), cx);
        self.persist();
        cx.notify();
    }

    fn next_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(_tab_id) = self.model.next_tab() {
            if let Some(pane_id) = self.model.active_pane_id()
                && let Some(terminal) = self.terminals.get(&pane_id)
            {
                terminal.update(cx, |term, cx| term.focus(window, cx));
            }
            self.sync_panels_to_active_project(cx);
            cx.notify();
        }
    }

    fn prev_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(_tab_id) = self.model.prev_tab() {
            if let Some(pane_id) = self.model.active_pane_id()
                && let Some(terminal) = self.terminals.get(&pane_id)
            {
                terminal.update(cx, |term, cx| term.focus(window, cx));
            }
            self.sync_panels_to_active_project(cx);
            cx.notify();
        }
    }

    pub(crate) fn open_palette(&self, window: &mut Window, cx: &mut Context<Self>) {
        let mut commands = vec![
            PaletteCommand::new("new-tab", "New Terminal Tab", "Ctrl+Shift+T", PaletteAction::NewTab),
            PaletteCommand::new("close-tab", "Close Active Tab", "Ctrl+Shift+W", PaletteAction::CloseTab),
            PaletteCommand::new("split-h", "Split Pane Horizontally", "Ctrl+Shift+D", PaletteAction::SplitH),
            PaletteCommand::new("split-v", "Split Pane Vertically", "Ctrl+Shift+E", PaletteAction::SplitV),
            PaletteCommand::new("close-pane", "Close Active Pane", "Ctrl+Shift+X", PaletteAction::ClosePane),
            PaletteCommand::new("zoom-pane", "Toggle Pane Zoom", "Ctrl+Shift+Z", PaletteAction::ToggleZoom),
            PaletteCommand::new("broadcast", "Toggle Broadcast Mode", "Ctrl+Shift+B", PaletteAction::ToggleBroadcast),
            PaletteCommand::new("find-term", "Find in Terminal", "Ctrl+Shift+F", PaletteAction::FindInTerminal),
            PaletteCommand::new("rename-tab", "Rename Active Tab...", "", PaletteAction::RenameTab),
            PaletteCommand::new("save-layout", "Save Current Layout...", "", PaletteAction::SaveLayout),
            PaletteCommand::new("next-tab", "Next Tab", "Ctrl+Tab", PaletteAction::NextTab),
            PaletteCommand::new("prev-tab", "Previous Tab", "Ctrl+Shift+Tab", PaletteAction::PrevTab),
            PaletteCommand::new("add-workspace", "Add Workspace Folder...", "", PaletteAction::AddWorkspace),
            PaletteCommand::new("open-settings", "Open Settings", "Ctrl+,", PaletteAction::OpenSettings),
            PaletteCommand::new("toggle-theme", "Cycle Theme Preset", "", PaletteAction::ToggleTheme),
            PaletteCommand::new("panel-projects", "Sidebar: Workspaces", "Ctrl+1", PaletteAction::ShowProjects),
            PaletteCommand::new("panel-files", "Sidebar: Explorer", "Ctrl+2", PaletteAction::ShowFiles),
            PaletteCommand::new("panel-git", "Sidebar: Source Control", "Ctrl+3", PaletteAction::ShowGit),
            PaletteCommand::new("panel-ports", "Sidebar: Active Ports", "Ctrl+4", PaletteAction::ShowPorts),
        ];

        for project in self.model.projects() {
            commands.push(
                PaletteCommand::new(
                    format!("switch-{}", project.id().as_str()),
                    project.name().to_string(),
                    "",
                    PaletteAction::SwitchProject(project.id().clone()),
                )
                .with_category("Project"),
            );
            commands.push(
                PaletteCommand::new(
                    format!("env-{}", project.id().as_str()),
                    format!("Inspect .env: {}", project.name()),
                    "",
                    PaletteAction::InspectEnv(project.id().clone()),
                )
                .with_category("Env"),
            );

            if let Some(info) = self.project_info_cache.get(project.id()) {
                for task in info.tasks() {
                    commands.push(
                        PaletteCommand::new(
                            format!("task-{}-{}", project.id().as_str(), task.name()),
                            format!("{}: {}", project.name(), task.name()),
                            "",
                            PaletteAction::RunProjectTask(
                                project.id().clone(),
                                task.command().to_string(),
                            ),
                        )
                        .with_category("Script"),
                    );
                }
            }
        }

        for (idx, entry) in self.history_store.load_or_default().into_iter().take(15).enumerate() {
            let cmd = entry.command().to_string();
            commands.push(
                PaletteCommand::new(
                    format!("hist-{idx}"),
                    cmd.clone(),
                    "",
                    PaletteAction::RunHistoryCommand(cmd),
                )
                .with_category("History"),
            );
        }

        for cli in &self.detected_clis {
            if cli.available {
                commands.push(
                    PaletteCommand::new(
                        format!("cli-{}", cli.profile.id),
                        format!("Launch {}", cli.profile.name),
                        "",
                        PaletteAction::LaunchCli(cli.profile.id.clone()),
                    )
                    .with_category("AI CLI"),
                );
            }
        }

        for snippet in self.model.settings().snippets() {
            commands.push(
                PaletteCommand::new(
                    format!("snip-{}", snippet.id),
                    snippet.name.clone(),
                    "",
                    PaletteAction::RunSnippet {
                        text: snippet.text.clone(),
                        auto_enter: snippet.auto_enter,
                    },
                )
                .with_category("Snippet"),
            );
        }

        for layout in self.model.saved_layouts() {
            let name = layout.name().to_string();
            commands.push(
                PaletteCommand::new(
                    format!("layout-{name}"),
                    format!("Load Dev Stack: {name}"),
                    "",
                    PaletteAction::LoadSavedLayout(name),
                )
                .with_category("Stack"),
            );
        }

        let view = cx.entity();
        open_command_palette(commands, window, cx, move |action, window, cx| {
            view.update(cx, |this, cx| match action {
                PaletteAction::NewTab => this.open_new_tab(window, cx),
                PaletteAction::CloseTab => {
                    if let Some(id) = this.model.active_tab_id().cloned() {
                        this.close_tab(&id, window, cx);
                    }
                }
                PaletteAction::NextTab => this.next_tab(window, cx),
                PaletteAction::PrevTab => this.prev_tab(window, cx),
                PaletteAction::SplitH => this.split_active_pane(SplitDirection::Horizontal, window, cx),
                PaletteAction::SplitV => this.split_active_pane(SplitDirection::Vertical, window, cx),
                PaletteAction::ClosePane => this.close_active_pane(window, cx),
                PaletteAction::ToggleZoom => this.toggle_zoom_pane(cx),
                PaletteAction::ToggleBroadcast => this.toggle_broadcast(window, cx),
                PaletteAction::FindInTerminal => {
                    if let Some(pane_id) = this.model.active_pane_id()
                        && let Some(term) = this.terminals.get(&pane_id)
                    {
                        term.update(cx, |t, cx| t.toggle_search(window, cx));
                    }
                }
                PaletteAction::RenameTab => this.prompt_rename_active_tab(window, cx),
                PaletteAction::SaveLayout => this.prompt_save_layout(window, cx),
                PaletteAction::OpenSettings => this.open_settings(window, cx),
                PaletteAction::ToggleTheme => this.cycle_theme(cx),
                PaletteAction::AddWorkspace => this.prompt_add_workspace(window, cx),
                PaletteAction::ShowProjects => this.switch_sidebar_panel(SidebarPanel::Workspaces, cx),
                PaletteAction::ShowFiles => this.switch_sidebar_panel(SidebarPanel::Files, cx),
                PaletteAction::ShowGit => this.switch_sidebar_panel(SidebarPanel::Git, cx),
                PaletteAction::ShowPorts => this.switch_sidebar_panel(SidebarPanel::Ports, cx),
                PaletteAction::SwitchProject(project_id) => {
                    this.model.select_project(&project_id);
                    this.sync_panels_to_active_project(cx);
                    this.persist();
                    cx.notify();
                }
                PaletteAction::RunProjectTask(project_id, command) => {
                    this.run_task_in_project(&project_id, &command, window, cx);
                }
                PaletteAction::RunHistoryCommand(command) => {
                    this.run_command_in_active(&command, window, cx);
                }
                PaletteAction::LoadSavedLayout(name) => {
                    if let Some(layout) = this
                        .model
                        .saved_layouts()
                        .iter()
                        .find(|l| l.name() == name)
                        .cloned()
                    {
                        this.load_saved_layout(layout.project_ids(), window, cx);
                    }
                }
                PaletteAction::InspectEnv(project_id) => {
                    this.open_env_inspector(&project_id, window, cx);
                }
                PaletteAction::LaunchCli(profile_id) => {
                    this.open_cli_tab_in_active_project(&profile_id, window, cx);
                }
                PaletteAction::RunSnippet { text, auto_enter } => {
                    if auto_enter {
                        this.run_command_in_active(&text, window, cx);
                    } else if let Some(pane_id) = this.model.active_pane_id()
                        && let Some(term) = this.terminals.get(&pane_id)
                    {
                        term.update(cx, |t, cx| {
                            t.send_input_bytes(text.as_bytes());
                            t.focus(window, cx);
                        });
                    }
                }
            });
        });
    }

    fn render_activity_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let active_panel = self.sidebar_panel;
        let visible = self.sidebar_visible;

        v_flex()
            .w(px(52.))
            .h_full()
            .flex_shrink_0()
            .py_2p5()
            .justify_between()
            .items_center()
            .rounded_xl()
            .bg(theme.sidebar)
            .border_1()
            .border_color(theme.border)
            .shadow_sm()
            .child(
                v_flex()
                    .w_full()
                    .gap_2()
                    .items_center()
                    .children(SidebarPanel::ALL.into_iter().map(|panel| {
                        let is_active = visible && active_panel == panel;
                        let id: SharedString = format!("activity-{panel:?}").into();
                        let icon_name = match panel {
                            SidebarPanel::Workspaces => LucideIcon::Folder,
                            SidebarPanel::Files => LucideIcon::File,
                            SidebarPanel::Git => LucideIcon::GitBranch,
                            SidebarPanel::Ports => LucideIcon::Network,
                        };

                        h_flex()
                            .id(id)
                            .w(px(36.))
                            .h(px(36.))
                            .justify_center()
                            .items_center()
                            .rounded_lg()
                            .cursor_pointer()
                            .border_1()
                            .border_color(if is_active {
                                theme.primary.opacity(0.65)
                            } else {
                                theme.sidebar
                            })
                            .when(is_active, |el| el.bg(theme.secondary).shadow_sm())
                            .hover(|el| el.bg(theme.secondary.opacity(0.65)))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.click_activity_item(panel, window, cx);
                            }))
                            .child(
                                Icon::new(icon_name)
                                    .small()
                                    .text_color(if is_active {
                                        theme.primary_hover
                                    } else {
                                        theme.muted_foreground
                                    }),
                            )
                    })),
            )
            .child(
                Button::new("activity-settings")
                    .small()
                    .ghost()
                    .icon(LucideIcon::Settings)
                    .tooltip("Settings (Ctrl+,)")
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.open_settings(window, cx);
                    })),
            )
    }

    fn render_workspaces_panel(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let active_project_id = self.model.active_project_id().cloned();
        let theme = cx.theme();

        let mut grouped: Vec<(String, Vec<cmdgui_shared::Project>)> = Vec::new();
        for project in self.model.projects() {
            let group_name = Path::new(project.root_path())
                .parent()
                .and_then(|p| p.file_name())
                .and_then(|n| n.to_str())
                .filter(|n| !n.is_empty())
                .unwrap_or("Workspaces")
                .to_string();
            if let Some((_, list)) = grouped.iter_mut().find(|(g, _)| g == &group_name) {
                list.push(project.clone());
            } else {
                grouped.push((group_name, vec![project.clone()]));
            }
        }

        v_flex()
            .flex_1()
            .size_full()
            .overflow_hidden()
            .p_2()
            .gap_1()
            .child(
                h_flex()
                    .px_2()
                    .py_1()
                    .justify_between()
                    .child(
                        div()
                            .text_xs()
                            .font_medium()
                            .text_color(theme.muted_foreground)
                            .child("PROJECTS"),
                    )
                    .child(
                        Button::new("add-workspace")
                            .xsmall()
                            .ghost()
                            .icon(LucideIcon::Plus)
                            .tooltip("Add Workspace Folder")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.prompt_add_workspace(window, cx);
                            })),
                    ),
            )
            .child({
                let sidebar_menu_view = cx.entity();
                v_flex()
                    .id("workspaces-scroll-list")
                    .flex_1()
                    .w_full()
                    .min_h_0()
                    .overflow_y_scroll()
                    .gap_2()
                    .context_menu(move |menu, _, _| {
                        let add_view = sidebar_menu_view.clone();
                        let tab_view = sidebar_menu_view.clone();
                        let pal_view = sidebar_menu_view.clone();
                        menu.item(
                            PopupMenuItem::new("Add Workspace Folder").on_click(
                                move |_, window, cx| {
                                    add_view.update(cx, |this, cx| {
                                        this.prompt_add_workspace(window, cx);
                                    });
                                },
                            ),
                        )
                        .item(PopupMenuItem::new("New Terminal Tab").on_click(
                            move |_, window, cx| {
                                tab_view.update(cx, |this, cx| {
                                    this.open_new_tab(window, cx);
                                });
                            },
                        ))
                        .separator()
                        .item(PopupMenuItem::new("Command Palette").on_click(
                            move |_, window, cx| {
                                pal_view.update(cx, |this, cx| {
                                    this.open_palette(window, cx);
                                });
                            },
                        ))
                    })
                    .children(grouped.into_iter().map(|(group_name, projects)| {
                        let is_collapsed = self.collapsed_groups.contains(&group_name);
                        let toggle_name = group_name.clone();
                        let group_dir = projects.first().map(|p| {
                            let root = Path::new(p.root_path());
                            root.parent()
                                .map(Path::to_path_buf)
                                .unwrap_or_else(|| root.to_path_buf())
                        });
                        let group_id: SharedString = format!("group-{group_name}").into();

                        v_flex()
                            .gap_1()
                            .child(
                                h_flex()
                                    .id(group_id)
                                    .w_full()
                                    .px_2()
                                    .py_1()
                                    .justify_between()
                                    .rounded_md()
                                    .cursor_pointer()
                                    .hover(|el| el.bg(theme.muted.opacity(0.6)))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if !this.collapsed_groups.remove(&toggle_name) {
                                            this.collapsed_groups.insert(toggle_name.clone());
                                        }
                                        cx.notify();
                                    }))
                                    .child(
                                        h_flex()
                                            .gap_2()
                                            .child(
                                                Icon::new(LucideIcon::Folder)
                                                    .small()
                                                    .text_color(theme.primary),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_semibold()
                                                    .text_color(theme.foreground)
                                                    .child(group_name.clone()),
                                            ),
                                    )
                                    .child(
                                        h_flex()
                                            .gap_1()
                                            .child(
                                                Icon::new(if is_collapsed {
                                                    LucideIcon::ChevronRight
                                                } else {
                                                    LucideIcon::ChevronDown
                                                })
                                                .xsmall()
                                                .text_color(theme.muted_foreground),
                                            )
                                            .children(group_dir.map(|dir| {
                                                Button::new(SharedString::from(format!(
                                                    "group-files-{group_name}"
                                                )))
                                                .xsmall()
                                                .ghost()
                                                .icon(LucideIcon::FolderTree)
                                                .tooltip("Explore Folder")
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.file_explorer.update(cx, |panel, cx| {
                                                        panel.set_root(dir.clone(), cx);
                                                    });
                                                    this.switch_sidebar_panel(
                                                        SidebarPanel::Files,
                                                        cx,
                                                    );
                                                }))
                                            })),
                                    ),
                            )
                            .when(!is_collapsed, |group_col| {
                                group_col.children(projects.into_iter().map(|project| {
                                    let project_id = project.id().clone();
                                    let click_id = project_id.clone();
                                    let drop_pid = project_id.clone();
                                    let drag_pid = project_id.clone();
                                    let drag_name = project.name().to_string();
                                    let files_id = project_id.clone();
                                    let zap_id = project_id.clone();
                                    let remove_id = project_id.clone();
                                    let remove_name = project.name().to_string();
                                    let menu_pid = project_id.clone();
                                    let menu_name = project.name().to_string();
                                    let menu_view = cx.entity();
                                    let is_active = active_project_id.as_ref() == Some(&project_id);

                                    let info = self.project_info_cache.get(&project_id);
                                    let stack = info.map(|i| i.stack()).unwrap_or(ProjectStack::Folder);
                                    let git_branch = info.and_then(|i| i.git_branch().map(str::to_string));
                                    let git_dirty = info.map(|i| i.git_dirty()).unwrap_or(false);
                                    let tasks = info
                                        .map(|i| i.tasks().iter().take(4).cloned().collect::<Vec<_>>())
                                        .unwrap_or_default();

                                    let (stack_icon, stack_color) = match stack {
                                        ProjectStack::Android => (LucideIcon::Smartphone, theme.success),
                                        ProjectStack::React => (LucideIcon::Atom, theme.primary_hover),
                                        ProjectStack::Vue => (LucideIcon::Box, theme.success),
                                        ProjectStack::Rust => (LucideIcon::Cpu, theme.warning),
                                        ProjectStack::Node | ProjectStack::Python | ProjectStack::Go => {
                                            (LucideIcon::Box, theme.success)
                                        }
                                        ProjectStack::DotNet | ProjectStack::Docker => {
                                            (LucideIcon::Cpu, theme.primary)
                                        }
                                        ProjectStack::Folder => (LucideIcon::Folder, theme.primary),
                                    };

                                    h_flex()
                                        .id(SharedString::from(format!(
                                            "project-card-{}",
                                            project_id.as_str()
                                        )))
                                        .w_full()
                                        .gap_2()
                                        .px_2p5()
                                        .py_2()
                                        .rounded_lg()
                                        .border_1()
                                        .border_color(if is_active {
                                            theme.border
                                        } else {
                                            theme.sidebar
                                        })
                                        .when(is_active, |row| row.bg(theme.secondary).shadow_sm())
                                        .hover(|row| row.bg(theme.secondary.opacity(0.65)))
                                        .on_drag(
                                            DraggedProject {
                                                id: drag_pid,
                                                name: drag_name,
                                            },
                                            |dragged, _, _, cx| {
                                                cx.new(|_| DragPreview(dragged.name.clone()))
                                            },
                                        )
                                        .drag_over::<DraggedProject>(|style, _, _, cx| {
                                            style.border_t_2().border_color(cx.theme().primary)
                                        })
                                        .on_drop(cx.listener(
                                            move |this, dragged: &DraggedProject, _, cx| {
                                                if this.model.reorder_project(&dragged.id, &drop_pid)
                                                {
                                                    this.persist();
                                                    cx.notify();
                                                }
                                            },
                                        ))
                                        .context_menu(move |menu, _, cx| {
                                            let open_view = menu_view.clone();
                                            let open_pid = menu_pid.clone();
                                            let files_view = menu_view.clone();
                                            let files_pid = menu_pid.clone();
                                            let env_view = menu_view.clone();
                                            let env_pid = menu_pid.clone();
                                            let up_view = menu_view.clone();
                                            let up_pid = menu_pid.clone();
                                            let dn_view = menu_view.clone();
                                            let dn_pid = menu_pid.clone();
                                            let rm_view = menu_view.clone();
                                            let rm_pid = menu_pid.clone();
                                            let rm_name = menu_name.clone();
                                            let available_clis: Vec<CliProfile> = menu_view
                                                .read(cx)
                                                .detected_clis
                                                .iter()
                                                .filter(|d| d.available)
                                                .map(|d| d.profile.clone())
                                                .collect();
                                            let mut built = menu.item(
                                                PopupMenuItem::new("New Terminal Tab").on_click(
                                                    move |_, window, cx| {
                                                        open_view.update(cx, |this, cx| {
                                                            this.open_tab_in_project(
                                                                &open_pid, window, cx,
                                                            );
                                                        });
                                                    },
                                                ),
                                            );
                                            if !available_clis.is_empty() {
                                                built = built.separator();
                                                for cli in available_clis {
                                                    let cli_view = menu_view.clone();
                                                    let cli_pid = menu_pid.clone();
                                                    let cli_id = cli.id.clone();
                                                    built = built.item(
                                                        PopupMenuItem::new(format!(
                                                            "Launch {}",
                                                            cli.name
                                                        ))
                                                        .on_click(move |_, window, cx| {
                                                            cli_view.update(cx, |this, cx| {
                                                                this.open_cli_tab_in_project(
                                                                    &cli_pid, &cli_id, window, cx,
                                                                );
                                                            });
                                                        }),
                                                    );
                                                }
                                            }
                                            built
                                                .separator()
                                                .item(PopupMenuItem::new("Explore Files").on_click(
                                                move |_, _, cx| {
                                                    files_view.update(cx, |this, cx| {
                                                        this.model.select_project(&files_pid);
                                                        this.sync_panels_to_active_project(cx);
                                                        this.switch_sidebar_panel(
                                                            SidebarPanel::Files,
                                                            cx,
                                                        );
                                                    });
                                                },
                                            ))
                                            .item(PopupMenuItem::new("Inspect .env").on_click(
                                                move |_, window, cx| {
                                                    env_view.update(cx, |this, cx| {
                                                        this.open_env_inspector(
                                                            &env_pid, window, cx,
                                                        );
                                                    });
                                                },
                                            ))
                                            .separator()
                                            .item(PopupMenuItem::new("Move Up").on_click(
                                                move |_, _, cx| {
                                                    up_view.update(cx, |this, cx| {
                                                        if this.model.move_project_up(&up_pid) {
                                                            this.persist();
                                                            cx.notify();
                                                        }
                                                    });
                                                },
                                            ))
                                            .item(PopupMenuItem::new("Move Down").on_click(
                                                move |_, _, cx| {
                                                    dn_view.update(cx, |this, cx| {
                                                        if this.model.move_project_down(&dn_pid) {
                                                            this.persist();
                                                            cx.notify();
                                                        }
                                                    });
                                                },
                                            ))
                                            .separator()
                                            .item(
                                                PopupMenuItem::new("Remove Workspace").on_click(
                                                    move |_, window, cx| {
                                                        rm_view.update(cx, |this, cx| {
                                                            this.confirm_remove_project(
                                                                rm_pid.clone(),
                                                                rm_name.clone(),
                                                                window,
                                                                cx,
                                                            );
                                                        });
                                                    },
                                                ),
                                            )
                                        })
                                        .when(is_active, |row| {
                                            row.child(
                                                div()
                                                    .w(px(3.))
                                                    .h_full()
                                                    .flex_shrink_0()
                                                    .rounded_full()
                                                    .bg(theme.primary),
                                            )
                                        })
                                        .child(
                                            v_flex()
                                                .flex_1()
                                                .min_w_0()
                                                .gap_1p5()
                                                .child(
                                                    h_flex()
                                                        .w_full()
                                                        .justify_between()
                                                        .gap_1()
                                                        .child(
                                                            h_flex()
                                                                .id(SharedString::from(format!(
                                                                    "project-open-{}",
                                                                    project_id.as_str()
                                                                )))
                                                                .flex_1()
                                                                .overflow_hidden()
                                                                .gap_2()
                                                                .cursor_pointer()
                                                                .on_click(cx.listener(move |this, _, window, cx| {
                                                                    this.activate_or_open_project(
                                                                        &click_id,
                                                                        window,
                                                                        cx,
                                                                    );
                                                                }))
                                                                .child(
                                                                    Icon::new(stack_icon)
                                                                        .small()
                                                                        .text_color(stack_color),
                                                                )
                                                                .child(
                                                                    div()
                                                                        .text_xs()
                                                                        .font_semibold()
                                                                        .text_color(theme.foreground)
                                                                        .child(project.name().to_string()),
                                                                ),
                                                        )
                                                        .child(
                                                            h_flex()
                                                                .gap_0p5()
                                                                .child(
                                                                    Button::new(SharedString::from(format!(
                                                                        "files-{}",
                                                                        project_id.as_str()
                                                                    )))
                                                                    .xsmall()
                                                                    .ghost()
                                                                    .icon(LucideIcon::FolderTree)
                                                                    .tooltip("Explore Files")
                                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                                        this.model.select_project(&files_id);
                                                                        this.sync_panels_to_active_project(cx);
                                                                        this.switch_sidebar_panel(
                                                                            SidebarPanel::Files,
                                                                            cx,
                                                                        );
                                                                    })),
                                                                )
                                                                .child(
                                                                    Button::new(SharedString::from(format!(
                                                                        "zap-{}",
                                                                        project_id.as_str()
                                                                    )))
                                                                    .xsmall()
                                                                    .ghost()
                                                                    .icon(LucideIcon::Zap)
                                                                    .tooltip("New Terminal Tab")
                                                                    .on_click(cx.listener(move |this, _, window, cx| {
                                                                        this.open_tab_in_project(
                                                                            &zap_id,
                                                                            window,
                                                                            cx,
                                                                        );
                                                                    })),
                                                                )
                                                                .child(
                                                                    Button::new(SharedString::from(format!(
                                                                        "remove-project-{}",
                                                                        project_id.as_str()
                                                                    )))
                                                                    .xsmall()
                                                                    .ghost()
                                                                    .icon(LucideIcon::Close)
                                                                    .tooltip("Remove Workspace")
                                                                    .on_click(cx.listener(move |this, _, window, cx| {
                                                                        this.confirm_remove_project(
                                                                            remove_id.clone(),
                                                                            remove_name.clone(),
                                                                            window,
                                                                            cx,
                                                                        );
                                                                    })),
                                                                ),
                                                        ),
                                                )
                                                .children(git_branch.map(|branch| {
                                                    let dot_color = if git_dirty {
                                                        theme.warning
                                                    } else {
                                                        theme.success
                                                    };
                                                    let label = if git_dirty {
                                                        format!("{branch} *")
                                                    } else {
                                                        branch
                                                    };
                                                    h_flex().pl_5().child(
                                                        h_flex()
                                                            .px_2()
                                                            .py_0p5()
                                                            .gap_1p5()
                                                            .items_center()
                                                            .rounded_md()
                                                            .bg(theme.background.opacity(0.75))
                                                            .border_1()
                                                            .border_color(theme.border)
                                                            .child(
                                                                Icon::new(LucideIcon::GitBranch)
                                                                    .xsmall()
                                                                    .text_color(theme.muted_foreground),
                                                            )
                                                            .child(
                                                                div()
                                                                    .font_family("Consolas")
                                                                    .text_xs()
                                                                    .text_color(theme.sidebar_foreground)
                                                                    .child(label),
                                                            )
                                                            .child(
                                                                div()
                                                                    .w(px(5.))
                                                                    .h(px(5.))
                                                                    .rounded_full()
                                                                    .bg(dot_color),
                                                            ),
                                                    )
                                                }))
                                                .children((!tasks.is_empty()).then(|| {
                                                    h_flex().pl_5().gap_1().flex_wrap().children(
                                                        tasks.into_iter().map(|task| {
                                                            let task_pid = project_id.clone();
                                                            let task_cmd = task.command().to_string();
                                                            let task_id: SharedString = format!(
                                                                "pill-{}-{}",
                                                                project_id.as_str(),
                                                                task.name()
                                                            )
                                                            .into();
                                                            h_flex()
                                                                .id(task_id)
                                                                .px_2()
                                                                .py_0p5()
                                                                .rounded_md()
                                                                .bg(theme.background.opacity(0.75))
                                                                .border_1()
                                                                .border_color(theme.border)
                                                                .cursor_pointer()
                                                                .hover(|el| {
                                                                    el.bg(theme.muted).border_color(
                                                                        theme.primary.opacity(0.6),
                                                                    )
                                                                })
                                                                .on_click(cx.listener(
                                                                    move |this, _, window, cx| {
                                                                        this.run_task_in_project(
                                                                            &task_pid,
                                                                            &task_cmd,
                                                                            window,
                                                                            cx,
                                                                        );
                                                                    },
                                                                ))
                                                                .child(
                                                                    div()
                                                                        .text_xs()
                                                                        .text_color(theme.sidebar_foreground)
                                                                        .child(task.name().to_string()),
                                                                )
                                                        }),
                                                    )
                                                })),
                                        )
                                }))
                            })
                    }))
            })
    }

    fn render_sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let active_panel = self.sidebar_panel;
        let width = self.model.settings().sidebar_width();
        let panel_body = match active_panel {
            SidebarPanel::Workspaces => self.render_workspaces_panel(cx).into_any_element(),
            SidebarPanel::Files => self.file_explorer.clone().into_any_element(),
            SidebarPanel::Git => self.git_panel.clone().into_any_element(),
            SidebarPanel::Ports => self.port_panel.clone().into_any_element(),
        };

        let theme = cx.theme();

        v_flex()
            .w(px(width as f32))
            .h_full()
            .flex_shrink_0()
            .overflow_hidden()
            .rounded_xl()
            .bg(theme.sidebar)
            .border_1()
            .border_color(theme.border)
            .shadow_sm()
            .child(
                h_flex()
                    .h(px(34.))
                    .px_3()
                    .justify_between()
                    .border_b_1()
                    .border_color(theme.border)
                    .child(
                        div()
                            .text_xs()
                            .font_semibold()
                            .text_color(theme.muted_foreground)
                            .child(active_panel.title()),
                    )
                    .child(
                        Button::new("sidebar-new-tab")
                            .xsmall()
                            .ghost()
                            .icon(LucideIcon::Plus)
                            .tooltip("New Terminal Tab")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_new_tab(window, cx);
                            })),
                    ),
            )
            .child(panel_body)
    }

    fn render_workspace_header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let active_tab_id = self.model.active_tab_id().cloned();
        let has_active_tab = active_tab_id.is_some();
        let broadcast = self.model.broadcast_mode();
        let zoomed = self.model.zoomed_pane_id().is_some();
        let theme = cx.theme();
        let header_menu_view = cx.entity();

        h_flex()
            .id("workspace-header-bar")
            .h(px(44.))
            .w_full()
            .flex_shrink_0()
            .px_3()
            .justify_between()
            .items_center()
            .border_b_1()
            .border_color(theme.border)
            .context_menu(move |menu, _, _| {
                let tab_view = header_menu_view.clone();
                let sh_view = header_menu_view.clone();
                let sv_view = header_menu_view.clone();
                let pal_view = header_menu_view.clone();
                menu.item(PopupMenuItem::new("New Terminal Tab").on_click(
                    move |_, window, cx| {
                        tab_view.update(cx, |this, cx| {
                            this.open_new_tab(window, cx);
                        });
                    },
                ))
                .item(
                    PopupMenuItem::new("Split Horizontally").on_click(move |_, window, cx| {
                        sh_view.update(cx, |this, cx| {
                            this.split_active_pane(SplitDirection::Horizontal, window, cx);
                        });
                    }),
                )
                .item(
                    PopupMenuItem::new("Split Vertically").on_click(move |_, window, cx| {
                        sv_view.update(cx, |this, cx| {
                            this.split_active_pane(SplitDirection::Vertical, window, cx);
                        });
                    }),
                )
                .separator()
                .item(PopupMenuItem::new("Command Palette").on_click(
                    move |_, window, cx| {
                        pal_view.update(cx, |this, cx| {
                            this.open_palette(window, cx);
                        });
                    },
                ))
            })
            .child(
                h_flex()
                    .gap_1p5()
                    .items_center()
                    .overflow_hidden()
                    .children(self.model.tabs().iter().map(|tab| {
                        let tab_id = tab.id().clone();
                        let close_tab_id = tab_id.clone();
                        let menu_tab_id = tab_id.clone();
                        let drag_tid = tab_id.clone();
                        let drop_tid = tab_id.clone();
                        let drag_title = tab.title().to_string();
                        let menu_view = cx.entity();
                        let is_active = active_tab_id.as_ref() == Some(&tab_id);
                        let tab_activity = {
                            let pane_ids = self
                                .model
                                .tab_pane_tree(&tab_id)
                                .map(|tree| tree.pane_ids())
                                .unwrap_or_default();
                            let mut activity = TerminalActivity::Blank;
                            for pid in pane_ids {
                                if let Some(term) = self.terminals.get(&pid) {
                                    match term.read(cx).activity_state() {
                                        TerminalActivity::NeedsConfirmation => {
                                            activity = TerminalActivity::NeedsConfirmation;
                                            break;
                                        }
                                        TerminalActivity::Running => {
                                            activity = TerminalActivity::Running;
                                        }
                                        TerminalActivity::Complete => {
                                            if activity == TerminalActivity::Blank {
                                                activity = TerminalActivity::Complete;
                                            }
                                        }
                                        TerminalActivity::Blank => {}
                                    }
                                }
                            }
                            activity
                        };
                        let element_id: SharedString = format!("tab-{}", tab_id.as_str()).into();
                        let close_btn_id: SharedString =
                            format!("close-tab-{}", tab_id.as_str()).into();

                        v_flex()
                            .id(element_id)
                            .h(px(30.))
                            .rounded_lg()
                            .overflow_hidden()
                            .cursor_pointer()
                            .border_1()
                            .border_color(if is_active {
                                theme.border
                            } else {
                                theme.sidebar
                            })
                            .bg(if is_active {
                                theme.secondary
                            } else {
                                theme.sidebar
                            })
                            .when(is_active, |item| item.shadow_sm())
                            .hover(|item| item.bg(theme.secondary.opacity(0.65)))
                            .on_drag(
                                DraggedTab {
                                    id: drag_tid,
                                    title: drag_title,
                                },
                                |dragged, _, _, cx| cx.new(|_| DragPreview(dragged.title.clone())),
                            )
                            .drag_over::<DraggedTab>(|style, _, _, cx| {
                                style.border_l_2().border_color(cx.theme().primary)
                            })
                            .on_drop(cx.listener(move |this, dragged: &DraggedTab, _, cx| {
                                if this.model.reorder_tab(&dragged.id, &drop_tid) {
                                    this.persist();
                                    cx.notify();
                                }
                            }))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.select_tab(&tab_id, window, cx);
                            }))
                            .context_menu(move |menu, _, _| {
                                let sh_view = menu_view.clone();
                                let sh_tid = menu_tab_id.clone();
                                let sv_view = menu_view.clone();
                                let sv_tid = menu_tab_id.clone();
                                let ren_view = menu_view.clone();
                                let ren_tid = menu_tab_id.clone();
                                let cls_view = menu_view.clone();
                                let cls_tid = menu_tab_id.clone();
                                menu.item(
                                    PopupMenuItem::new("Split Horizontally").on_click(
                                        move |_, window, cx| {
                                            sh_view.update(cx, |this, cx| {
                                                this.select_tab(&sh_tid, window, cx);
                                                this.split_active_pane(
                                                    SplitDirection::Horizontal,
                                                    window,
                                                    cx,
                                                );
                                            });
                                        },
                                    ),
                                )
                                .item(PopupMenuItem::new("Split Vertically").on_click(
                                    move |_, window, cx| {
                                        sv_view.update(cx, |this, cx| {
                                            this.select_tab(&sv_tid, window, cx);
                                            this.split_active_pane(
                                                SplitDirection::Vertical,
                                                window,
                                                cx,
                                            );
                                        });
                                    },
                                ))
                                .item(PopupMenuItem::new("Rename Tab").on_click(
                                    move |_, window, cx| {
                                        ren_view.update(cx, |this, cx| {
                                            this.select_tab(&ren_tid, window, cx);
                                            this.prompt_rename_active_tab(window, cx);
                                        });
                                    },
                                ))
                                .separator()
                                .item(PopupMenuItem::new("Close Tab").on_click(
                                    move |_, window, cx| {
                                        cls_view.update(cx, |this, cx| {
                                            this.close_tab(&cls_tid, window, cx);
                                        });
                                    },
                                ))
                            })
                            .child(
                                h_flex()
                                    .flex_1()
                                    .px_2p5()
                                    .gap_2()
                                    .items_center()
                                    .child(
                                        Icon::new(LucideIcon::SquareTerminal)
                                            .xsmall()
                                            .text_color(if is_active {
                                                theme.primary_hover
                                            } else {
                                                theme.muted_foreground
                                            }),
                                    )
                                    .child(match tab_activity {
                                        TerminalActivity::Blank => div()
                                            .w(px(6.))
                                            .h(px(6.))
                                            .flex_shrink_0()
                                            .rounded_full()
                                            .border_1()
                                            .border_color(theme.muted_foreground.opacity(0.45))
                                            .into_any_element(),
                                        TerminalActivity::Running => h_flex()
                                            .px_1()
                                            .gap_1()
                                            .items_center()
                                            .rounded_sm()
                                            .bg(theme.primary.opacity(0.16))
                                            .child(
                                                div()
                                                    .w(px(5.))
                                                    .h(px(5.))
                                                    .rounded_full()
                                                    .bg(theme.primary),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(10.))
                                                    .font_semibold()
                                                    .text_color(theme.primary_hover)
                                                    .child("RUN"),
                                            )
                                            .into_any_element(),
                                        TerminalActivity::NeedsConfirmation => h_flex()
                                            .px_1()
                                            .gap_1()
                                            .items_center()
                                            .rounded_sm()
                                            .bg(theme.warning.opacity(0.22))
                                            .child(
                                                div()
                                                    .w(px(5.))
                                                    .h(px(5.))
                                                    .rounded_full()
                                                    .bg(theme.warning),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(10.))
                                                    .font_bold()
                                                    .text_color(theme.warning)
                                                    .child("CONFIRM"),
                                            )
                                            .into_any_element(),
                                        TerminalActivity::Complete => h_flex()
                                            .px_1()
                                            .gap_1()
                                            .items_center()
                                            .rounded_sm()
                                            .bg(theme.success.opacity(0.18))
                                            .child(
                                                div()
                                                    .w(px(5.))
                                                    .h(px(5.))
                                                    .rounded_full()
                                                    .bg(theme.success),
                                            )
                                            .child(
                                                div()
                                                    .text_size(px(10.))
                                                    .font_semibold()
                                                    .text_color(theme.success)
                                                    .child("DONE"),
                                            )
                                            .into_any_element(),
                                    })
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_medium()
                                            .text_color(if is_active {
                                                theme.foreground
                                            } else {
                                                theme.muted_foreground
                                            })
                                            .child(tab.title().to_string()),
                                    )
                                    .child(
                                        Button::new(close_btn_id)
                                            .xsmall()
                                            .ghost()
                                            .icon(IconName::Close)
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                this.close_tab(&close_tab_id, window, cx);
                                            })),
                                    ),
                            )
                            .when(is_active, |item| {
                                item.child(
                                    h_flex()
                                        .w_full()
                                        .px_2p5()
                                        .pb_0p5()
                                        .child(
                                            div()
                                                .w_full()
                                                .h(px(2.))
                                                .rounded_full()
                                                .bg(theme.primary),
                                        ),
                                )
                            })
                    })),
            )
            .child(
                h_flex()
                    .gap_1p5()
                    .items_center()
                    .flex_shrink_0()
                    .children(has_active_tab.then(|| {
                        h_flex()
                            .gap_1()
                            .items_center()
                            .child(
                                Button::new("ws-split-h")
                                    .xsmall()
                                    .outline()
                                    .icon(LucideIcon::Columns2)
                                    .label("Split")
                                    .tooltip("Split Horizontally (Ctrl+Shift+D)")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.split_active_pane(
                                            SplitDirection::Horizontal,
                                            window,
                                            cx,
                                        );
                                    })),
                            )
                            .child(
                                Button::new("ws-worktree")
                                    .xsmall()
                                    .outline()
                                    .icon(LucideIcon::GitBranch)
                                    .label("Worktree")
                                    .tooltip("Open Git & Worktrees")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.switch_sidebar_panel(SidebarPanel::Git, cx);
                                    })),
                            )
                            .child(
                                Button::new("ws-split-v")
                                    .xsmall()
                                    .ghost()
                                    .icon(LucideIcon::Rows2)
                                    .tooltip("Split Vertically (Ctrl+Shift+E)")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.split_active_pane(
                                            SplitDirection::Vertical,
                                            window,
                                            cx,
                                        );
                                    })),
                            )
                            .child({
                                let btn = Button::new("ws-zoom")
                                    .xsmall()
                                    .icon(if zoomed {
                                        LucideIcon::Minimize2
                                    } else {
                                        LucideIcon::Maximize2
                                    })
                                    .tooltip("Toggle Pane Zoom (Ctrl+Shift+Z)")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.toggle_zoom_pane(cx);
                                    }));
                                if zoomed { btn.primary() } else { btn.ghost() }
                            })
                            .child({
                                let btn = Button::new("ws-broadcast")
                                    .xsmall()
                                    .icon(LucideIcon::Radio)
                                    .tooltip("Broadcast Input to All Panes (Ctrl+Shift+B)")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.toggle_broadcast(window, cx);
                                    }));
                                if broadcast { btn.primary() } else { btn.ghost() }
                            })
                            .child(
                                Button::new("ws-find")
                                    .xsmall()
                                    .ghost()
                                    .icon(LucideIcon::Search)
                                    .tooltip("Find in Terminal (Ctrl+Shift+F)")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        if let Some(pane_id) = this.model.active_pane_id()
                                            && let Some(term) = this.terminals.get(&pane_id)
                                        {
                                            term.update(cx, |t, cx| t.toggle_search(window, cx));
                                        }
                                    })),
                            )
                    }))
                    .child(
                        Button::new("tabbar-new-tab")
                            .xsmall()
                            .ghost()
                            .icon(IconName::Plus)
                            .tooltip("New Terminal Tab (Ctrl+Shift+T)")
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_new_tab(window, cx);
                            })),
                    )
                    .child({
                        let available_clis: Vec<CliProfile> = self
                            .detected_clis
                            .iter()
                            .filter(|d| d.available)
                            .map(|d| d.profile.clone())
                            .collect();
                        let cli_view = cx.entity();
                        Button::new("tabbar-launch-cli")
                            .xsmall()
                            .ghost()
                            .icon(LucideIcon::Sparkles)
                            .label("AI")
                            .tooltip("Right-click or click to launch an AI CLI (Agy, Claude, Codex, ...)")
                            .on_click(cx.listener(move |this, _, window, cx| {
                                if let Some(first) = available_clis.first() {
                                    this.open_cli_tab_in_active_project(&first.id, window, cx);
                                } else {
                                    this.open_palette(window, cx);
                                }
                            }))
                            .context_menu(move |mut menu, _, cx| {
                                let detected = cli_view.read(cx).detected_clis.clone();
                                let items: Vec<CliProfile> = if detected.iter().any(|d| d.available) {
                                    detected
                                        .into_iter()
                                        .filter(|d| d.available)
                                        .map(|d| d.profile)
                                        .collect()
                                } else {
                                    CliProfile::builtin_presets()
                                };
                                for profile in items {
                                    let pid = profile.id.clone();
                                    let label = format!("Launch {}", profile.name);
                                    let target_view = cli_view.clone();
                                    menu = menu.item(PopupMenuItem::new(label).on_click(
                                        move |_, window, cx| {
                                            target_view.update(cx, |this, cx| {
                                                this.open_cli_tab_in_active_project(
                                                    &pid, window, cx,
                                                );
                                            });
                                        },
                                    ));
                                }
                                menu
                            })
                    }),
            )
    }

    fn render_pane_node(
        &self,
        node: &PaneNode,
        path: Vec<bool>,
        active_pane: Option<&PaneId>,
        is_split: bool,
        cx: &mut Context<Self>,
    ) -> gpui_kit::AnyElement {
        match node {
            PaneNode::Leaf(pane_id) => {
                let theme = cx.theme();
                let sidebar_bg = theme.sidebar;
                let secondary_bg = theme.secondary.opacity(0.45);
                let border = theme.border;
                let primary = theme.primary;
                let muted_fg = theme.muted_foreground;
                let fg = theme.foreground;
                let is_active = is_split && active_pane == Some(pane_id);
                let pane_id_click = pane_id.clone();
                let pane_id_close = pane_id.clone();
                let close_btn_id: SharedString =
                    format!("close-pane-{}", pane_id.as_str()).into();
                let preview_pane = self.preview_panes.get(pane_id).cloned();
                let pane_label: String = preview_pane
                    .as_ref()
                    .and_then(|p| p.path().file_name())
                    .and_then(|n| n.to_str())
                    .map(ToString::to_string)
                    .unwrap_or_else(|| {
                        self.model
                            .active_tab()
                            .map(|t| t.shell().label().to_string())
                            .unwrap_or_else(|| "Terminal".to_string())
                    });
                let terminal = self.terminals.get(pane_id).cloned();

                v_flex()
                    .id(SharedString::from(format!("pane-wrap-{}", pane_id.as_str())))
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .size_full()
                    .overflow_hidden()
                    .bg(sidebar_bg)
                    .on_mouse_down(
                        gpui_kit::MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.model.set_active_pane(&pane_id_click);
                            cx.notify();
                        }),
                    )
                    .when(is_split, |pane| {
                        pane.child(
                            div()
                                .w_full()
                                .h(px(2.))
                                .flex_shrink_0()
                                .bg(if is_active { primary } else { sidebar_bg }),
                        )
                        .child(
                            h_flex()
                                .h(px(26.))
                                .w_full()
                                .flex_shrink_0()
                                .px_2p5()
                                .justify_between()
                                .items_center()
                                .bg(secondary_bg)
                                .border_b_1()
                                .border_color(border)
                                .child(
                                    h_flex()
                                        .gap_1p5()
                                        .items_center()
                                        .child(
                                            div()
                                                .w(px(6.))
                                                .h(px(6.))
                                                .rounded_full()
                                                .bg(if is_active {
                                                    primary
                                                } else {
                                                    muted_fg.opacity(0.4)
                                                }),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(if is_active { fg } else { muted_fg })
                                                .child(pane_label),
                                        ),
                                )
                                .child(
                                    Button::new(close_btn_id)
                                        .xsmall()
                                        .ghost()
                                        .icon(IconName::Close)
                                        .tooltip("Close Split Pane (Ctrl+Shift+X)")
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.close_pane(&pane_id_close, window, cx);
                                        })),
                                ),
                        )
                    })
                    .child(match preview_pane {
                        Some(PreviewPane::Image(img_path)) => {
                            let copy_path = img_path.to_string_lossy().to_string();
                            let reveal_path = img_path.clone();
                            let img_id_suffix = pane_id.as_str().to_string();
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .min_h_0()
                                .size_full()
                                .overflow_hidden()
                                .bg(cx.theme().background)
                                .child(
                                    div()
                                        .flex()
                                        .flex_1()
                                        .min_w_0()
                                        .min_h_0()
                                        .size_full()
                                        .p_4()
                                        .items_center()
                                        .justify_center()
                                        .overflow_hidden()
                                        .child(
                                            gpui_kit::img(img_path)
                                                .object_fit(gpui_kit::ObjectFit::Contain)
                                                .max_w_full()
                                                .max_h_full(),
                                        ),
                                )
                                .child(
                                    h_flex()
                                        .h(px(30.))
                                        .w_full()
                                        .flex_shrink_0()
                                        .px_2p5()
                                        .gap_2()
                                        .justify_between()
                                        .items_center()
                                        .border_t_1()
                                        .border_color(border)
                                        .bg(secondary_bg)
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .overflow_hidden()
                                                .font_family("Consolas")
                                                .text_xs()
                                                .text_color(muted_fg)
                                                .child(copy_path.clone()),
                                        )
                                        .child(
                                            h_flex()
                                                .gap_1()
                                                .flex_shrink_0()
                                                .child(
                                                    Button::new(SharedString::from(format!(
                                                        "img-copy-{img_id_suffix}"
                                                    )))
                                                    .xsmall()
                                                    .ghost()
                                                    .icon(LucideIcon::Copy)
                                                    .tooltip("Copy Image Path")
                                                    .on_click(move |_, window, cx| {
                                                        cx.write_to_clipboard(
                                                            ClipboardItem::new_string(
                                                                copy_path.clone(),
                                                            ),
                                                        );
                                                        window.push_notification(
                                                            "Copied image path",
                                                            cx,
                                                        );
                                                    }),
                                                )
                                                .child(
                                                    Button::new(SharedString::from(format!(
                                                        "img-reveal-{img_id_suffix}"
                                                    )))
                                                    .xsmall()
                                                    .ghost()
                                                    .icon(LucideIcon::ExternalLink)
                                                    .tooltip("Reveal in Explorer")
                                                    .on_click(move |_, _, _| {
                                                        reveal_in_explorer(&reveal_path);
                                                    }),
                                                ),
                                        ),
                                )
                                .into_any_element()
                        }
                        Some(PreviewPane::Text {
                            path,
                            content,
                            lines,
                            truncated,
                        }) => {
                            let path_str = path.to_string_lossy().to_string();
                            let reveal_path = path.clone();
                            let id_suffix = pane_id.as_str().to_string();
                            let scroll_id: SharedString =
                                format!("text-preview-scroll-{id_suffix}").into();
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .min_h_0()
                                .size_full()
                                .overflow_hidden()
                                .bg(cx.theme().background)
                                .child(
                                    v_flex()
                                        .id(scroll_id)
                                        .flex_1()
                                        .min_w_0()
                                        .min_h_0()
                                        .overflow_y_scroll()
                                        .p_3()
                                        .gap_0p5()
                                        .children(lines.into_iter().enumerate().map(|(i, line)| {
                                            h_flex()
                                                .w_full()
                                                .gap_3()
                                                .items_start()
                                                .child(
                                                    div()
                                                        .w(px(36.))
                                                        .flex_shrink_0()
                                                        .font_family("Consolas")
                                                        .text_xs()
                                                        .text_color(muted_fg.opacity(0.6))
                                                        .child(format!("{:>4}", i + 1)),
                                                )
                                                .child(
                                                    div()
                                                        .flex_1()
                                                        .min_w_0()
                                                        .font_family("Consolas")
                                                        .text_xs()
                                                        .text_color(fg)
                                                        .child(line),
                                                )
                                        }))
                                        .when(truncated, |col| {
                                            col.child(
                                                div()
                                                    .pt_2()
                                                    .text_xs()
                                                    .text_color(muted_fg)
                                                    .child("Preview truncated at 600 lines / 128 KiB."),
                                            )
                                        }),
                                )
                                .child(
                                    h_flex()
                                        .h(px(30.))
                                        .w_full()
                                        .flex_shrink_0()
                                        .px_2p5()
                                        .gap_2()
                                        .justify_between()
                                        .items_center()
                                        .border_t_1()
                                        .border_color(border)
                                        .bg(secondary_bg)
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .overflow_hidden()
                                                .font_family("Consolas")
                                                .text_xs()
                                                .text_color(muted_fg)
                                                .child(path_str.clone()),
                                        )
                                        .child(
                                            h_flex()
                                                .gap_1()
                                                .flex_shrink_0()
                                                .child(
                                                    Button::new(SharedString::from(format!(
                                                        "txt-copy-body-{id_suffix}"
                                                    )))
                                                    .xsmall()
                                                    .ghost()
                                                    .label("Copy")
                                                    .tooltip("Copy File Content")
                                                    .on_click(move |_, window, cx| {
                                                        cx.write_to_clipboard(
                                                            ClipboardItem::new_string(
                                                                content.clone(),
                                                            ),
                                                        );
                                                        window.push_notification(
                                                            "Copied file content",
                                                            cx,
                                                        );
                                                    }),
                                                )
                                                .child(
                                                    Button::new(SharedString::from(format!(
                                                        "txt-copy-path-{id_suffix}"
                                                    )))
                                                    .xsmall()
                                                    .ghost()
                                                    .icon(LucideIcon::Copy)
                                                    .tooltip("Copy File Path")
                                                    .on_click(move |_, window, cx| {
                                                        cx.write_to_clipboard(
                                                            ClipboardItem::new_string(
                                                                path_str.clone(),
                                                            ),
                                                        );
                                                        window.push_notification(
                                                            "Copied file path",
                                                            cx,
                                                        );
                                                    }),
                                                )
                                                .child(
                                                    Button::new(SharedString::from(format!(
                                                        "txt-reveal-{id_suffix}"
                                                    )))
                                                    .xsmall()
                                                    .ghost()
                                                    .icon(LucideIcon::ExternalLink)
                                                    .tooltip("Reveal in Explorer")
                                                    .on_click(move |_, _, _| {
                                                        reveal_in_explorer(&reveal_path);
                                                    }),
                                                ),
                                        ),
                                )
                                .into_any_element()
                        }
                        None => div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .min_h_0()
                            .size_full()
                            .overflow_hidden()
                            .children(terminal)
                            .into_any_element(),
                    })
                    .into_any_element()
            }
            PaneNode::Split {
                direction,
                ratio,
                first,
                second,
            } => {
                let border = cx.theme().border;
                let primary = cx.theme().primary;
                let ratio_val = *ratio;
                let is_dragging = self
                    .resizing_split
                    .as_ref()
                    .is_some_and(|s| s.path == path);

                let mut left_path = path.clone();
                left_path.push(false);
                let mut right_path = path.clone();
                right_path.push(true);

                let first_el = self.render_pane_node(first, left_path, active_pane, true, cx);
                let second_el = self.render_pane_node(second, right_path, active_pane, true, cx);

                let divider_id: SharedString = format!(
                    "split-div-{}",
                    path.iter()
                        .map(|b| if *b { '1' } else { '0' })
                        .collect::<String>()
                )
                .into();
                let dir_copy = *direction;
                let drag_path = path;
                let line_bg = if is_dragging { primary } else { border };

                let container = div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .size_full()
                    .overflow_hidden();

                match direction {
                    SplitDirection::Horizontal => {
                        let first_wrap = div()
                            .flex()
                            .flex_col()
                            .w(gpui_kit::relative(ratio_val))
                            .h_full()
                            .flex_shrink_0()
                            .min_w_0()
                            .min_h_0()
                            .overflow_hidden()
                            .child(first_el);
                        let second_wrap = div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .h_full()
                            .min_w_0()
                            .min_h_0()
                            .overflow_hidden()
                            .child(second_el);
                        let divider = h_flex()
                            .id(divider_id)
                            .w(px(6.))
                            .h_full()
                            .flex_shrink_0()
                            .justify_center()
                            .items_center()
                            .cursor_col_resize()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                                    if event.click_count == 2 {
                                        this.model.set_active_split_ratio(&drag_path, 0.5);
                                        this.resizing_split = None;
                                        this.sync_terminal_layouts(window, cx);
                                        cx.notify();
                                    } else {
                                        this.resizing_split = Some(SplitResizeState {
                                            path: drag_path.clone(),
                                            direction: dir_copy,
                                            start_pos: f32::from(event.position.x),
                                            start_ratio: ratio_val,
                                        });
                                        cx.notify();
                                    }
                                }),
                            )
                            .child(
                                div()
                                    .w(px(1.))
                                    .h_full()
                                    .bg(line_bg)
                                    .hover(move |el| el.w(px(2.)).bg(primary)),
                            );
                        container
                            .flex_row()
                            .child(first_wrap)
                            .child(divider)
                            .child(second_wrap)
                            .into_any_element()
                    }
                    SplitDirection::Vertical => {
                        let first_wrap = div()
                            .flex()
                            .flex_col()
                            .h(gpui_kit::relative(ratio_val))
                            .w_full()
                            .flex_shrink_0()
                            .min_w_0()
                            .min_h_0()
                            .overflow_hidden()
                            .child(first_el);
                        let second_wrap = div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .w_full()
                            .min_w_0()
                            .min_h_0()
                            .overflow_hidden()
                            .child(second_el);
                        let divider = v_flex()
                            .id(divider_id)
                            .h(px(6.))
                            .w_full()
                            .flex_shrink_0()
                            .justify_center()
                            .items_center()
                            .cursor_row_resize()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                                    if event.click_count == 2 {
                                        this.model.set_active_split_ratio(&drag_path, 0.5);
                                        this.resizing_split = None;
                                        this.sync_terminal_layouts(window, cx);
                                        cx.notify();
                                    } else {
                                        this.resizing_split = Some(SplitResizeState {
                                            path: drag_path.clone(),
                                            direction: dir_copy,
                                            start_pos: f32::from(event.position.y),
                                            start_ratio: ratio_val,
                                        });
                                        cx.notify();
                                    }
                                }),
                            )
                            .child(
                                div()
                                    .h(px(1.))
                                    .w_full()
                                    .bg(line_bg)
                                    .hover(move |el| el.h(px(2.)).bg(primary)),
                            );
                        container
                            .flex_col()
                            .child(first_wrap)
                            .child(divider)
                            .child(second_wrap)
                            .into_any_element()
                    }
                }
            }
        }
    }

    fn render_canvas(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let card_bg = cx.theme().sidebar;

        if let Some(zoomed_id) = self.model.zoomed_pane_id().cloned()
            && let Some(terminal) = self.terminals.get(&zoomed_id).cloned()
        {
            return div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .min_w_0()
                .size_full()
                .overflow_hidden()
                .bg(card_bg)
                .child(terminal)
                .into_any_element();
        }

        if let Some(tab_id) = self.model.active_tab_id()
            && let Some(tree) = self.model.tab_pane_tree(tab_id).cloned()
        {
            let active_pane = self.model.active_pane_id();
            let is_split = matches!(tree, PaneNode::Split { .. });
            let inner = self.render_pane_node(&tree, Vec::new(), active_pane.as_ref(), is_split, cx);
            return div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .min_w_0()
                .size_full()
                .overflow_hidden()
                .bg(card_bg)
                .child(inner)
                .into_any_element();
        }

        render_welcome_dashboard(&self.model, cx).into_any_element()
    }

    fn render_status_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let active_project = self.model.active_project();
        let git_info = active_project.and_then(|project| {
            self.project_info_cache
                .get(project.id())
                .and_then(|info| info.git_branch().map(|b| (b.to_string(), info.git_dirty())))
        });
        let pane_count = self.model.active_tab_pane_ids().len().max(1);
        let has_active_tab = self.model.active_tab_id().is_some();
        let shell_label = self
            .model
            .active_tab()
            .map(|tab| tab.shell().label())
            .unwrap_or("Idle");
        let broadcast = self.model.broadcast_mode();
        let yolo = self.model.settings().yolo_mode();
        let stay_awake = self.model.settings().stay_awake();
        let quake_mode = self.model.settings().quake_mode();

        h_flex()
            .h(px(34.))
            .w_full()
            .flex_shrink_0()
            .px_3()
            .justify_between()
            .items_center()
            .rounded_xl()
            .bg(theme.sidebar)
            .border_1()
            .border_color(theme.border)
            .shadow_sm()
            .child(
                h_flex()
                    .gap_3()
                    .items_center()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .children(git_info.map(|(branch, dirty)| {
                        let dot_color = if dirty { theme.warning } else { theme.success };
                        let label = if dirty {
                            format!("{branch} *")
                        } else {
                            branch
                        };
                        h_flex()
                            .px_2()
                            .py_0p5()
                            .gap_1p5()
                            .items_center()
                            .rounded_md()
                            .bg(theme.secondary)
                            .border_1()
                            .border_color(theme.border)
                            .child(
                                Icon::new(LucideIcon::GitBranch)
                                    .xsmall()
                                    .text_color(theme.muted_foreground),
                            )
                            .child(
                                div()
                                    .font_family("Consolas")
                                    .text_xs()
                                    .text_color(theme.foreground)
                                    .child(label),
                            )
                            .child(div().w(px(5.)).h(px(5.)).rounded_full().bg(dot_color))
                    }))
                    .when(has_active_tab, |row| {
                        row.child(format!(
                            "{pane_count} pane{}",
                            if pane_count == 1 { "" } else { "s" }
                        ))
                    })
                    .child(shell_label)
                    .child("UTF-8")
                    .children(stay_awake.then(|| {
                        div()
                            .px_1p5()
                            .rounded_sm()
                            .bg(theme.success.opacity(0.2))
                            .text_color(theme.success)
                            .font_semibold()
                            .child("AWAKE")
                    }))
                    .children(quake_mode.then(|| {
                        div()
                            .px_1p5()
                            .rounded_sm()
                            .bg(theme.secondary)
                            .border_1()
                            .border_color(theme.border)
                            .text_color(theme.primary_hover)
                            .font_semibold()
                            .child("QUAKE")
                    }))
                    .children(self.active_dev_ports.iter().copied().map(|port| {
                        let id: SharedString = format!("status-port-{port}").into();
                        let url = format!("http://localhost:{port}");
                        h_flex()
                            .id(id)
                            .px_1p5()
                            .py_0p5()
                            .gap_1()
                            .items_center()
                            .rounded_md()
                            .bg(theme.secondary)
                            .border_1()
                            .border_color(theme.border)
                            .cursor_pointer()
                            .hover(|el| el.border_color(theme.success.opacity(0.65)))
                            .on_click(move |_, _, cx| {
                                cx.open_url(&url);
                            })
                            .child(div().w(px(5.)).h(px(5.)).rounded_full().bg(theme.success))
                            .child(
                                div()
                                    .font_family("Consolas")
                                    .text_xs()
                                    .text_color(theme.foreground)
                                    .child(format!(":{port}")),
                            )
                    }))
                    .children(yolo.then(|| {
                        div()
                            .px_1p5()
                            .rounded_sm()
                            .bg(theme.warning)
                            .text_color(theme.background)
                            .font_bold()
                            .child("YOLO")
                    }))
                    .children(broadcast.then(|| {
                        div()
                            .px_1p5()
                            .rounded_sm()
                            .bg(theme.primary)
                            .text_color(theme.primary_foreground)
                            .font_bold()
                            .child("BROADCAST")
                    })),
            )
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(div().w(px(7.)).h(px(7.)).rounded_full().bg(theme.success))
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child("Ready"),
                    ),
            )
    }

    fn render_sidebar_resize_handle(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let active = self.resizing_sidebar;
        let pill_bg = if active {
            theme.primary
        } else {
            theme.border.opacity(0.6)
        };
        let hover_bg = theme.primary.opacity(0.8);

        h_flex()
            .id("sidebar-resize-handle")
            .w(px(8.))
            .h_full()
            .flex_shrink_0()
            .justify_center()
            .items_center()
            .cursor_col_resize()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, _, cx| {
                    this.resizing_sidebar = true;
                    this.resize_start_x = f32::from(event.position.x);
                    this.resize_start_width = this.model.settings().sidebar_width();
                    cx.notify();
                }),
            )
            .child(
                div()
                    .w(px(3.))
                    .h(px(36.))
                    .rounded_full()
                    .bg(pill_bg)
                    .hover(move |el| el.bg(hover_bg)),
            )
    }
}

impl Render for WorkspaceView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.sync_window_geometry(window);
        let theme_label = self.model.settings().theme().label();
        let is_maximized = window.is_maximized();
        let bg = cx.theme().background;
        let fg = cx.theme().foreground;
        let sidebar_bg = cx.theme().sidebar;
        let border = cx.theme().border;

        v_flex()
            .key_context(WORKSPACE_KEY_CONTEXT)
            .track_focus(&self.focus_handle)
            .on_action(cx.listener(|this, _: &OpenCommandPalette, window, cx| this.open_palette(window, cx)))
            .on_action(cx.listener(|this, _: &NewTab, window, cx| this.open_new_tab(window, cx)))
            .on_action(cx.listener(|this, _: &CloseTab, window, cx| {
                if let Some(id) = this.model.active_tab_id().cloned() {
                    this.close_tab(&id, window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &NextTab, window, cx| this.next_tab(window, cx)))
            .on_action(cx.listener(|this, _: &PrevTab, window, cx| this.prev_tab(window, cx)))
            .on_action(cx.listener(|this, _: &SplitHorizontal, window, cx| {
                this.split_active_pane(SplitDirection::Horizontal, window, cx);
            }))
            .on_action(cx.listener(|this, _: &SplitVertical, window, cx| {
                this.split_active_pane(SplitDirection::Vertical, window, cx);
            }))
            .on_action(cx.listener(|this, _: &ClosePane, window, cx| this.close_active_pane(window, cx)))
            .on_action(cx.listener(|this, _: &ToggleZoomPane, _, cx| this.toggle_zoom_pane(cx)))
            .on_action(cx.listener(|this, _: &ToggleBroadcast, window, cx| this.toggle_broadcast(window, cx)))
            .on_action(cx.listener(|this, _: &FindInTerminal, window, cx| {
                if let Some(pane_id) = this.model.active_pane_id()
                    && let Some(term) = this.terminals.get(&pane_id)
                {
                    term.update(cx, |t, cx| t.toggle_search(window, cx));
                }
            }))
            .on_action(cx.listener(|this, _: &OpenSettings, window, cx| this.open_settings(window, cx)))
            .on_action(cx.listener(|this, _: &ToggleTheme, _, cx| this.cycle_theme(cx)))
            .on_action(cx.listener(|this, _: &AddWorkspace, window, cx| this.prompt_add_workspace(window, cx)))
            .on_action(cx.listener(|this, _: &ShowProjectsPanel, _, cx| {
                this.switch_sidebar_panel(SidebarPanel::Workspaces, cx);
            }))
            .on_action(cx.listener(|this, _: &ShowFilesPanel, _, cx| {
                this.switch_sidebar_panel(SidebarPanel::Files, cx);
            }))
            .on_action(cx.listener(|this, _: &ShowGitPanel, _, cx| {
                this.switch_sidebar_panel(SidebarPanel::Git, cx);
            }))
            .on_action(cx.listener(|this, _: &ShowPortsPanel, _, cx| {
                this.switch_sidebar_panel(SidebarPanel::Ports, cx);
            }))
            .size_full()
            .overflow_hidden()
            .p_2()
            .gap_2()
            .bg(bg)
            .text_color(fg)
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, window, cx| {
                if this.resizing_sidebar {
                    let delta = f32::from(event.position.x) - this.resize_start_x;
                    let new_w = (this.resize_start_width as f32 + delta)
                        .round()
                        .clamp(180.0, 440.0) as u16;
                    let mut s = this.model.settings().clone();
                    s.set_sidebar_width(new_w);
                    this.model.set_settings(s);
                    this.sync_terminal_layouts(window, cx);
                    cx.notify();
                } else if let Some(state) = &this.resizing_split {
                    let vp = window.viewport_size();
                    let sidebar_offset = if this.sidebar_visible {
                        this.model.settings().sidebar_width() as f32 + 76.0
                    } else {
                        76.0
                    };
                    let (current_pos, extent) = match state.direction {
                        SplitDirection::Horizontal => (
                            f32::from(event.position.x),
                            (f32::from(vp.width) - sidebar_offset).max(240.0),
                        ),
                        SplitDirection::Vertical => (
                            f32::from(event.position.y),
                            (f32::from(vp.height) - 140.0).max(200.0),
                        ),
                    };
                    let next_ratio = state.start_ratio + (current_pos - state.start_pos) / extent;
                    let path = state.path.clone();
                    if this.model.set_active_split_ratio(&path, next_ratio) {
                        this.sync_terminal_layouts(window, cx);
                        cx.notify();
                    }
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    let mut changed = false;
                    if this.resizing_sidebar {
                        this.resizing_sidebar = false;
                        this.persist();
                        changed = true;
                    }
                    if this.resizing_split.is_some() {
                        this.resizing_split = None;
                        changed = true;
                    }
                    if changed {
                        cx.notify();
                    }
                }),
            )
            .child(render_title_bar(theme_label, is_maximized, cx))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .gap_2()
                    .overflow_hidden()
                    .child(self.render_activity_bar(cx))
                    .child(
                        h_flex()
                            .flex_1()
                            .min_w_0()
                            .min_h_0()
                            .h_full()
                            .overflow_hidden()
                            .when(self.sidebar_visible, |row| {
                                row.child(self.render_sidebar(cx))
                                    .child(self.render_sidebar_resize_handle(cx))
                            })
                            .child(
                                v_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .min_h_0()
                                    .h_full()
                                    .gap_2()
                                    .overflow_hidden()
                                    .child(
                                        v_flex()
                                            .flex_1()
                                            .min_w_0()
                                            .min_h_0()
                                            .w_full()
                                            .overflow_hidden()
                                            .rounded_xl()
                                            .bg(sidebar_bg)
                                            .border_1()
                                            .border_color(border)
                                            .shadow_sm()
                                            .when(self.model.settings().show_top_tab_bar(), |card| {
                                                card.child(self.render_workspace_header(cx))
                                            })
                                            .child(self.render_canvas(cx)),
                                    )
                                    .child(self.render_status_bar(cx)),
                            ),
                    ),
            )
    }
}
