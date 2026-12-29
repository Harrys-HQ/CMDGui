use crate::store::default_config_path;
use crate::updater::{APP_VERSION, DEFAULT_UPDATE_URL, UpdateManifest, UpdateStatus, check_for_updates};
use cmdgui_shared::{
    AppSettings, CliProfile, CommandHistoryEntry, CommandSnippet, ShellKind, TerminalColorScheme,
    ThemePreference, WindowBackdrop,
};
use std::collections::HashSet;
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::base::{Disableable as _, StyledExt as _};
use gpui_kit::component::{
    ActiveTheme as _, Icon, Sizable as _, WindowExt as _,
    button::{Button, ButtonVariants as _},
    dialog::{DialogClose, DialogFooter},
    h_flex,
    input::{Input, InputState},
    switch::Switch,
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    App, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, StatefulInteractiveElement as _, Styled as _, Window,
    div, px,
};
use std::rc::Rc;

type OnSettingsChange = Rc<dyn Fn(AppSettings, &mut Window, &mut App)>;
type OnRunHistory = Rc<dyn Fn(String, &mut Window, &mut App)>;
type OnClearHistory = Rc<dyn Fn(&mut App)>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SettingsTab {
    General,
    Terminal,
    History,
    Shortcuts,
    About,
}

impl SettingsTab {
    const ALL: [Self; 5] = [
        Self::General,
        Self::Terminal,
        Self::History,
        Self::Shortcuts,
        Self::About,
    ];

    fn label(&self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Terminal => "Terminal",
            Self::History => "History",
            Self::Shortcuts => "Shortcuts",
            Self::About => "About",
        }
    }

    fn icon(&self) -> LucideIcon {
        match self {
            Self::General => LucideIcon::SlidersHorizontal,
            Self::Terminal => LucideIcon::SquareTerminal,
            Self::History => LucideIcon::Clock,
            Self::Shortcuts => LucideIcon::Keyboard,
            Self::About => LucideIcon::Info,
        }
    }
}

#[derive(Clone, Debug)]
enum UpdateCheckState {
    Idle,
    Checking,
    UpToDate,
    Available(UpdateManifest),
    Error(String),
}

struct SettingsDialogView {
    active_tab: SettingsTab,
    draft: AppSettings,
    history: Vec<CommandHistoryEntry>,
    available_cli_ids: HashSet<String>,
    cli_name_input: Entity<InputState>,
    cli_cmd_input: Entity<InputState>,
    snippet_name_input: Entity<InputState>,
    snippet_text_input: Entity<InputState>,
    update_state: UpdateCheckState,
    on_change: OnSettingsChange,
    on_run_history: OnRunHistory,
    on_clear_history: OnClearHistory,
}

impl SettingsDialogView {
    #[allow(clippy::too_many_arguments)]
    fn new(
        initial: AppSettings,
        history: Vec<CommandHistoryEntry>,
        available_cli_ids: HashSet<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
        on_change: OnSettingsChange,
        on_run_history: OnRunHistory,
        on_clear_history: OnClearHistory,
    ) -> Self {
        let cli_name_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Name (e.g. Goose)"));
        let cli_cmd_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Command (e.g. goose)"));
        let snippet_name_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Name (e.g. Review Diff)"));
        let snippet_text_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Prompt or command text..."));
        Self {
            active_tab: SettingsTab::General,
            draft: initial,
            history,
            available_cli_ids,
            cli_name_input,
            cli_cmd_input,
            snippet_name_input,
            snippet_text_input,
            update_state: UpdateCheckState::Idle,
            on_change,
            on_run_history,
            on_clear_history,
        }
    }

