use cmdgui_shared::{
    AppConfig, AppSettings, CliProfile, PaneId, Project, ProjectId, SavedLayout, SessionTab,
    ShellKind, SplitDirection, TabId, WindowGeometry, WorkspaceTab,
};
use std::collections::HashMap;

use crate::pane_tree::PaneNode;

/// Sentinel `ProjectId` used for standalone terminals opened in the user's home directory.
pub const HOME_PROJECT_ID: &str = "__home__";

/// Returns the user's home directory (`%USERPROFILE%` on Windows, `$HOME` fallback).
pub fn user_home_dir() -> String {
    std::env::var("USERPROFILE")
        .or_else(|_| std::env::var("HOME"))
        .unwrap_or_default()
}

/// Pure state container for projects, settings, open tabs, split panes, and layouts.
#[derive(Clone, Debug)]
pub struct WorkspaceModel {
    settings: AppSettings,
    projects: Vec<Project>,
    tabs: Vec<WorkspaceTab>,
    tab_panes: HashMap<TabId, PaneNode>,
    active_panes: HashMap<TabId, PaneId>,
    active_project_id: Option<ProjectId>,
    active_tab_id: Option<TabId>,
    zoomed_pane_id: Option<PaneId>,
    broadcast_mode: bool,
    saved_layouts: Vec<SavedLayout>,
    window_geometry: Option<WindowGeometry>,
    next_tab_seq: usize,
    next_pane_seq: usize,
    next_project_seq: usize,
}

impl WorkspaceModel {
    /// Builds workspace state from persisted `AppConfig`, seeding defaults if empty.
    pub fn from_config(config: AppConfig) -> Self {
        let settings = config.settings().clone();
        let saved_layouts = config.saved_layouts().to_vec();
        let window_geometry = config.window_geometry().cloned();
        let saved_tabs = config.open_tabs().to_vec();
        let saved_active_tab_index = config.active_tab_index();
        let mut projects = config.projects().to_vec();

        if projects.is_empty() {
            projects = vec![
                Project::new(
                    "cmdgui",
                    "CMDGui",
                    r"C:\Users\HarrysHQ\Documents\App-Dev\CMDGui",
                )
                .with_default_shell(settings.default_shell()),
                Project::new(
                    "cmdgui-gpui",
                    "CMDGui-GPUI",
                    r"C:\Users\HarrysHQ\Documents\App-Dev\CMDGui-GPUI",
                )
                .with_default_shell(settings.default_shell()),
            ];
        }

        let active_project_id = config
            .active_project_id()
            .filter(|id| projects.iter().any(|p| p.id() == *id))
            .cloned()
            .or_else(|| projects.first().map(|p| p.id().clone()));

        let next_project_seq = projects.len() + 1;

        let mut model = Self {
            settings,
            projects,
            tabs: Vec::new(),
            tab_panes: HashMap::new(),
            active_panes: HashMap::new(),
            active_project_id: active_project_id.clone(),
            active_tab_id: None,
            zoomed_pane_id: None,
            broadcast_mode: false,
            saved_layouts,
            window_geometry,
            next_tab_seq: 1,
            next_pane_seq: 1,
            next_project_seq,
        };

        let mut restored_ids = Vec::new();
        for session_tab in saved_tabs {
            let tid = if session_tab.project_id.as_str() == HOME_PROJECT_ID {
                Some(model.open_home_tab())
            } else if model.projects.iter().any(|p| p.id() == &session_tab.project_id) {
                Some(model.open_tab(&session_tab.project_id))
            } else {
                None
            };
            if let Some(tid) = tid {
                model.rename_tab(&tid, session_tab.title);
                if let Some(tab) = model.tabs.iter_mut().find(|t| t.id() == &tid) {
                    *tab = WorkspaceTab::new(
                        tid.as_str(),
                        session_tab.project_id,
                        tab.title().to_string(),
                        session_tab.shell,
                    )
                    .with_cli_profile(session_tab.cli_profile_id);
                }
                restored_ids.push(tid);
            }
        }
        if !restored_ids.is_empty() {
            if let Some(idx) = saved_active_tab_index
                && let Some(target_tid) = restored_ids.get(idx).cloned()
            {
                model.select_tab(&target_tid);
            }
        } else if let Some(first_id) = active_project_id {
            model.open_tab(&first_id);
        }
        model
    }

