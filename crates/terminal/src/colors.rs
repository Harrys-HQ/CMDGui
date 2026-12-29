use cmdgui_shared::TerminalColorScheme;
use gpui_kit::{Hsla, rgb};

/// Resolved terminal palette (optional override bg/fg + 16 ANSI colors).
#[derive(Clone, Debug)]
pub struct TerminalPalette {
    pub bg: Option<Hsla>,
    pub fg: Option<Hsla>,
    pub ansi_16: [u32; 16],
}

const DEFAULT_ANSI_16: [u32; 16] = [
    0x1e1e2e, 0xf38ba8, 0xa6e3a1, 0xf9e2af, 0x89b4fa, 0xcba6f7, 0x94e2d5, 0xcdd6f4,
    0x585b70, 0xf38ba8, 0xa6e3a1, 0xf9e2af, 0x89b4fa, 0xcba6f7, 0x94e2d5, 0xffffff,
];

const DRACULA_ANSI_16: [u32; 16] = [
    0x21222c, 0xff5555, 0x50fa7b, 0xf1fa8c, 0xbd93f9, 0xff79c6, 0x8be9fd, 0xf8f8f2,
    0x6272a4, 0xff6e6e, 0x69ff94, 0xffffa5, 0xd6acff, 0xff92df, 0xa4ffff, 0xffffff,
];

const ONE_DARK_ANSI_16: [u32; 16] = [
    0x282c34, 0xe06c75, 0x98c379, 0xe5c07b, 0x61afef, 0xc678dd, 0x56b6c2, 0xabb2bf,
    0x5c6370, 0xe06c75, 0x98c379, 0xe5c07b, 0x61afef, 0xc678dd, 0x56b6c2, 0xffffff,
];

const SOLARIZED_ANSI_16: [u32; 16] = [
    0x073642, 0xdc322f, 0x859900, 0xb58900, 0x268bd2, 0xd33682, 0x2aa198, 0xeee8d5,
    0x002b36, 0xcb4b16, 0x586e75, 0x657b83, 0x839496, 0x6c71c4, 0x93a1a1, 0xfdf6e3,
];

const GRUVBOX_ANSI_16: [u32; 16] = [
    0x282828, 0xcc241d, 0x98971a, 0xd79921, 0x458588, 0xb16286, 0x689d6a, 0xa89984,
    0x928374, 0xfb4934, 0xb8bb26, 0xfabd2f, 0x83a598, 0xd3869b, 0x8ec07c, 0xebdbb2,
];

pub fn palette_for_scheme(scheme: TerminalColorScheme) -> TerminalPalette {
    match scheme {
        TerminalColorScheme::Default => TerminalPalette {
            bg: None,
            fg: None,
            ansi_16: DEFAULT_ANSI_16,
        },
        TerminalColorScheme::Dracula => TerminalPalette {
            bg: Some(rgb(0x282a36).into()),
            fg: Some(rgb(0xf8f8f2).into()),
            ansi_16: DRACULA_ANSI_16,
        },
        TerminalColorScheme::Catppuccin => TerminalPalette {
            bg: Some(rgb(0x1e1e2e).into()),
            fg: Some(rgb(0xcdd6f4).into()),
            ansi_16: DEFAULT_ANSI_16,
        },
        TerminalColorScheme::OneDark => TerminalPalette {
            bg: Some(rgb(0x282c34).into()),
            fg: Some(rgb(0xabb2bf).into()),
            ansi_16: ONE_DARK_ANSI_16,
        },
        TerminalColorScheme::Solarized => TerminalPalette {
            bg: Some(rgb(0x002b36).into()),
            fg: Some(rgb(0x839496).into()),
            ansi_16: SOLARIZED_ANSI_16,
        },
        TerminalColorScheme::Gruvbox => TerminalPalette {
            bg: Some(rgb(0x282828).into()),
            fg: Some(rgb(0xebdbb2).into()),
            ansi_16: GRUVBOX_ANSI_16,
        },
    }
}

/// Maps a `vt100::Color` to an optional `Hsla` color (`None` means use terminal default).
pub fn vt_color_to_hsla(color: vt100::Color, ansi_16: &[u32; 16]) -> Option<Hsla> {
    match color {
        vt100::Color::Default => None,
        vt100::Color::Idx(idx) => Some(indexed_color(idx, ansi_16)),
        vt100::Color::Rgb(r, g, b) => Some(rgb_to_hsla(r, g, b)),
    }
}

fn rgb_to_hsla(r: u8, g: u8, b: u8) -> Hsla {
    let hex = ((r as u32) << 16) | ((g as u32) << 8) | (b as u32);
    rgb(hex).into()
}

fn indexed_color(idx: u8, ansi_16: &[u32; 16]) -> Hsla {
    if (idx as usize) < ansi_16.len() {
        return rgb(ansi_16[idx as usize]).into();
    }

    if idx < 232 {
        let cube = idx - 16;
        let r = cube / 36;
        let g = (cube % 36) / 6;
        let b = cube % 6;
        let to_u8 = |v: u8| if v == 0 { 0 } else { 55 + v * 40 };
        return rgb_to_hsla(to_u8(r), to_u8(g), to_u8(b));
    }

    let gray = 8 + (idx - 232) * 10;
    rgb_to_hsla(gray, gray, gray)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_color_returns_none() {
        let palette = palette_for_scheme(TerminalColorScheme::Default);
        assert!(vt_color_to_hsla(vt100::Color::Default, &palette.ansi_16).is_none());
    }

    #[test]
    fn ansi_256_and_rgb_map_to_some() {
        let palette = palette_for_scheme(TerminalColorScheme::Dracula);
        assert!(palette.bg.is_some());
        assert!(vt_color_to_hsla(vt100::Color::Idx(1), &palette.ansi_16).is_some());
        assert!(vt_color_to_hsla(vt100::Color::Idx(196), &palette.ansi_16).is_some());
        assert!(vt_color_to_hsla(vt100::Color::Idx(244), &palette.ansi_16).is_some());
        assert!(vt_color_to_hsla(vt100::Color::Rgb(12, 34, 56), &palette.ansi_16).is_some());
    }
}