    fn trigger_update_check(&mut self, cx: &mut Context<Self>) {
        self.update_state = UpdateCheckState::Checking;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_executor()
                .spawn(async { check_for_updates(DEFAULT_UPDATE_URL) })
                .await;
            let _ = this.update(cx, |view, cx| {
                view.update_state = match result {
                    Ok(UpdateStatus::UpToDate) => UpdateCheckState::UpToDate,
                    Ok(UpdateStatus::UpdateAvailable(m)) => UpdateCheckState::Available(m),
                    Err(err) => UpdateCheckState::Error(err),
                };
                cx.notify();
            });
        })
        .detach();
    }

    fn emit_change(&self, window: &mut Window, cx: &mut Context<Self>) {
        (self.on_change)(self.draft.clone(), window, cx);
        cx.notify();
    }

    fn section_card(&self, title: &'static str, cx: &Context<Self>) -> gpui_kit::Div {
        let theme = cx.theme();
        v_flex()
            .w_full()
            .gap_3()
            .p_3p5()
            .rounded_xl()
            .bg(theme.background.opacity(0.6))
            .border_1()
            .border_color(theme.border)
            .child(
                div()
                    .text_xs()
                    .font_semibold()
                    .text_color(theme.muted_foreground)
                    .child(title),
            )
    }

    fn toggle_row(
        &self,
        id: &'static str,
        title: &'static str,
        subtitle: &'static str,
        checked: bool,
        on_toggle: impl Fn(&mut Self, bool, &mut Window, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = cx.theme();
        h_flex()
            .w_full()
            .justify_between()
            .items_center()
            .gap_3()
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .gap_0p5()
                    .child(
                        div()
                            .text_sm()
                            .font_medium()
                            .text_color(theme.foreground)
                            .child(title),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child(subtitle),
                    ),
            )
            .child(
                Switch::new(id)
                    .checked(checked)
                    .on_change(cx.listener(move |this, next, window, cx| {
                        on_toggle(this, *next, window, cx);
                    })),
            )
    }

    fn render_general(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let fg = theme.foreground;
        let muted = theme.muted_foreground;

        v_flex()
            .gap_3()
            .child(
                self.section_card("APPEARANCE & LAYOUT", cx)
                    .child(
                        v_flex()
                            .gap_2()
                            .child(
                                div()
                                    .text_xs()
                                    .font_medium()
                                    .text_color(muted)
                                    .child("UI Theme Preset"),
                            )
                            .child(
                                h_flex()
                                    .gap_1p5()
                                    .flex_wrap()
                                    .children(ThemePreference::ALL.into_iter().map(|pref| {
                                        let selected = self.draft.theme() == pref;
                                        let id: SharedString =
                                            format!("settings-theme-{pref:?}").into();
                                        let btn = Button::new(id).small().label(pref.label()).on_click(
                                            cx.listener(move |this, _, window, cx| {
                                                this.draft.set_theme(pref);
                                                this.emit_change(window, cx);
                                            }),
                                        );
                                        if selected { btn.primary() } else { btn.outline() }
                                    })),
                            ),
                    )
                    .child(
                        h_flex()
                            .w_full()
                            .justify_between()
                            .items_center()
                            .child(
                                div()
                                    .text_sm()
                                    .font_medium()
                                    .text_color(fg)
                                    .child("Sidebar Width"),
                            )
                            .child(
                                h_flex()
                                    .gap_1p5()
                                    .items_center()
                                    .child(
                                        Button::new("sidebar-w-dec")
                                            .small()
                                            .outline()
                                            .label("-")
                                            .disabled(
                                                self.draft.sidebar_width()
                                                    <= AppSettings::MIN_SIDEBAR_WIDTH,
                                            )
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                this.draft.set_sidebar_width(
                                                    this.draft.sidebar_width().saturating_sub(20),
                                                );
                                                this.emit_change(window, cx);
                                            })),
                                    )
                                    .child(
                                        div()
                                            .px_2p5()
                                            .text_xs()
                                            .font_family("Consolas")
                                            .text_color(fg)
                                            .child(format!("{} px", self.draft.sidebar_width())),
                                    )
                                    .child(
                                        Button::new("sidebar-w-inc")
                                            .small()
                                            .outline()
                                            .label("+")
                                            .disabled(
                                                self.draft.sidebar_width()
                                                    >= AppSettings::MAX_SIDEBAR_WIDTH,
                                            )
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                this.draft.set_sidebar_width(
                                                    this.draft.sidebar_width().saturating_add(20),
                                                );
                                                this.emit_change(window, cx);
                                            })),
                                    ),
                            ),
                    )
                    .child(
                        h_flex()
                            .w_full()
                            .justify_between()
                            .items_center()
                            .child(
                                div()
                                    .text_sm()
                                    .font_medium()
                                    .text_color(fg)
                                    .child("Interface Size"),
                            )
                            .child(
                                h_flex()
                                    .gap_1p5()
                                    .items_center()
                                    .child(
                                        Button::new("ui-font-dec")
                                            .small()
                                            .outline()
                                            .label("-")
                                            .disabled(
                                                self.draft.ui_font_size()
                                                    <= AppSettings::MIN_UI_FONT_SIZE,
                                            )
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                this.draft.set_ui_font_size(
                                                    this.draft.ui_font_size().saturating_sub(1),
                                                );
                                                this.emit_change(window, cx);
                                            })),
                                    )
                                    .child(
                                        div()
                                            .px_2p5()
                                            .text_xs()
                                            .font_family("Consolas")
                                            .text_color(fg)
                                            .child(format!("{} px", self.draft.ui_font_size())),
                                    )
                                    .child(
                                        Button::new("ui-font-inc")
                                            .small()
                                            .outline()
                                            .label("+")
                                            .disabled(
                                                self.draft.ui_font_size()
                                                    >= AppSettings::MAX_UI_FONT_SIZE,
                                            )
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                this.draft.set_ui_font_size(
                                                    this.draft.ui_font_size().saturating_add(1),
                                                );
                                                this.emit_change(window, cx);
                                            })),
                                    ),
                            ),
                    )
                    .child(
                        v_flex()
                            .gap_2()
                            .child(
                                div()
                                    .text_xs()
                                    .font_medium()
                                    .text_color(muted)
                                    .child("Window Backdrop (Windows 11)"),
                            )
                            .child(
                                h_flex()
                                    .gap_1p5()
                                    .flex_wrap()
                                    .children(WindowBackdrop::ALL.into_iter().map(|bd| {
                                        let selected = self.draft.backdrop() == bd;
                                        let id: SharedString =
                                            format!("settings-backdrop-{bd:?}").into();
                                        let btn = Button::new(id).small().label(bd.label()).on_click(
                                            cx.listener(move |this, _, window, cx| {
                                                this.draft.set_backdrop(bd);
                                                this.emit_change(window, cx);
                                            }),
                                        );
                                        if selected { btn.primary() } else { btn.outline() }
                                    })),
                            ),
                    )
                    .child(self.toggle_row(
                        "settings-top-tab-bar",
                        "Show Top Tab Bar",
                        "Display workspace tabs & split controls above the terminal",
                        self.draft.show_top_tab_bar(),
                        |this, checked, window, cx| {
                            this.draft.set_show_top_tab_bar(checked);
                            this.emit_change(window, cx);
                        },
                        cx,
                    )),
            )
            .child(
                self.section_card("POWER & WORKFLOW", cx)
                    .child(self.toggle_row(
                        "settings-stay-awake",
                        "Stay Awake",
                        "Prevent Windows from sleeping or turning off the display while running",
                        self.draft.stay_awake(),
                        |this, checked, window, cx| {
                            this.draft.set_stay_awake(checked);
                            this.emit_change(window, cx);
                        },
                        cx,
                    ))
                    .child(self.toggle_row(
                        "settings-quake-mode",
                        "Quake Mode",
                        "Keep always-on-top & toggle globally with Ctrl+Alt+`",
                        self.draft.quake_mode(),
                        |this, checked, window, cx| {
                            this.draft.set_quake_mode(checked);
                            this.emit_change(window, cx);
                        },
                        cx,
                    ))
                    .child(self.toggle_row(
                        "settings-yolo",
                        "YOLO Auto-Responder",
                        "Automatically confirm standard (y/n) CLI prompts",
                        self.draft.yolo_mode(),
                        |this, checked, window, cx| {
                            this.draft.set_yolo_mode(checked);
                            this.emit_change(window, cx);
                        },
                        cx,
                    )),
            )
    }

    fn render_terminal(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let fg = theme.foreground;
        let muted = theme.muted_foreground;

        v_flex()
            .gap_3()
            .child(
                self.section_card("SHELL & COLOR SCHEME", cx)
                    .child(
                        v_flex()
                            .gap_2()
                            .child(
                                div()
                                    .text_xs()
                                    .font_medium()
                                    .text_color(muted)
                                    .child("Default Shell for New Workspaces"),
                            )
                            .child(h_flex().gap_1p5().flex_wrap().children(
                                ShellKind::ALL.into_iter().map(|shell| {
                                    let selected = self.draft.default_shell() == shell;
                                    let id: SharedString = format!("settings-shell-{shell:?}").into();
                                    let btn =
                                        Button::new(id).small().label(shell.label()).on_click(
                                            cx.listener(move |this, _, window, cx| {
                                                this.draft.set_default_shell(shell);
                                                this.emit_change(window, cx);
                                            }),
                                        );
                                    if selected { btn.primary() } else { btn.outline() }
                                }),
                            )),
                    )
                    .child(
                        v_flex()
                            .gap_2()
                            .child(
                                div()
                                    .text_xs()
                                    .font_medium()
                                    .text_color(muted)
                                    .child("Terminal Color Scheme"),
                            )
                            .child(h_flex().gap_1p5().flex_wrap().children(
                                TerminalColorScheme::ALL.into_iter().map(|scheme| {
                                    let selected = self.draft.terminal_scheme() == scheme;
                                    let id: SharedString =
                                        format!("settings-scheme-{scheme:?}").into();
                                    let btn =
                                        Button::new(id).small().label(scheme.label()).on_click(
                                            cx.listener(move |this, _, window, cx| {
                                                this.draft.set_terminal_scheme(scheme);
                                                this.emit_change(window, cx);
                                            }),
                                        );
                                    if selected { btn.primary() } else { btn.outline() }
                                }),
                            )),
                    ),
            )
            .child(
                self.section_card("TYPOGRAPHY & SCROLLBACK", cx)
                    .child(
                        h_flex()
                            .w_full()
                            .justify_between()
                            .items_center()
                            .child(
                                div()
                                    .text_sm()
                                    .font_medium()
                                    .text_color(fg)
                                    .child("Font Size"),
                            )
                            .child(
                                h_flex()
                                    .gap_1p5()
                                    .items_center()
                                    .child(
                                        Button::new("font-size-dec")
                                            .small()
                                            .outline()
                                            .label("-")
                                            .disabled(
                                                self.draft.font_size()
                                                    <= AppSettings::MIN_FONT_SIZE,
                                            )
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                this.draft.set_font_size(
                                                    this.draft.font_size().saturating_sub(1),
                                                );
                                                this.emit_change(window, cx);
                                            })),
                                    )
                                    .child(
                                        div()
                                            .px_2p5()
                                            .text_xs()
                                            .font_family("Consolas")
                                            .text_color(fg)
                                            .child(format!("{} px", self.draft.font_size())),
                                    )
                                    .child(
                                        Button::new("font-size-inc")
                                            .small()
                                            .outline()
                                            .label("+")
                                            .disabled(
                                                self.draft.font_size()
                                                    >= AppSettings::MAX_FONT_SIZE,
                                            )
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                this.draft.set_font_size(
                                                    this.draft.font_size().saturating_add(1),
                                                );
                                                this.emit_change(window, cx);
                                            })),
                                    ),
                            ),
                    )
                    .child(
                        v_flex()
                            .gap_2()
                            .child(
                                div()
                                    .text_xs()
                                    .font_medium()
                                    .text_color(muted)
                                    .child("Font Family"),
                            )
                            .child(h_flex().gap_1p5().flex_wrap().children(
                                AppSettings::FONT_PRESETS.into_iter().map(|family| {
                                    let selected =
                                        self.draft.font_family().eq_ignore_ascii_case(family);
                                    let id: SharedString =
                                        format!("font-family-{family}").into();
                                    let btn = Button::new(id).small().label(family).on_click(
                                        cx.listener(move |this, _, window, cx| {
                                            this.draft.set_font_family(family);
                                            this.emit_change(window, cx);
                                        }),
                                    );
                                    if selected { btn.primary() } else { btn.outline() }
                                }),
                            )),
                    )
                    .child(
                        h_flex()
                            .w_full()
                            .justify_between()
                            .items_center()
                            .child(
                                div()
                                    .text_sm()
                                    .font_medium()
                                    .text_color(fg)
                                    .child("Scrollback Lines"),
                            )
                            .child(
                                h_flex()
                                    .gap_1()
                                    .children([1000usize, 2000, 5000, 10000].into_iter().map(
                                        |lines| {
                                            let selected = self.draft.scrollback_lines() == lines;
                                            let id: SharedString =
                                                format!("scrollback-{lines}").into();
                                            let btn = Button::new(id)
                                                .small()
                                                .label(format!("{lines}"))
                                                .on_click(cx.listener(move |this, _, window, cx| {
                                                    this.draft.set_scrollback_lines(lines);
                                                    this.emit_change(window, cx);
                                                }));
                                            if selected { btn.primary() } else { btn.outline() }
                                        },
                                    )),
                            ),
                    ),
            )
            .child(
                self.section_card("AI & TUI CLI PROFILES", cx)
                    .child(
                        v_flex()
                            .gap_1p5()
                            .children(
                                CliProfile::builtin_presets()
                                    .into_iter()
                                    .chain(self.draft.custom_cli_profiles().iter().cloned())
                                    .map(|profile| {
                                        let installed = self.available_cli_ids.contains(&profile.id);
                                        let is_custom = !profile.builtin;
                                        let remove_id = profile.id.clone();
                                        let badge_bg = if installed {
                                            theme.success.opacity(0.18)
                                        } else {
                                            theme.secondary
                                        };
                                        let badge_fg = if installed {
                                            theme.success
                                        } else {
                                            muted
                                        };
                                        h_flex()
                                            .w_full()
                                            .px_2p5()
                                            .py_1p5()
                                            .justify_between()
                                            .items_center()
                                            .rounded_lg()
                                            .bg(theme.secondary.opacity(0.45))
                                            .child(
                                                h_flex()
                                                    .gap_2()
                                                    .items_center()
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .font_medium()
                                                            .text_color(fg)
                                                            .child(profile.name),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .font_family("Consolas")
                                                            .text_color(muted)
                                                            .child(profile.program),
                                                    ),
                                            )
                                            .child(
                                                h_flex()
                                                    .gap_1p5()
                                                    .items_center()
                                                    .child(
                                                        div()
                                                            .px_1p5()
                                                            .py_0p5()
                                                            .rounded_md()
                                                            .bg(badge_bg)
                                                            .text_xs()
                                                            .text_color(badge_fg)
                                                            .child(if installed {
                                                                "Installed"
                                                            } else {
                                                                "Not in PATH"
                                                            }),
                                                    )
                                                    .when(is_custom, |row| {
                                                        let btn_id: SharedString =
                                                            format!("rm-cli-{remove_id}").into();
                                                        row.child(
                                                            Button::new(btn_id)
                                                                .xsmall()
                                                                .ghost()
                                                                .icon(LucideIcon::Trash)
                                                                .on_click(cx.listener(
                                                                    move |this, _, window, cx| {
                                                                        this.draft
                                                                            .remove_custom_cli_profile(
                                                                                &remove_id,
                                                                            );
                                                                        this.emit_change(window, cx);
                                                                    },
                                                                )),
                                                        )
                                                    }),
                                            )
                                    }),
                            ),
                    )
                    .child(
                        h_flex()
                            .w_full()
                            .gap_1p5()
                            .items_center()
                            .child(div().flex_1().child(Input::new(&self.cli_name_input).small()))
                            .child(div().flex_1().child(Input::new(&self.cli_cmd_input).small()))
                            .child(
                                Button::new("add-custom-cli")
                                    .small()
                                    .primary()
                                    .label("Add CLI")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        let name = this
                                            .cli_name_input
                                            .read(cx)
                                            .value()
                                            .trim()
                                            .to_string();
                                        let cmd = this
                                            .cli_cmd_input
                                            .read(cx)
                                            .value()
                                            .trim()
                                            .to_string();
                                        if name.is_empty() || cmd.is_empty() {
                                            return;
                                        }
                                        let id = cmd
                                            .to_ascii_lowercase()
                                            .replace(|c: char| !c.is_ascii_alphanumeric(), "-");
                                        this.draft
                                            .add_custom_cli_profile(CliProfile::new(id, name, cmd));
                                        this.cli_name_input
                                            .update(cx, |s, cx| s.set_value("", window, cx));
                                        this.cli_cmd_input
                                            .update(cx, |s, cx| s.set_value("", window, cx));
                                        this.emit_change(window, cx);
                                    })),
                            ),
                    ),
            )
    }

    fn render_history(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let fg = theme.foreground;
        let muted = theme.muted_foreground;
        let row_bg = theme.secondary.opacity(0.6);
        let row_hover = theme.muted;

        v_flex()
            .gap_3()
            .child(
                self.section_card("PROMPT & COMMAND SNIPPETS", cx)
                    .child(
                        v_flex()
                            .gap_1()
                            .children(self.draft.snippets().iter().map(|snippet| {
                                let sid = snippet.id.clone();
                                let run_text = snippet.text.clone();
                                let del_id = snippet.id.clone();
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
                                                    .text_xs()
                                                    .font_medium()
                                                    .text_color(fg)
                                                    .child(snippet.name.clone()),
                                            )
                                            .child(
                                                div()
                                                    .font_family("Consolas")
                                                    .text_xs()
                                                    .text_color(muted)
                                                    .overflow_hidden()
                                                    .child(snippet.text.clone()),
                                            ),
                                    )
                                    .child(
                                        h_flex()
                                            .gap_1()
                                            .flex_shrink_0()
                                            .child(
                                                Button::new(SharedString::from(format!(
                                                    "run-snip-{sid}"
                                                )))
                                                .xsmall()
                                                .outline()
                                                .label("Run")
                                                .on_click(cx.listener(move |this, _, window, cx| {
                                                    (this.on_run_history)(
                                                        run_text.clone(),
                                                        window,
                                                        cx,
                                                    );
                                                })),
                                            )
                                            .child(
                                                Button::new(SharedString::from(format!(
                                                    "del-snip-{del_id}"
                                                )))
                                                .xsmall()
                                                .ghost()
                                                .icon(LucideIcon::Trash)
                                                .on_click(cx.listener(move |this, _, window, cx| {
                                                    this.draft.remove_snippet(&del_id);
                                                    this.emit_change(window, cx);
                                                })),
                                            ),
                                    )
                            })),
                    )
                    .child(
                        h_flex()
                            .w_full()
                            .gap_1p5()
                            .items_center()
                            .child(div().w(px(150.)).child(Input::new(&self.snippet_name_input).small()))
                            .child(div().flex_1().child(Input::new(&self.snippet_text_input).small()))
                            .child(
                                Button::new("add-snippet")
                                    .small()
                                    .primary()
                                    .label("Add")
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        let name = this
                                            .snippet_name_input
                                            .read(cx)
                                            .value()
                                            .trim()
                                            .to_string();
                                        let text = this
                                            .snippet_text_input
                                            .read(cx)
                                            .value()
                                            .trim()
                                            .to_string();
                                        if name.is_empty() || text.is_empty() {
                                            return;
                                        }
                                        let id = name
                                            .to_ascii_lowercase()
                                            .replace(|c: char| !c.is_ascii_alphanumeric(), "-");
                                        this.draft.add_snippet(CommandSnippet::new(
                                            id, name, text, true,
                                        ));
                                        this.snippet_name_input
                                            .update(cx, |s, cx| s.set_value("", window, cx));
                                        this.snippet_text_input
                                            .update(cx, |s, cx| s.set_value("", window, cx));
                                        this.emit_change(window, cx);
                                    })),
                            ),
                    ),
            )
            .child(
                self.section_card("COMMAND HISTORY", cx)
            .child(
                h_flex()
                    .justify_between()
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .child(format!("{} recorded command(s)", self.history.len())),
                    )
                    .child(
                        Button::new("clear-history")
                            .xsmall()
                            .outline()
                            .label("Clear History")
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.history.clear();
                                (this.on_clear_history)(cx);
                                cx.notify();
                            })),
                    ),
            )
            .child(
                v_flex()
                    .id("settings-history-scroll")
                    .max_h(px(260.))
                    .overflow_y_scroll()
                    .gap_1()
                    .children(self.history.is_empty().then(|| {
                        div()
                            .py_4()
                            .text_xs()
                            .text_color(muted)
                            .child("No recorded commands yet. Run a script or task to populate history.")
                    }))
                    .children(self.history.iter().enumerate().map(|(idx, entry)| {
                        let cmd = entry.command().to_string();
                        let id: SharedString = format!("hist-{idx}").into();
                        h_flex()
                            .id(id)
                            .w_full()
                            .px_2p5()
                            .py_1p5()
                            .justify_between()
                            .rounded_lg()
                            .bg(row_bg)
                            .hover(move |r| r.bg(row_hover))
                            .child(
                                div()
                                    .font_family("Consolas")
                                    .text_xs()
                                    .text_color(fg)
                                    .child(cmd.clone()),
                            )
                            .child(
                                Button::new(SharedString::from(format!("run-hist-{idx}")))
                                    .xsmall()
                                    .ghost()
                                    .label("Run")
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        window.close_dialog(cx);
                                        (this.on_run_history)(cmd.clone(), window, cx);
                                    })),
                            )
                    })),
            ),
            )
    }

    fn render_shortcuts(&self, cx: &Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let fg = theme.foreground;
        let badge_bg = theme.secondary;
        let badge_fg = theme.primary_hover;
        let row_bg = theme.secondary.opacity(0.45);
        let shortcuts = [
            ("Ctrl+Shift+P", "Open Command Palette"),
            ("Ctrl+Shift+T", "New Terminal Tab"),
            ("Ctrl+Shift+W", "Close Active Tab"),
            ("Ctrl+Shift+D", "Split Pane Horizontally"),
            ("Ctrl+Shift+E", "Split Pane Vertically"),
            ("Ctrl+Shift+X", "Close Active Pane"),
            ("Ctrl+Shift+Z", "Toggle Pane Zoom"),
            ("Ctrl+Shift+B", "Toggle Broadcast Mode"),
            ("Ctrl+Shift+F", "Find in Terminal"),
            ("Ctrl+Shift+C / V", "Copy Selection / Paste"),
            ("Ctrl+Tab / Ctrl+Shift+Tab", "Next / Previous Tab"),
            ("Ctrl+1 .. Ctrl+4", "Switch Sidebar View"),
            ("Ctrl+,", "Open Settings"),
        ];

        self.section_card("KEYBOARD SHORTCUTS", cx).child(
            v_flex()
                .id("shortcuts-scroll")
                .max_h(px(280.))
                .overflow_y_scroll()
                .gap_1()
                .children(shortcuts.into_iter().map(|(keys, desc)| {
                    h_flex()
                        .w_full()
                        .px_2p5()
                        .py_1p5()
                        .justify_between()
                        .rounded_lg()
                        .bg(row_bg)
                        .child(div().text_xs().text_color(fg).child(desc))
                        .child(
                            div()
                                .px_2()
                                .py_0p5()
                                .rounded_md()
                                .bg(badge_bg)
                                .font_family("Consolas")
                                .text_xs()
                                .text_color(badge_fg)
                                .child(keys),
                        )
                })),
        )
    }

    fn render_about(&self, cx: &Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let fg = theme.foreground;
        let muted = theme.muted_foreground;
        let path_bg = theme.secondary;
        let success = theme.success;
        let warning = theme.warning;
        let danger = theme.danger;
        let config_path = default_config_path().display().to_string();
        let update_state = self.update_state.clone();
        let is_checking = matches!(update_state, UpdateCheckState::Checking);

        v_flex()
            .gap_3()
            .child(
                self.section_card("APPLICATION", cx)
                    .child(
                        h_flex()
                            .w_full()
                            .justify_between()
                            .items_center()
                            .child(
                                v_flex()
                                    .gap_0p5()
                                    .child(
                                        div()
                                            .text_base()
                                            .font_semibold()
                                            .text_color(fg)
                                            .child(format!("CMDGui-GPUI v{APP_VERSION}")),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(muted)
                                            .child("Native Rust + GPUI Kit workspace manager and ConPTY terminal emulator."),
                                    ),
                            )
                            .child(
                                Button::new("settings-check-updates")
                                    .small()
                                    .outline()
                                    .disabled(is_checking)
                                    .label(if is_checking { "Checking..." } else { "Check for Updates" })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.trigger_update_check(cx);
                                    })),
                            ),
                    )
                    .children(match update_state {
                        UpdateCheckState::Idle => None,
                        UpdateCheckState::Checking => Some(
                            div()
                                .text_xs()
                                .text_color(muted)
                                .child("Contacting GitHub Releases...")
                                .into_any_element(),
                        ),
                        UpdateCheckState::UpToDate => Some(
                            div()
                                .text_xs()
                                .text_color(success)
                                .child("You are on the latest version.")
                                .into_any_element(),
                        ),
                        UpdateCheckState::Available(manifest) => {
                            let url = manifest.download_url().to_string();
                            Some(
                                h_flex()
                                    .w_full()
                                    .p_2p5()
                                    .justify_between()
                                    .items_center()
                                    .rounded_lg()
                                    .bg(path_bg)
                                    .child(
                                        v_flex()
                                            .gap_0p5()
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_semibold()
                                                    .text_color(warning)
                                                    .child(format!(
                                                        "Update available: v{}",
                                                        manifest.version()
                                                    )),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(muted)
                                                    .child(manifest.notes().to_string()),
                                            ),
                                    )
                                    .child(
                                        Button::new("settings-open-update")
                                            .small()
                                            .primary()
                                            .label("Download")
                                            .on_click(move |_, _, cx| {
                                                cx.open_url(&url);
                                            }),
                                    )
                                    .into_any_element(),
                            )
                        }
                        UpdateCheckState::Error(err) => Some(
                            div()
                                .text_xs()
                                .text_color(danger)
                                .child(format!("Update check failed: {err}"))
                                .into_any_element(),
                        ),
                    })
                    .child(
                        v_flex()
                            .gap_1()
                            .child(
                                div()
                                    .text_xs()
                                    .font_medium()
                                    .text_color(muted)
                                    .child("Config File"),
                            )
                            .child(
                                div()
                                    .p_2p5()
                                    .rounded_lg()
                                    .bg(path_bg)
                                    .font_family("Consolas")
                                    .text_xs()
                                    .text_color(fg)
                                    .child(config_path),
                            ),
                    ),
            )
    }
}

