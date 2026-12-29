use cmdgui_shared::{ProjectId, SavedLayout};
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::{
    ActiveTheme as _, Icon, Sizable as _,
    button::{Button, ButtonVariants as _},
    h_flex, v_flex,
};
use gpui_kit::{
    Context, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, div, linear_color_stop, linear_gradient, px,
};

use crate::model::WorkspaceModel;
use crate::workspace_view::WorkspaceView;

pub(crate) fn render_welcome_dashboard(
    model: &WorkspaceModel,
    cx: &mut Context<WorkspaceView>,
) -> impl IntoElement {
    let theme = cx.theme();
    let layouts: Vec<SavedLayout> = model.saved_layouts().to_vec();

    v_flex()
        .flex_1()
        .size_full()
        .p_8()
        .items_center()
        .justify_center()
        .bg(theme.sidebar)
        .child(
            v_flex()
                .w(px(600.))
                .gap_5()
                .p_6()
                .rounded_xl()
                .border_1()
                .border_color(theme.border)
                .bg(linear_gradient(
                    180.,
                    linear_color_stop(theme.secondary, 0.),
                    linear_color_stop(theme.sidebar, 1.),
                ))
                .shadow_lg()
                .child(
                    h_flex()
                        .gap_3()
                        .child(
                            h_flex()
                                .w(px(40.))
                                .h(px(40.))
                                .justify_center()
                                .items_center()
                                .rounded_lg()
                                .bg(linear_gradient(
                                    135.,
                                    linear_color_stop(theme.primary, 0.),
                                    linear_color_stop(theme.primary_hover, 1.),
                                ))
                                .shadow_md()
                                .child(
                                    Icon::new(LucideIcon::SquareTerminal)
                                        .text_color(theme.primary_foreground),
                                ),
                        )
                        .child(
                            v_flex()
                                .gap_0p5()
                                .child(
                                    div()
                                        .text_lg()
                                        .font_bold()
                                        .text_color(theme.foreground)
                                        .child("CmdGUI"),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(theme.muted_foreground)
                                        .child("Native GPUI workspace manager & ConPTY terminal"),
                                ),
                        ),
                )
                .child(
                    h_flex()
                        .gap_2()
                        .flex_wrap()
                        .child(
                            Button::new("welcome-new-tab")
                                .primary()
                                .icon(LucideIcon::Plus)
                                .label("New Terminal Tab")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.open_new_tab(window, cx);
                                })),
                        )
                        .child(
                            Button::new("welcome-add-folder")
                                .outline()
                                .icon(LucideIcon::FolderPlus)
                                .label("Add Workspace")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.prompt_add_workspace(window, cx);
                                })),
                        )
                        .child(
                            Button::new("welcome-palette")
                                .outline()
                                .icon(LucideIcon::Command)
                                .label("Command Palette")
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.open_palette(window, cx);
                                })),
                        ),
                )
                .child(
                    v_flex()
                        .gap_2()
                        .child(
                            div()
                                .text_xs()
                                .font_semibold()
                                .text_color(theme.muted_foreground)
                                .child("RECENT WORKSPACES"),
                        )
                        .children(model.projects().iter().map(|project| {
                            let project_id: ProjectId = project.id().clone();
                            let id: SharedString =
                                format!("welcome-proj-{}", project_id.as_str()).into();
                            h_flex()
                                .id(id)
                                .w_full()
                                .px_3p5()
                                .py_2p5()
                                .justify_between()
                                .rounded_lg()
                                .border_1()
                                .border_color(theme.border)
                                .bg(theme.background.opacity(0.8))
                                .shadow_sm()
                                .cursor_pointer()
                                .hover(|el| {
                                    el.bg(theme.muted)
                                        .border_color(theme.primary.opacity(0.5))
                                })
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.open_tab_in_project(&project_id, window, cx);
                                }))
                                .child(
                                    v_flex()
                                        .child(
                                            div()
                                                .text_sm()
                                                .font_medium()
                                                .text_color(theme.foreground)
                                                .child(project.name().to_string()),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(theme.muted_foreground)
                                                .child(project.root_path().to_string()),
                                        ),
                                )
                                .child(
                                    h_flex()
                                        .px_2()
                                        .py_1()
                                        .gap_1()
                                        .rounded_md()
                                        .bg(theme.success.opacity(0.14))
                                        .border_1()
                                        .border_color(theme.success.opacity(0.35))
                                        .child(
                                            Icon::new(LucideIcon::Play)
                                                .xsmall()
                                                .text_color(theme.success),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_medium()
                                                .text_color(theme.success)
                                                .child("Open"),
                                        ),
                                )
                        })),
                )
                .children((!layouts.is_empty()).then(|| {
                    v_flex()
                        .gap_2()
                        .child(
                            div()
                                .text_xs()
                                .font_semibold()
                                .text_color(theme.muted_foreground)
                                .child("SAVED LAYOUTS"),
                        )
                        .child(
                            h_flex()
                                .gap_2()
                                .flex_wrap()
                                .children(layouts.into_iter().map(|layout| {
                                    let name = layout.name().to_string();
                                    let project_ids = layout.project_ids().to_vec();
                                    let id: SharedString = format!("layout-{name}").into();
                                    Button::new(id)
                                        .outline()
                                        .label(name)
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.load_saved_layout(&project_ids, window, cx);
                                        }))
                                })),
                        )
                })),
        )
}
