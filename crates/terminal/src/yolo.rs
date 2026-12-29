use std::time::{Duration, Instant};

const YES_NO_SUFFIXES: &[&str] = &[
    "(y/n)",
    "(y/n)?",
    "(y/n):",
    "[y/n]",
    "[y/n]?",
    "[y/n]:",
    "(y/n/a)",
    "(y/n/a)?",
    "[y/n/a]",
    "[y/n/a]?",
];

const CONTINUE_SUFFIXES: &[&str] = &[
    "press enter to continue",
    "press enter to continue...",
    "press any key to continue",
    "press any key to continue...",
];

/// Returns an automatic confirmation response when YOLO mode sees a standard interactive prompt
/// at the end of the active cursor line.
pub fn match_auto_response(line: &str) -> Option<&'static [u8]> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    if YES_NO_SUFFIXES.iter().any(|suffix| lower.ends_with(suffix)) {
        return Some(b"y\r");
    }
    if CONTINUE_SUFFIXES
        .iter()
        .any(|suffix| lower.ends_with(suffix))
    {
        return Some(b"\r");
    }
    None
}

/// Stateful YOLO auto-responder that prevents duplicate replies on TUI redraws and skips
/// full-screen alternate-screen applications (e.g. `agy`, `claude`, `codex`, `vim`).
#[derive(Debug)]
pub struct YoloResponder {
    last_prompt: Option<(u16, String)>,
    last_sent_at: Option<Instant>,
    cooldown: Duration,
}

impl Default for YoloResponder {
    fn default() -> Self {
        Self::new(Duration::from_millis(1500))
    }
}

impl YoloResponder {
    pub fn new(cooldown: Duration) -> Self {
        Self {
            last_prompt: None,
            last_sent_at: None,
            cooldown,
        }
    }

    /// Evaluates the current cursor row text after `vt100` processing.
    pub fn evaluate(
        &mut self,
        cursor_row: u16,
        cursor_line: &str,
        alternate_screen: bool,
    ) -> Option<&'static [u8]> {
        if alternate_screen {
            return None;
        }
        let trimmed = cursor_line.trim();
        if trimmed.is_empty() {
            return None;
        }
        if self
            .last_prompt
            .as_ref()
            .is_some_and(|(row, text)| *row == cursor_row && text == trimmed)
        {
            return None;
        }
        if let Some(sent_at) = self.last_sent_at
            && sent_at.elapsed() < self.cooldown
        {
            return None;
        }

        let response = match_auto_response(trimmed)?;
        self.last_prompt = Some((cursor_row, trimmed.to_string()));
        self.last_sent_at = Some(Instant::now());
        Some(response)
    }

    /// Clears deduplication state when the user types or restarts the session.
    pub fn reset(&mut self) {
        self.last_prompt = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_standard_prompts_and_ignores_prose() {
        assert_eq!(
            match_auto_response("Ok to proceed? (y/n) "),
            Some(b"y\r".as_slice())
        );
        assert_eq!(
            match_auto_response("Delete files? [Y/n]:"),
            Some(b"y\r".as_slice())
        );
        assert_eq!(
            match_auto_response("Press Enter to continue..."),
            Some(b"\r".as_slice())
        );
        assert_eq!(match_auto_response("Compiling cmdgui-app v0.1.0"), None);
        // Prose containing (y/n) in the middle must not trigger YOLO
        assert_eq!(
            match_auto_response("1. When (y/n) appears in markdown, do not reply."),
            None
        );
    }

    #[test]
    fn responder_deduplicates_redraws_and_skips_alternate_screen() {
        let mut responder = YoloResponder::new(Duration::from_millis(0));
        assert_eq!(
            responder.evaluate(12, "Proceed? (y/n)", false),
            Some(b"y\r".as_slice())
        );
        // Same row + prompt on redraw must not fire again
        assert_eq!(responder.evaluate(12, "Proceed? (y/n)", false), None);
        // Alternate screen TUIs must never receive injected y\r
        assert_eq!(responder.evaluate(13, "Proceed? (y/n)", true), None);
        // Reset allows a subsequent prompt on the same row
        responder.reset();
        assert_eq!(
            responder.evaluate(12, "Proceed? (y/n)", false),
            Some(b"y\r".as_slice())
        );
    }
}