impl Render for SettingsDialogView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let active = self.active_tab;

        let body = match active {
            SettingsTab::General => self.render_general(cx).into_any_element(),
            SettingsTab::Terminal => self.render_terminal(cx).into_any_element(),
            SettingsTab::History => self.render_history(cx).into_any_element(),
            SettingsTab::Shortcuts => self.render_shortcuts(cx).into_any_element(),
            SettingsTab::About => self.render_about(cx).into_any_element(),
        };

        let theme = cx.theme();
        let seg_bg = theme.background;
        let active_pill_bg = theme.secondary;
        let border = theme.border;
        let fg = theme.foreground;
        let muted_fg = theme.muted_foreground;
        let primary_hover = theme.primary_hover;

        v_flex()
            .w(px(580.))
            .gap_3()
            .py_1()
            .child(
                h_flex()
                    .w_full()
                    .p_1()
                    .gap_1()
                    .rounded_xl()
                    .bg(seg_bg)
                    .border_1()
                    .border_color(border)
                    .children(SettingsTab::ALL.into_iter().map(|tab| {
                        let is_active = active == tab;
                        let id: SharedString = format!("settings-tab-{tab:?}").into();
                        h_flex()
                            .id(id)
                            .flex_1()
                            .h(px(30.))
                            .px_2()
                            .gap_1p5()
                            .justify_center()
                            .items_center()
                            .rounded_lg()
                            .cursor_pointer()
                            .border_1()
                            .border_color(if is_active { border } else { seg_bg })
                            .when(is_active, |el| el.bg(active_pill_bg).shadow_sm())
                            .hover(|el| el.bg(active_pill_bg.opacity(0.6)))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.active_tab = tab;
                                cx.notify();
                            }))
                            .child(
                                Icon::new(tab.icon())
                                    .xsmall()
                                    .text_color(if is_active { primary_hover } else { muted_fg }),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .font_medium()
                                    .text_color(if is_active { fg } else { muted_fg })
                                    .child(tab.label()),
                            )
                    })),
            )
            .child(
                v_flex()
                    .id("settings-body-scroll")
                    .max_h(px(440.))
                    .overflow_y_scroll()
                    .child(body),
            )
    }
}

