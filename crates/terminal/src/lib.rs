mod cli;
mod colors;
mod input;
mod painter;
mod pty;
mod search;
mod shell;
mod terminal_view;
mod yolo;

pub use cli::{DetectedCli, detect_available_clis, resolve_program_in_path};
pub use input::{TerminalInputMode, keystroke_to_bytes, keystroke_to_bytes_with_mode};
pub use search::{FileTarget, SearchMatch, extract_file_target_at, extract_url_at, find_matches};
pub use shell::{build_cli_command, resolve_shell_command};
pub use terminal_view::{TerminalActivity, TerminalView};
pub use yolo::{YoloResponder, match_auto_response};
