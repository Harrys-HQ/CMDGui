use cmdgui_shared::ProjectId;
use gpui_kit::component::{
    ActiveTheme as _, Icon, IconName, Sizable as _, WindowExt as _,
    input::{Input, InputEvent, InputState},
    h_flex, v_flex,
};
use gpui_kit::{
    App, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, StatefulInteractiveElement as _, Styled as _,
    Subscription, Window, div, px,
};
use std::rc::Rc;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PaletteAction {
    NewTab,
    CloseTab,
    NextTab,
    PrevTab,
    SplitH,
    SplitV,
    ClosePane,
    ToggleZoom,
    ToggleBroadcast,
    FindInTerminal,
    RenameTab,
    SaveLayout,
    OpenSettings,
    ToggleTheme,
    AddWorkspace,
    ShowProjects,
    ShowFiles,
    ShowGit,
    ShowPorts,
    SwitchProject(ProjectId),
    RunProjectTask(ProjectId, String),
    RunHistoryCommand(String),
    LoadSavedLayout(String),
    InspectEnv(ProjectId),
    LaunchCli(String),
    RunSnippet { text: String, auto_enter: bool },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PaletteCommand {
    id: String,
    title: String,
    shortcut: String,
    category: String,
    kind: PaletteAction,
}

impl PaletteCommand {
    pub fn new(
        id: impl Into<String>,
        title: impl Into<String>,
        shortcut: impl Into<String>,
        kind: PaletteAction,
    ) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            shortcut: shortcut.into(),
            category: "Action".to_string(),
            kind,
        }
    }

    pub fn with_category(mut self, category: impl Into<String>) -> Self {
        self.category = category.into();
        self
    }

    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn shortcut(&self) -> &str {
        &self.shortcut
    }

    pub fn category(&self) -> &str {
        &self.category
    }

    pub fn kind(&self) -> &PaletteAction {
        &self.kind
    }
}

/// Filters palette commands by case-insensitive multi-term match against title, shortcut, or category.
pub fn filter_commands(commands: &[PaletteCommand], query: &str) -> Vec<PaletteCommand> {
    let terms: Vec<String> = query
        .split_whitespace()
        .map(|part| part.to_lowercase())
        .collect();
    if terms.is_empty() {
        return commands.to_vec();
    }

    commands
        .iter()
        .filter(|cmd| {
            let title = cmd.title.to_lowercase();
            let shortcut = cmd.shortcut.to_lowercase();
            let category = cmd.category.to_lowercase();
            terms.iter().all(|term| {
                title.contains(term) || shortcut.contains(term) || category.contains(term)
            })
        })
        .cloned()
        .collect()
}

type OnExecute = Rc<dyn Fn(PaletteAction, &mut Window, &mut App)>;

struct CommandPaletteView {
    query_input: Entity<InputState>,
    all_commands: Vec<PaletteCommand>,
    query: String,
    on_execute: OnExecute,
    _subscriptions: Vec<Subscription>,
}

impl CommandPaletteView {
    fn new(
        commands: Vec<PaletteCommand>,
        on_execute: OnExecute,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let query_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder("Type a command or workspace...")
        });
        query_input.update(cx, |state, cx| {
            state.focus(window, cx);
        });

        let sub = cx.subscribe_in(&query_input, window, |this, state, event, window, cx| {
            match event {
                InputEvent::Change => {
                    this.query = state.read(cx).value().to_string();
                    cx.notify();
                }
                InputEvent::PressEnter { .. } => {
                    let filtered = filter_commands(&this.all_commands, &this.query);
                    if let Some(first) = filtered.first() {
                        let action = first.kind().clone();
                        window.close_dialog(cx);
                        (this.on_execute)(action, window, cx);
                    }
                }
                _ => {}
            }
        });

        Self {
            query_input,
            all_commands: commands,
            query: String::new(),
            on_execute,
            _subscriptions: vec![sub],
        }
    }
}