    pub fn with_defaults() -> Self {
        Self::from_config(AppConfig::default())
    }

    pub fn settings(&self) -> &AppSettings {
        &self.settings
    }

    pub fn set_settings(&mut self, settings: AppSettings) {
        self.settings = settings;
    }

    pub fn window_geometry(&self) -> Option<&WindowGeometry> {
        self.window_geometry.as_ref()
    }

    pub fn set_window_geometry(&mut self, geometry: WindowGeometry) {
        self.window_geometry = Some(geometry);
    }

    pub fn to_config(&self) -> AppConfig {
        let session_tabs: Vec<SessionTab> = self
            .tabs
            .iter()
            .map(|t| SessionTab {
                project_id: t.project_id().clone(),
                title: t.title().to_string(),
                shell: t.shell(),
                cli_profile_id: t.cli_profile_id().map(ToString::to_string),
            })
            .collect();
        let active_tab_index = self
            .active_tab_id
            .as_ref()
            .and_then(|aid| self.tabs.iter().position(|t| t.id() == aid));
        AppConfig::new(
            self.settings.clone(),
            self.projects.clone(),
            self.active_project_id.clone(),
        )
        .with_saved_layouts(self.saved_layouts.clone())
        .with_window_geometry(self.window_geometry.clone())
        .with_session_tabs(session_tabs, active_tab_index)
    }

    pub fn projects(&self) -> &[Project] {
        &self.projects
    }

    pub fn tabs(&self) -> &[WorkspaceTab] {
        &self.tabs
    }

    pub fn saved_layouts(&self) -> &[SavedLayout] {
        &self.saved_layouts
    }

    pub fn active_project_id(&self) -> Option<&ProjectId> {
        self.active_project_id.as_ref()
    }

    pub fn active_tab_id(&self) -> Option<&TabId> {
        self.active_tab_id.as_ref()
    }

    pub fn active_pane_id(&self) -> Option<PaneId> {
        let tab_id = self.active_tab_id.as_ref()?;
        self.active_panes.get(tab_id).cloned()
    }

    pub fn tab_pane_tree(&self, tab_id: &TabId) -> Option<&PaneNode> {
        self.tab_panes.get(tab_id)
    }

    pub fn set_active_split_ratio(&mut self, path: &[bool], ratio: f32) -> bool {
        let Some(tab_id) = self.active_tab_id.clone() else {
            return false;
        };
        self.tab_panes
            .get_mut(&tab_id)
            .is_some_and(|tree| tree.set_split_ratio(path, ratio))
    }

    pub fn active_tab_pane_ids(&self) -> Vec<PaneId> {
        self.active_tab_id
            .as_ref()
            .and_then(|id| self.tab_panes.get(id))
            .map(PaneNode::pane_ids)
            .unwrap_or_default()
    }

    pub fn zoomed_pane_id(&self) -> Option<&PaneId> {
        self.zoomed_pane_id.as_ref()
    }

    pub fn broadcast_mode(&self) -> bool {
        self.broadcast_mode
    }

    pub fn toggle_broadcast_mode(&mut self) -> bool {
        self.broadcast_mode = !self.broadcast_mode;
        self.broadcast_mode
    }

    pub fn toggle_zoom_active_pane(&mut self) {
        if self.zoomed_pane_id.is_some() {
            self.zoomed_pane_id = None;
        } else {
            self.zoomed_pane_id = self.active_pane_id();
        }
    }

    pub fn set_active_pane(&mut self, pane_id: &PaneId) {
        if let Some(tab_id) = self.active_tab_id.clone() {
            self.active_panes.insert(tab_id, pane_id.clone());
        }
    }