/// Opens the multi-tab application settings dialog.
#[allow(clippy::too_many_arguments)]
pub fn open_settings_dialog(
    initial: AppSettings,
    history: Vec<CommandHistoryEntry>,
    available_cli_ids: HashSet<String>,
    window: &mut Window,
    cx: &mut App,
    on_change: impl Fn(AppSettings, &mut Window, &mut App) + 'static,
    on_run_history: impl Fn(String, &mut Window, &mut App) + 'static,
    on_clear_history: impl Fn(&mut App) + 'static,
) {
    let view: Entity<SettingsDialogView> = cx.new(|cx| {
        SettingsDialogView::new(
            initial,
            history,
            available_cli_ids,
            window,
            cx,
            Rc::new(on_change),
            Rc::new(on_run_history),
            Rc::new(on_clear_history),
        )
    });

    window.open_dialog(cx, move |dialog, _, cx| {
        dialog
            .w(px(620.))
            .title("Settings")
            .child(view.clone())
            .footer(
                DialogFooter::new()
                    .justify_between()
                    .child(
                        div()
                            .text_xs()
                            .text_color(gpui_kit::component::ActiveTheme::theme(cx).muted_foreground)
                            .child(format!("CMDGui-GPUI v{APP_VERSION}")),
                    )
                    .child(
                        DialogClose::new()
                            .child(Button::new("settings-done").primary().label("Done")),
                    ),
            )
    });
}
