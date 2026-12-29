use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::base::StyledExt as _;
use gpui_kit::component::{
    ActiveTheme as _, Icon, Sizable as _,
    button::{Button, ButtonVariants as _},
    h_flex,
};
use gpui_kit::{
    Context, InteractiveElement as _, IntoElement, MouseButton, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, WindowControlArea, div, linear_color_stop,
    linear_gradient, px,
};

use crate::workspace_view::WorkspaceView;

fn toggle_maximize_window(window: &mut gpui_kit::Window) {
    if window.is_fullscreen() {
        window.toggle_fullscreen();
        return;
    }
    #[cfg(windows)]
    if window.is_maximized() {
        const SW_RESTORE: i32 = 9;
        unsafe extern "system" {
            fn GetForegroundWindow() -> isize;
            fn ShowWindowAsync(hwnd: isize, n_cmd_show: i32) -> i32;
        }
        unsafe {
            let hwnd = GetForegroundWindow();
            if hwnd != 0 {
                ShowWindowAsync(hwnd, SW_RESTORE);
                return;
            }
        }
    }
    window.zoom_window();
}

pub(crate) fn render_title_bar(
    theme_label: &'static str,
    is_maximized: bool,
    cx: &mut Context<WorkspaceView>,
) -> impl IntoElement {
    let theme = cx.theme();
    let sidebar_bg = theme.sidebar;
    let secondary_bg = theme.secondary;
    let muted_bg = theme.muted;
    let border = theme.border;
    let fg = theme.foreground;
    let muted_fg = theme.muted_foreground;
    let primary = theme.primary;
    let primary_hover = theme.primary_hover;
    let primary_fg = theme.primary_foreground;
    let danger = theme.danger;

    h_flex()
        .id("arc-titlebar")
        .h(px(40.))
        .w_full()
        .flex_shrink_0()
        .px_2p5()
        .items_center()
        .gap_2()
        .rounded_xl()
        .bg(sidebar_bg)
        .border_1()
        .border_color(border)
        .shadow_sm()
        .child(
            h_flex()
                .id("titlebar-brand-drag")
                .h_full()
                .gap_2()
                .items_center()
                .window_control_area(WindowControlArea::Drag)
                .on_mouse_down(MouseButton::Left, |event, window, _| {
                    if event.click_count == 2 {
                        toggle_maximize_window(window);
                    }
                })
                .child(
                    h_flex()
                        .w(px(26.))
                        .h(px(26.))
                        .justify_center()
                        .items_center()
                        .rounded_lg()
                        .bg(linear_gradient(
                            135.,
                            linear_color_stop(primary, 0.),
                            linear_color_stop(primary_hover, 1.),
                        ))
                        .shadow_sm()
                        .child(
                            Icon::new(LucideIcon::SquareTerminal)
                                .xsmall()
                                .text_color(primary_fg),
                        ),
                )
                .child(
                    div()
                        .text_sm()
                        .font_semibold()
                        .text_color(fg)
                        .child("CMDGui"),
                ),
        )
        .child(
            div()
                .id("titlebar-drag-left")
                .flex_1()
                .h_full()
                .window_control_area(WindowControlArea::Drag)
                .on_mouse_down(MouseButton::Left, |event, window, _| {
                    if event.click_count == 2 {
                        toggle_maximize_window(window);
                    }
                }),
        )
        .child(
            h_flex()
                .id("titlebar-quick-switcher")
                .h(px(26.))
                .w(px(300.))
                .px_3()
                .gap_2()
                .justify_center()
                .items_center()
                .rounded_lg()
                .bg(secondary_bg)
                .border_1()
                .border_color(border)
                .cursor_pointer()
                .hover(move |el| el.bg(muted_bg).border_color(primary.opacity(0.6)))
                .on_click(cx.listener(|this, _, window, cx| {
                    this.open_palette(window, cx);
                }))
                .child(
                    Icon::new(LucideIcon::Search)
                        .xsmall()
                        .text_color(muted_fg),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(muted_fg)
                        .child("Jump to project or script (Ctrl+Shift+P)"),
                ),
        )
        .child(
            div()
                .id("titlebar-drag-right")
                .flex_1()
                .h_full()
                .window_control_area(WindowControlArea::Drag)
                .on_mouse_down(MouseButton::Left, |event, window, _| {
                    if event.click_count == 2 {
                        toggle_maximize_window(window);
                    }
                }),
        )
        .child(
            h_flex()
                .gap_1p5()
                .items_center()
                .flex_shrink_0()
                .child(
                    Button::new("titlebar-theme")
                        .xsmall()
                        .ghost()
                        .icon(LucideIcon::Palette)
                        .label(theme_label)
                        .tooltip("Cycle Theme Preset")
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.cycle_theme(cx);
                        })),
                )
                .child(div().w(px(1.)).h(px(16.)).bg(border))
                .child(
                    h_flex()
                        .gap_1()
                        .items_center()
                        .child(
                            h_flex()
                                .id("win-min")
                                .w(px(28.))
                                .h(px(28.))
                                .justify_center()
                                .items_center()
                                .rounded_lg()
                                .cursor_pointer()
                                .hover(move |el| el.bg(secondary_bg))
                                .on_mouse_down(MouseButton::Left, |_, window, cx| {
                                    window.prevent_default();
                                    cx.stop_propagation();
                                })
                                .on_click(|_, window, cx| {
                                    cx.stop_propagation();
                                    window.minimize_window();
                                })
                                .child(
                                    Icon::new(LucideIcon::Minus)
                                        .xsmall()
                                        .text_color(muted_fg),
                                ),
                        )
                        .child(
                            h_flex()
                                .id("win-max")
                                .w(px(28.))
                                .h(px(28.))
                                .justify_center()
                                .items_center()
                                .rounded_lg()
                                .cursor_pointer()
                                .hover(move |el| el.bg(secondary_bg))
                                .on_mouse_down(MouseButton::Left, |_, window, cx| {
                                    window.prevent_default();
                                    cx.stop_propagation();
                                })
                                .on_click(|_, window, cx| {
                                    cx.stop_propagation();
                                    toggle_maximize_window(window);
                                })
                                .child(
                                    Icon::new(if is_maximized {
                                        LucideIcon::Copy
                                    } else {
                                        LucideIcon::Square
                                    })
                                    .xsmall()
                                    .text_color(muted_fg),
                                ),
                        )
                        .child(
                            h_flex()
                                .id("win-close")
                                .group("win-close")
                                .w(px(28.))
                                .h(px(28.))
                                .justify_center()
                                .items_center()
                                .rounded_lg()
                                .cursor_pointer()
                                .text_color(muted_fg)
                                .hover(move |el| el.bg(danger).text_color(primary_fg))
                                .on_mouse_down(MouseButton::Left, |_, window, cx| {
                                    window.prevent_default();
                                    cx.stop_propagation();
                                })
                                .on_click(|_, window, cx| {
                                    cx.stop_propagation();
                                    window.remove_window();
                                })
                                .child(Icon::new(LucideIcon::Close).xsmall()),
                        ),
                ),
        )
}
