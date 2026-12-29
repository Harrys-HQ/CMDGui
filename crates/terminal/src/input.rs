use gpui_kit::Keystroke;

/// Active terminal input modes queried from the `vt100` screen state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TerminalInputMode {
    pub application_cursor: bool,
}

/// Translates a GPUI `Keystroke` into ANSI/VT bytes suitable for a PTY using default modes.
pub fn keystroke_to_bytes(keystroke: &Keystroke) -> Option<Vec<u8>> {
    keystroke_to_bytes_with_mode(keystroke, TerminalInputMode::default())
}

/// Translates a GPUI `Keystroke` into ANSI/VT bytes respecting `TerminalInputMode` (e.g. DECCKM).
pub fn keystroke_to_bytes_with_mode(
    keystroke: &Keystroke,
    mode: TerminalInputMode,
) -> Option<Vec<u8>> {
    let key = keystroke.key.as_str();
    let mods = keystroke.modifiers;

    // Multi-line prompt newline (Claude Code, Codex, Agy, PowerShell, Bash)
    if key == "enter" && (mods.shift || mods.alt) && !mods.control && !mods.platform {
        return Some(b"\x1b\r".to_vec());
    }

    // Shift+Tab -> Reverse Tab (CSI Z) for mode cycling in AI CLIs
    if key == "tab" && mods.shift && !mods.control && !mods.alt && !mods.platform {
        return Some(b"\x1b[Z".to_vec());
    }

    // Cursor / Home / End with optional xterm modifiers or DECCKM application cursor mode
    if let Some(final_byte) = match key {
        "up" => Some(b'A'),
        "down" => Some(b'B'),
        "right" => Some(b'C'),
        "left" => Some(b'D'),
        "home" => Some(b'H'),
        "end" => Some(b'F'),
        _ => None,
    } {
        let mod_bits = (mods.shift as u8) + ((mods.alt as u8) << 1) + ((mods.control as u8) << 2);
        if mod_bits != 0 {
            let code = 1 + mod_bits;
            return Some(format!("\x1b[1;{code}{}", final_byte as char).into_bytes());
        }
        let prefix = if mode.application_cursor { b'O' } else { b'[' };
        return Some(vec![0x1b, prefix, final_byte]);
    }

    // Special navigation, editing, and function keys
    let special: Option<&[u8]> = match key {
        "enter" => Some(b"\r"),
        "backspace" => Some(b"\x7f"),
        "tab" if !mods.control => Some(b"\t"),
        "escape" => Some(b"\x1b"),
        "insert" => Some(b"\x1b[2~"),
        "delete" => Some(b"\x1b[3~"),
        "pageup" => Some(b"\x1b[5~"),
        "pagedown" => Some(b"\x1b[6~"),
        "f1" => Some(b"\x1bOP"),
        "f2" => Some(b"\x1bOQ"),
        "f3" => Some(b"\x1bOR"),
        "f4" => Some(b"\x1bOS"),
        "f5" => Some(b"\x1b[15~"),
        "f6" => Some(b"\x1b[17~"),
        "f7" => Some(b"\x1b[18~"),
        "f8" => Some(b"\x1b[19~"),
        "f9" => Some(b"\x1b[20~"),
        "f10" => Some(b"\x1b[21~"),
        "f11" => Some(b"\x1b[23~"),
        "f12" => Some(b"\x1b[24~"),
        _ => None,
    };

    if let Some(seq) = special {
        return Some(seq.to_vec());
    }

    // Ctrl+<a-z> -> 0x01..=0x1a (leave Ctrl+Shift+<letter> for workspace hotkeys)
    if mods.control && !mods.shift && !mods.alt && !mods.platform {
        let mut chars = key.chars();
        if let (Some(ch), None) = (chars.next(), chars.next()) {
            let lower = ch.to_ascii_lowercase();
            if lower.is_ascii_lowercase() {
                return Some(vec![(lower as u8) - b'a' + 1]);
            }
        }
    }

    // Alt+<char> -> ESC prefix
    if mods.alt && !mods.control {
        let text = keystroke
            .key_char
            .as_deref()
            .filter(|s| !s.is_empty())
            .or_else(|| {
                let mut chars = key.chars();
                match (chars.next(), chars.next()) {
                    (Some(_), None) => Some(key),
                    _ => None,
                }
            });

        if let Some(s) = text {
            let mut out = Vec::with_capacity(1 + s.len());
            out.push(0x1b);
            out.extend_from_slice(s.as_bytes());
            return Some(out);
        }
    }

    if mods.control {
        return None;
    }

    // Normal printable text
    if let Some(ch) = keystroke.key_char.as_deref()
        && !ch.is_empty()
    {
        return Some(ch.as_bytes().to_vec());
    }

    if key == "space" {
        return Some(b" ".to_vec());
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::Modifiers;

    fn stroke(key: &str, key_char: Option<&str>, modifiers: Modifiers) -> Keystroke {
        Keystroke {
            modifiers,
            key: key.to_string(),
            key_char: key_char.map(ToString::to_string),
        }
    }

    #[test]
    fn maps_special_keys_and_decckm() {
        let none = Modifiers::default();
        assert_eq!(keystroke_to_bytes(&stroke("enter", None, none)), Some(b"\r".to_vec()));
        assert_eq!(
            keystroke_to_bytes(&stroke("backspace", None, none)),
            Some(b"\x7f".to_vec())
        );
        assert_eq!(keystroke_to_bytes(&stroke("up", None, none)), Some(b"\x1b[A".to_vec()));
        assert_eq!(
            keystroke_to_bytes(&stroke("delete", None, none)),
            Some(b"\x1b[3~".to_vec())
        );
        assert_eq!(keystroke_to_bytes(&stroke("f5", None, none)), Some(b"\x1b[15~".to_vec()));

        let app_mode = TerminalInputMode {
            application_cursor: true,
        };
        assert_eq!(
            keystroke_to_bytes_with_mode(&stroke("up", None, none), app_mode),
            Some(b"\x1bOA".to_vec())
        );
        assert_eq!(
            keystroke_to_bytes_with_mode(&stroke("home", None, none), app_mode),
            Some(b"\x1bOH".to_vec())
        );
    }

    #[test]
    fn maps_shift_enter_shift_tab_and_modified_arrows() {
        let shift = Modifiers {
            shift: true,
            ..Default::default()
        };
        let ctrl = Modifiers {
            control: true,
            ..Default::default()
        };
        assert_eq!(
            keystroke_to_bytes(&stroke("enter", None, shift)),
            Some(b"\x1b\r".to_vec())
        );
        assert_eq!(
            keystroke_to_bytes(&stroke("tab", None, shift)),
            Some(b"\x1b[Z".to_vec())
        );
        assert_eq!(
            keystroke_to_bytes(&stroke("right", None, ctrl)),
            Some(b"\x1b[1;5C".to_vec())
        );
    }

    #[test]
    fn maps_ctrl_shortcuts() {
        let ctrl = Modifiers {
            control: true,
            ..Default::default()
        };
        assert_eq!(keystroke_to_bytes(&stroke("c", None, ctrl)), Some(vec![0x03]));
        assert_eq!(keystroke_to_bytes(&stroke("l", None, ctrl)), Some(vec![0x0c]));
    }

    #[test]
    fn maps_alt_and_printable_chars() {
        let alt = Modifiers {
            alt: true,
            ..Default::default()
        };
        assert_eq!(
            keystroke_to_bytes(&stroke("f", Some("f"), alt)),
            Some(b"\x1bf".to_vec())
        );

        let none = Modifiers::default();
        assert_eq!(
            keystroke_to_bytes(&stroke("a", Some("a"), none)),
            Some(b"a".to_vec())
        );
    }

    #[test]
    fn leaves_workspace_hotkeys_unconsumed() {
        let ctrl = Modifiers {
            control: true,
            ..Default::default()
        };
        let ctrl_shift = Modifiers {
            control: true,
            shift: true,
            ..Default::default()
        };
        assert_eq!(keystroke_to_bytes(&stroke("p", None, ctrl_shift)), None);
        assert_eq!(keystroke_to_bytes(&stroke("tab", None, ctrl)), None);
        assert_eq!(keystroke_to_bytes(&stroke(",", Some(","), ctrl)), None);
        assert_eq!(keystroke_to_bytes(&stroke("1", Some("1"), ctrl)), None);
    }
}