    pub fn active_project(&self) -> Option<&Project> {
        let active_id = self.active_project_id.as_ref()?;
        self.projects.iter().find(|project| project.id() == active_id)
    }

    pub fn active_tab(&self) -> Option<&WorkspaceTab> {
        let active_id = self.active_tab_id.as_ref()?;
        self.tabs.iter().find(|tab| tab.id() == active_id)
    }

    pub fn select_project(&mut self, project_id: &ProjectId) {
        if self.projects.iter().any(|project| project.id() == project_id) {
            self.active_project_id = Some(project_id.clone());
        }
    }

    /// Registers a workspace folder (or selects it if already registered) and returns its ID.
    pub fn add_project(&mut self, name: String, root_path: String) -> ProjectId {
        if let Some(existing) = self.projects.iter().find(|project| {
            if cfg!(target_os = "windows") {
                project.root_path().eq_ignore_ascii_case(&root_path)
            } else {
                project.root_path() == root_path
            }
        }) {
            let id = existing.id().clone();
            self.active_project_id = Some(id.clone());
            return id;
        }

        let seq = self.next_project_seq;
        self.next_project_seq += 1;
        let id_str = format!("proj-{seq}");
        let project = Project::new(id_str, name, root_path)
            .with_default_shell(self.settings.default_shell());
        let id = project.id().clone();
        self.projects.push(project);
        self.active_project_id = Some(id.clone());
        id
    }

    pub fn remove_project(&mut self, project_id: &ProjectId) -> bool {
        let Some(index) = self.projects.iter().position(|p| p.id() == project_id) else {
            return false;
        };
        self.projects.remove(index);
        if self.active_project_id.as_ref() == Some(project_id) {
            self.active_project_id = self.projects.first().map(|p| p.id().clone());
        }
        true
    }

    pub fn move_project_up(&mut self, project_id: &ProjectId) -> bool {
        let Some(index) = self.projects.iter().position(|p| p.id() == project_id) else {
            return false;
        };
        if index == 0 {
            return false;
        }
        self.projects.swap(index - 1, index);
        true
    }

    pub fn move_project_down(&mut self, project_id: &ProjectId) -> bool {
        let Some(index) = self.projects.iter().position(|p| p.id() == project_id) else {
            return false;
        };
        if index + 1 >= self.projects.len() {
            return false;
        }
        self.projects.swap(index, index + 1);
        true
    }

    pub fn reorder_project(&mut self, from_id: &ProjectId, to_id: &ProjectId) -> bool {
        if from_id == to_id {
            return false;
        }
        let Some(from_idx) = self.projects.iter().position(|p| p.id() == from_id) else {
            return false;
        };
        let Some(to_idx) = self.projects.iter().position(|p| p.id() == to_id) else {
            return false;
        };
        let item = self.projects.remove(from_idx);
        self.projects.insert(to_idx, item);
        true
    }

    pub fn reorder_tab(&mut self, from_id: &TabId, to_id: &TabId) -> bool {
        if from_id == to_id {
            return false;
        }
        let Some(from_idx) = self.tabs.iter().position(|t| t.id() == from_id) else {
            return false;
        };
        let Some(to_idx) = self.tabs.iter().position(|t| t.id() == to_id) else {
            return false;
        };
        let item = self.tabs.remove(from_idx);
        self.tabs.insert(to_idx, item);
        true
    }

    fn alloc_pane_id(&mut self) -> PaneId {
        let seq = self.next_pane_seq;
        self.next_pane_seq += 1;
        PaneId::new(format!("pane-{seq}"))
    }

    pub fn open_tab(&mut self, project_id: &ProjectId) -> TabId {
        let (project_name, shell) = self
            .projects
            .iter()
            .find(|project| project.id() == project_id)
            .map(|project| (project.name().to_string(), project.default_shell()))
            .unwrap_or_else(|| ("Shell".to_string(), ShellKind::default()));

        let seq = self.next_tab_seq;
        self.next_tab_seq += 1;

        let tab_id = TabId::new(format!("tab-{seq}"));
        let pane_id = self.alloc_pane_id();
        let title = format!("{project_name} #{seq}");
        let tab = WorkspaceTab::new(tab_id.as_str(), project_id.clone(), title, shell);

        self.tabs.push(tab);
        self.tab_panes.insert(tab_id.clone(), PaneNode::leaf(pane_id.clone()));
        self.active_panes.insert(tab_id.clone(), pane_id);
        self.active_project_id = Some(project_id.clone());
        self.active_tab_id = Some(tab_id.clone());
        self.zoomed_pane_id = None;
        tab_id
    }

