use cmdgui_shared::ThemePreference;
use gpui_kit::component::{Theme, ThemeMode};
use gpui_kit::{App, Hsla, rgb};

fn hex(code: u32) -> Hsla {
    rgb(code).into()
}

/// Applies one of the 6 CMDGui theme presets onto `gpui-kit`'s global `Theme`
/// with clear tonal separation between canvas, sidebar, elevated cards, and rim borders.
pub fn apply_theme_preset(pref: ThemePreference, cx: &mut App) {
    let mode = if pref.is_dark() {
        ThemeMode::Dark
    } else {
        ThemeMode::Light
    };
    Theme::change(mode, None, cx);

    Theme::update(cx, |theme| {
        theme.font_family = "Segoe UI".into();
        theme.font_size = gpui_kit::px(16.);
        theme.mono_font_family = "Consolas".into();
        theme.mono_font_size = gpui_kit::px(13.);
        theme.radius = gpui_kit::px(8.);
        theme.success = hex(0x10b981);
        theme.warning = hex(0xf59e0b);
        theme.danger = hex(0xf43f5e);

        match pref {
            ThemePreference::Dark => {
                theme.background = hex(0x12141e);
                theme.sidebar = hex(0x191c2a);
                theme.secondary = hex(0x23273a);
                theme.muted = hex(0x2a2f46);
                theme.border = hex(0x2e344b);
                theme.sidebar_border = hex(0x2e344b);
                theme.foreground = hex(0xf8fafc);
                theme.sidebar_foreground = hex(0xe2e8f0);
                theme.muted_foreground = hex(0x94a3b8);
                theme.primary = hex(0x6366f1);
                theme.primary_hover = hex(0x818cf8);
                theme.primary_foreground = hex(0xffffff);
                theme.accent = hex(0x23273a);
            }
            ThemePreference::Light => {
                theme.background = hex(0xf1f5f9);
                theme.sidebar = hex(0xe8eef5);
                theme.secondary = hex(0xffffff);
                theme.muted = hex(0xdce4ee);
                theme.border = hex(0xcbd5e1);
                theme.sidebar_border = hex(0xcbd5e1);
                theme.foreground = hex(0x0f172a);
                theme.sidebar_foreground = hex(0x334155);
                theme.muted_foreground = hex(0x64748b);
                theme.primary = hex(0x2563eb);
                theme.primary_hover = hex(0x1d4ed8);
                theme.primary_foreground = hex(0xffffff);
                theme.accent = hex(0xdce4ee);
            }
            ThemePreference::Amoled => {
                theme.background = hex(0x000000);
                theme.sidebar = hex(0x09090c);
                theme.secondary = hex(0x121218);
                theme.muted = hex(0x1b1b22);
                theme.border = hex(0x27272f);
                theme.sidebar_border = hex(0x27272f);
                theme.foreground = hex(0xf4f4f5);
                theme.sidebar_foreground = hex(0xd4d4d8);
                theme.muted_foreground = hex(0x9494a3);
                theme.primary = hex(0x38bdf8);
                theme.primary_hover = hex(0x7dd3fc);
                theme.primary_foreground = hex(0x09090b);
                theme.accent = hex(0x1b1b22);
            }
            ThemePreference::Nord => {
                theme.background = hex(0x242933);
                theme.sidebar = hex(0x2e3440);
                theme.secondary = hex(0x3b4252);
                theme.muted = hex(0x434c5e);
                theme.border = hex(0x4c566a);
                theme.sidebar_border = hex(0x4c566a);
                theme.foreground = hex(0xeceff4);
                theme.sidebar_foreground = hex(0xd8dee9);
                theme.muted_foreground = hex(0x9aa5ce);
                theme.primary = hex(0x88c0d0);
                theme.primary_hover = hex(0x8fbcbb);
                theme.primary_foreground = hex(0x242933);
                theme.accent = hex(0x434c5e);
            }
            ThemePreference::TokyoNight => {
                theme.background = hex(0x13141c);
                theme.sidebar = hex(0x1a1b26);
                theme.secondary = hex(0x222436);
                theme.muted = hex(0x292e42);
                theme.border = hex(0x343a55);
                theme.sidebar_border = hex(0x343a55);
                theme.foreground = hex(0xc0caf5);
                theme.sidebar_foreground = hex(0xa9b1d6);
                theme.muted_foreground = hex(0x7aa2f7);
                theme.primary = hex(0x7aa2f7);
                theme.primary_hover = hex(0x89b4fa);
                theme.primary_foreground = hex(0x13141c);
                theme.accent = hex(0x292e42);
            }
            ThemePreference::Cyberpunk => {
                theme.background = hex(0x08040f);
                theme.sidebar = hex(0x120920);
                theme.secondary = hex(0x1b0e30);
                theme.muted = hex(0x251442);
                theme.border = hex(0x3b2166);
                theme.sidebar_border = hex(0x3b2166);
                theme.foreground = hex(0xf8fafc);
                theme.sidebar_foreground = hex(0xe2e8f0);
                theme.muted_foreground = hex(0xc084fc);
                theme.primary = hex(0xf43f5e);
                theme.primary_hover = hex(0xfb7185);
                theme.primary_foreground = hex(0xffffff);
                theme.accent = hex(0x251442);
            }
        }
    });
}

/// Applies the user's interface font size (rem base) across GPUI Kit components.
pub fn apply_ui_font_size(size_px: u16, cx: &mut App) {
    let clamped = size_px.clamp(12, 22) as f32;
    Theme::update(cx, |theme| {
        theme.font_size = gpui_kit::px(clamped);
    });
}