impl Render for CommandPaletteView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let filtered = filter_commands(&self.all_commands, &self.query);

        v_flex()
            .gap_3()
            .w_full()
            .child(
                Input::new(&self.query_input)
                    .prefix(Icon::new(IconName::Search).small()),
            )
            .child(
                v_flex()
                    .id("palette-results-scroll")
                    .max_h(px(300.))
                    .overflow_y_scroll()
                    .gap_1()
                    .children(filtered.is_empty().then(|| {
                        div()
                            .px_3()
                            .py_2()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child("No matching commands")
                    }))
                    .children(filtered.into_iter().map(|cmd| {
                        let action = cmd.kind().clone();
                        let id: SharedString = format!("palette-cmd-{}", cmd.id()).into();
                        let shortcut = cmd.shortcut().to_string();
                        let category = cmd.category().to_string();

                        h_flex()
                            .id(id)
                            .w_full()
                            .px_3()
                            .py_2()
                            .justify_between()
                            .items_center()
                            .gap_2()
                            .rounded_lg()
                            .cursor_pointer()
                            .hover(|row| row.bg(theme.secondary))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                window.close_dialog(cx);
                                (this.on_execute)(action.clone(), window, cx);
                            }))
                            .child(
                                h_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .gap_2()
                                    .items_center()
                                    .child(
                                        div()
                                            .px_1p5()
                                            .py_0p5()
                                            .rounded_md()
                                            .bg(theme.secondary)
                                            .border_1()
                                            .border_color(theme.border)
                                            .text_xs()
                                            .text_color(theme.primary_hover)
                                            .child(category),
                                    )
                                    .child(
                                        div()
                                            .text_sm()
                                            .text_color(theme.foreground)
                                            .child(cmd.title().to_string()),
                                    ),
                            )
                            .children((!shortcut.is_empty()).then(|| {
                                div()
                                    .px_2()
                                    .py_0p5()
                                    .rounded_md()
                                    .bg(theme.background)
                                    .border_1()
                                    .border_color(theme.border)
                                    .font_family("Consolas")
                                    .text_xs()
                                    .text_color(theme.muted_foreground)
                                    .child(shortcut)
                            }))
                    })),
            )
    }
}

pub fn open_command_palette(
    commands: Vec<PaletteCommand>,
    window: &mut Window,
    cx: &mut App,
    on_execute: impl Fn(PaletteAction, &mut Window, &mut App) + 'static,
) {
    let view = cx.new(|cx| CommandPaletteView::new(commands, Rc::new(on_execute), window, cx));
    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .w(px(560.))
            .title("Command Palette")
            .child(view.clone())
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_commands() -> Vec<PaletteCommand> {
        vec![
            PaletteCommand::new("new-tab", "New Terminal Tab", "Ctrl+Shift+T", PaletteAction::NewTab),
            PaletteCommand::new("settings", "Open Settings", "Ctrl+,", PaletteAction::OpenSettings),
            PaletteCommand::new("ports", "Show Ports Panel", "Ctrl+4", PaletteAction::ShowPorts),
        ]
    }

    #[test]
    fn empty_query_returns_all_commands() {
        let cmds = sample_commands();
        assert_eq!(filter_commands(&cmds, "  ").len(), 3);
    }

    #[test]
    fn filters_by_title_and_shortcut_case_insensitively() {
        let cmds = sample_commands();
        let by_title = filter_commands(&cmds, "terminal");
        assert_eq!(by_title.len(), 1);
        assert_eq!(by_title[0].id(), "new-tab");

        let by_shortcut = filter_commands(&cmds, "ctrl+4");
        assert_eq!(by_shortcut.len(), 1);
        assert_eq!(by_shortcut[0].id(), "ports");

        assert!(filter_commands(&cmds, "nonexistent").is_empty());
    }

    #[test]
    fn filters_multi_word_and_category() {
        let cmds = vec![
            PaletteCommand::new("script-1", "CMDGui: dev", "", PaletteAction::NewTab)
                .with_category("Script"),
            PaletteCommand::new("hist-1", "cargo build --release", "", PaletteAction::NewTab)
                .with_category("History"),
        ];
        assert_eq!(filter_commands(&cmds, "cmdgui dev").len(), 1);
        assert_eq!(filter_commands(&cmds, "history cargo").len(), 1);
    }
}