    /// Opens a tab in `project_id` configured to launch a `CliProfile` directly.
    pub fn open_cli_tab(&mut self, project_id: &ProjectId, profile: &CliProfile) -> TabId {
        let (project_name, shell) = self
            .projects
            .iter()
            .find(|project| project.id() == project_id)
            .map(|project| (project.name().to_string(), project.default_shell()))
            .unwrap_or_else(|| ("Shell".to_string(), ShellKind::default()));

        let seq = self.next_tab_seq;
        self.next_tab_seq += 1;

        let tab_id = TabId::new(format!("tab-{seq}"));
        let pane_id = self.alloc_pane_id();
        let title = format!("{project_name} · {}", profile.name);
        let tab = WorkspaceTab::new(tab_id.as_str(), project_id.clone(), title, shell)
            .with_cli_profile(Some(profile.id.clone()));

        self.tabs.push(tab);
        self.tab_panes.insert(tab_id.clone(), PaneNode::leaf(pane_id.clone()));
        self.active_panes.insert(tab_id.clone(), pane_id);
        self.active_project_id = Some(project_id.clone());
        self.active_tab_id = Some(tab_id.clone());
        self.zoomed_pane_id = None;
        tab_id
    }

    /// Opens a standalone terminal tab rooted in the user's home directory without changing `active_project_id`.
    pub fn open_home_tab(&mut self) -> TabId {
        let seq = self.next_tab_seq;
        self.next_tab_seq += 1;

        let tab_id = TabId::new(format!("tab-{seq}"));
        let pane_id = self.alloc_pane_id();
        let title = format!("Terminal #{seq}");
        let tab = WorkspaceTab::new(
            tab_id.as_str(),
            ProjectId::new(HOME_PROJECT_ID),
            title,
            ShellKind::default(),
        );

        self.tabs.push(tab);
        self.tab_panes.insert(tab_id.clone(), PaneNode::leaf(pane_id.clone()));
        self.active_panes.insert(tab_id.clone(), pane_id);
        self.active_tab_id = Some(tab_id.clone());
        self.zoomed_pane_id = None;
        tab_id
    }

    pub fn split_active_pane(&mut self, direction: SplitDirection) -> Option<PaneId> {
        let tab_id = self.active_tab_id.clone()?;
        let target_pane = self.active_panes.get(&tab_id)?.clone();
        let new_pane = self.alloc_pane_id();

        if let Some(tree) = self.tab_panes.get_mut(&tab_id)
            && tree.split_pane(&target_pane, direction, new_pane.clone())
        {
            self.active_panes.insert(tab_id, new_pane.clone());
            self.zoomed_pane_id = None;
            return Some(new_pane);
        }
        None
    }

    /// Closes the active pane, returning the closed `PaneId`. If it was the last pane, closes the tab.
    pub fn close_active_pane(&mut self) -> Option<PaneId> {
        let tab_id = self.active_tab_id.clone()?;
        let target_pane = self.active_panes.get(&tab_id)?.clone();
        let tree = self.tab_panes.remove(&tab_id)?;

        match tree.close_pane(&target_pane) {
            Some(remaining) => {
                if let Some(first_remaining) = remaining.pane_ids().into_iter().next() {
                    self.active_panes.insert(tab_id.clone(), first_remaining);
                }
                self.tab_panes.insert(tab_id, remaining);
                if self.zoomed_pane_id.as_ref() == Some(&target_pane) {
                    self.zoomed_pane_id = None;
                }
                Some(target_pane)
            }
            None => {
                self.close_tab(&tab_id);
                Some(target_pane)
            }
        }
    }

