#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use cmdgui_settings::{ConfigStore, apply_theme_preset, apply_ui_font_size};
use cmdgui_workspace::{WorkspaceView, bind_workspace_keys};
use gpui_kit::component::TitleBar;
use gpui_kit::{
    AppContext as _, Bounds, TaskExt as _, WindowBounds, WindowOptions, point, px, size,
};

fn main() {
    let initial_config = ConfigStore::default_location().load_or_default();
    let initial_theme = initial_config.settings().theme();
    let initial_ui_font_size = initial_config.settings().ui_font_size();
    let initial_geometry = initial_config.window_geometry().cloned();

    gpui_kit::application()
        .with_assets(gpui_kit::assets::AllAssets)
        .run(move |cx| {
            gpui_kit::init(cx);
            bind_workspace_keys(cx);
            apply_theme_preset(initial_theme, cx);
            apply_ui_font_size(initial_ui_font_size, cx);

            let window_bounds = match initial_geometry {
                Some(g) if g.width >= 640.0 && g.height >= 420.0 => {
                    let bounds = Bounds::new(point(px(g.x), px(g.y)), size(px(g.width), px(g.height)));
                    if g.maximized {
                        WindowBounds::Maximized(bounds)
                    } else {
                        WindowBounds::Windowed(bounds)
                    }
                }
                _ => WindowBounds::Windowed(Bounds::centered(None, size(px(1280.), px(800.)), cx)),
            };
            let options = WindowOptions {
                window_bounds: Some(window_bounds),
                ..TitleBar::window_options()
            };

            gpui_kit::open_window(options, cx, |window, cx| {
                cx.new(|cx| WorkspaceView::new(window, cx))
            })
            .detach_and_log_err(cx);
        });
}