    pub fn select_tab(&mut self, tab_id: &TabId) {
        if let Some(tab) = self.tabs.iter().find(|tab| tab.id() == tab_id) {
            self.active_project_id = Some(tab.project_id().clone());
            self.active_tab_id = Some(tab_id.clone());
            self.zoomed_pane_id = None;
        }
    }

    pub fn rename_tab(&mut self, tab_id: &TabId, title: String) {
        let trimmed = title.trim();
        if trimmed.is_empty() {
            return;
        }
        if let Some(tab) = self.tabs.iter_mut().find(|t| t.id() == tab_id) {
            tab.set_title(trimmed);
        }
    }

    pub fn close_tab(&mut self, tab_id: &TabId) -> Vec<PaneId> {
        let Some(index) = self.tabs.iter().position(|tab| tab.id() == tab_id) else {
            return Vec::new();
        };

        let was_active = self.active_tab_id.as_ref() == Some(tab_id);
        self.tabs.remove(index);
        self.active_panes.remove(tab_id);
        let removed_panes = self
            .tab_panes
            .remove(tab_id)
            .map(|tree| tree.pane_ids())
            .unwrap_or_default();

        if was_active {
            self.zoomed_pane_id = None;
            if self.tabs.is_empty() {
                self.active_tab_id = None;
            } else {
                let next_index = index.min(self.tabs.len() - 1);
                let next_tab = &self.tabs[next_index];
                self.active_tab_id = Some(next_tab.id().clone());
                self.active_project_id = Some(next_tab.project_id().clone());
            }
        }
        removed_panes
    }

    pub fn next_tab(&mut self) -> Option<TabId> {
        if self.tabs.is_empty() {
            return None;
        }
        let current = self
            .active_tab_id
            .as_ref()
            .and_then(|id| self.tabs.iter().position(|t| t.id() == id))
            .unwrap_or(0);
        let next_idx = (current + 1) % self.tabs.len();
        let next_id = self.tabs[next_idx].id().clone();
        self.select_tab(&next_id);
        Some(next_id)
    }

    pub fn prev_tab(&mut self) -> Option<TabId> {
        if self.tabs.is_empty() {
            return None;
        }
        let current = self
            .active_tab_id
            .as_ref()
            .and_then(|id| self.tabs.iter().position(|t| t.id() == id))
            .unwrap_or(0);
        let prev_idx = if current == 0 {
            self.tabs.len() - 1
        } else {
            current - 1
        };
        let prev_id = self.tabs[prev_idx].id().clone();
        self.select_tab(&prev_id);
        Some(prev_id)
    }

    pub fn save_layout(&mut self, name: String) {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return;
        }
        let project_ids: Vec<ProjectId> = self.tabs.iter().map(|t| t.project_id().clone()).collect();
        if let Some(existing) = self.saved_layouts.iter_mut().find(|l| l.name() == trimmed) {
            *existing = SavedLayout::new(trimmed, project_ids);
        } else {
            self.saved_layouts
                .push(SavedLayout::new(trimmed, project_ids));
        }
    }

    pub fn delete_layout(&mut self, name: &str) {
        self.saved_layouts.retain(|l| l.name() != name);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cmdgui_shared::ThemePreference;

    #[test]
    fn defaults_seed_projects_and_initial_tab() {
        let model = WorkspaceModel::with_defaults();
        assert_eq!(model.projects().len(), 2);
        assert_eq!(model.tabs().len(), 1);
        assert!(model.active_project().is_some());
        assert!(model.active_tab().is_some());
        assert!(model.active_pane_id().is_some());
    }

    #[test]
    fn split_zoom_broadcast_and_close_pane_work() {
        let mut model = WorkspaceModel::with_defaults();
        let p1 = model.active_pane_id().expect("initial pane");
        let p2 = model
            .split_active_pane(SplitDirection::Horizontal)
            .expect("split pane");
        assert_eq!(model.active_tab_pane_ids(), vec![p1.clone(), p2.clone()]);
        assert_eq!(model.active_pane_id(), Some(p2.clone()));

        model.toggle_zoom_active_pane();
        assert_eq!(model.zoomed_pane_id(), Some(&p2));
        model.toggle_zoom_active_pane();
        assert_eq!(model.zoomed_pane_id(), None);

        assert!(model.toggle_broadcast_mode());
        assert!(model.broadcast_mode());

        assert_eq!(model.close_active_pane(), Some(p2));
        assert_eq!(model.active_tab_pane_ids(), vec![p1]);
    }

    #[test]
    fn rename_tab_and_save_layout_work() {
        let mut model = WorkspaceModel::with_defaults();
        let tab_id = model.active_tab_id().unwrap().clone();
        model.rename_tab(&tab_id, "Backend Server".into());
        assert_eq!(model.active_tab().unwrap().title(), "Backend Server");

        model.save_layout("Dev Stack".into());
        assert_eq!(model.saved_layouts().len(), 1);
        assert_eq!(model.saved_layouts()[0].name(), "Dev Stack");
        model.delete_layout("Dev Stack");
        assert!(model.saved_layouts().is_empty());
    }

    #[test]
    fn select_project_updates_active_project() {
        let mut model = WorkspaceModel::with_defaults();
        let second_id = model.projects()[1].id().clone();
        model.select_project(&second_id);
        assert_eq!(model.active_project_id(), Some(&second_id));
    }

    #[test]
    fn add_and_remove_project_round_trip() {
        let mut model = WorkspaceModel::with_defaults();
        let added = model.add_project("Scratch".into(), r"C:\Temp\Scratch".into());
        assert_eq!(model.projects().len(), 3);
        assert_eq!(model.active_project_id(), Some(&added));

        let dup = model.add_project("Scratch".into(), r"C:\Temp\Scratch".into());
        assert_eq!(dup, added);
        assert_eq!(model.projects().len(), 3);

        assert!(model.remove_project(&added));
        assert_eq!(model.projects().len(), 2);
        assert_ne!(model.active_project_id(), Some(&added));

        let first = model.projects()[0].id().clone();
        let second = model.projects()[1].id().clone();
        assert!(model.move_project_down(&first));
        assert_eq!(model.projects()[0].id(), &second);
        assert!(model.move_project_up(&first));
        assert_eq!(model.projects()[0].id(), &first);
    }

    #[test]
    fn from_config_and_to_config_preserve_settings_and_projects() {
        let settings = AppSettings::default()
            .with_theme(ThemePreference::Light)
            .with_default_shell(ShellKind::Cmd)
            .with_font_size(15);
        let project = Project::new("custom", "Custom", r"C:\Custom").with_default_shell(ShellKind::Cmd);
        let config = AppConfig::new(settings.clone(), vec![project], Some(ProjectId::new("custom")));

        let model = WorkspaceModel::from_config(config.clone());
        let saved = model.to_config();
        assert_eq!(model.settings(), &settings);
        assert_eq!(model.projects().len(), 1);
        assert_eq!(saved.settings(), config.settings());
        assert_eq!(saved.projects(), config.projects());
        assert_eq!(saved.active_project_id(), config.active_project_id());
        assert_eq!(saved.open_tabs().len(), 1);
    }

    #[test]
    fn open_and_switch_tabs_work() {
        let mut model = WorkspaceModel::with_defaults();
        let second_project = model.projects()[1].id().clone();
        let second_tab = model.open_tab(&second_project);

        assert_eq!(model.tabs().len(), 2);
        assert_eq!(model.active_tab_id(), Some(&second_tab));
        assert_eq!(model.active_project_id(), Some(&second_project));

        let first_tab = model.tabs()[0].id().clone();
        model.select_tab(&first_tab);
        assert_eq!(model.active_tab_id(), Some(&first_tab));
    }

    #[test]
    fn closing_active_tab_selects_neighbor_or_none() {
        let mut model = WorkspaceModel::with_defaults();
        let first_project = model.projects()[0].id().clone();
        let second_tab = model.open_tab(&first_project);
        let first_tab = model.tabs()[0].id().clone();

        model.close_tab(&second_tab);
        assert_eq!(model.tabs().len(), 1);
        assert_eq!(model.active_tab_id(), Some(&first_tab));

        model.close_tab(&first_tab);
        assert!(model.tabs().is_empty());
        assert_eq!(model.active_tab_id(), None);
        assert!(model.active_tab().is_none());
    }

    #[test]
    fn closing_inactive_tab_preserves_active_tab() {
        let mut model = WorkspaceModel::with_defaults();
        let first_project = model.projects()[0].id().clone();
        let first_tab = model.tabs()[0].id().clone();
        let second_tab = model.open_tab(&first_project);

        model.close_tab(&first_tab);
        assert_eq!(model.tabs().len(), 1);
        assert_eq!(model.active_tab_id(), Some(&second_tab));
    }

    #[test]
    fn next_and_prev_tab_wrap_around() {
        let mut model = WorkspaceModel::with_defaults();
        let p = model.projects()[0].id().clone();
        let tab1 = model.tabs()[0].id().clone();
        let tab2 = model.open_tab(&p);

        assert_eq!(model.active_tab_id(), Some(&tab2));
        assert_eq!(model.next_tab(), Some(tab1.clone()));
        assert_eq!(model.prev_tab(), Some(tab2.clone()));
    }

    #[test]
    fn session_tabs_and_window_geometry_round_trip() {
        let mut model = WorkspaceModel::with_defaults();
        let p2 = model.projects()[1].id().clone();
        let tab2 = model.open_tab(&p2);
        model.rename_tab(&tab2, "Dev Server".to_string());
        model.set_window_geometry(WindowGeometry {
            x: 50.0,
            y: 40.0,
            width: 1360.0,
            height: 840.0,
            maximized: true,
        });

        let cfg = model.to_config();
        let restored = WorkspaceModel::from_config(cfg);
        assert_eq!(restored.tabs().len(), 2);
        assert_eq!(restored.tabs()[1].title(), "Dev Server");
        assert_eq!(restored.active_tab().map(|t| t.title()), Some("Dev Server"));
        assert!(restored.window_geometry().is_some_and(|g| g.maximized && g.width == 1360.0));
    }

    #[test]
    fn reorder_project_and_reorder_tab_work() {
        let mut model = WorkspaceModel::with_defaults();
        let p0 = model.projects()[0].id().clone();
        let p1 = model.projects()[1].id().clone();
        assert!(model.reorder_project(&p0, &p1));
        assert_eq!(model.projects()[0].id(), &p1);
        assert_eq!(model.projects()[1].id(), &p0);
        assert!(!model.reorder_project(&p1, &p1));

        let t0 = model.tabs()[0].id().clone();
        let t1 = model.open_tab(&p0);
        assert!(model.reorder_tab(&t1, &t0));
        assert_eq!(model.tabs()[0].id(), &t1);
        assert_eq!(model.tabs()[1].id(), &t0);
        assert!(!model.reorder_tab(&t1, &t1));
    }

    #[test]
    fn open_home_tab_preserves_active_project_and_round_trips_session() {
        let mut model = WorkspaceModel::with_defaults();
        let initial_project = model.active_project_id().cloned();
        let home_tab = model.open_home_tab();

        assert_eq!(model.active_project_id().cloned(), initial_project);
        assert_eq!(model.active_tab_id(), Some(&home_tab));
        assert_eq!(
            model.active_tab().map(|t| t.project_id().as_str()),
            Some(HOME_PROJECT_ID)
        );

        let cfg = model.to_config();
        let restored = WorkspaceModel::from_config(cfg);
        assert_eq!(restored.tabs().len(), 2);
        assert_eq!(restored.tabs()[1].project_id().as_str(), HOME_PROJECT_ID);
        assert_eq!(
            restored.active_tab().map(|t| t.project_id().as_str()),
            Some(HOME_PROJECT_ID)
        );
    }
}
