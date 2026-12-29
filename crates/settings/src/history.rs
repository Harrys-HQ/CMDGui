use cmdgui_shared::CommandHistoryEntry;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_HISTORY: usize = 200;

/// Persists terminal command history and bookmarks to `history.json`.
#[derive(Clone, Debug)]
pub struct HistoryStore {
    path: PathBuf,
}

impl HistoryStore {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    pub fn beside_config(config_path: &Path) -> Self {
        let path = config_path.with_file_name("history.json");
        Self { path }
    }

    pub fn load_or_default(&self) -> Vec<CommandHistoryEntry> {
        let Ok(content) = fs::read_to_string(&self.path) else {
            return Vec::new();
        };
        serde_json::from_str(&content).unwrap_or_default()
    }

    pub fn save(&self, entries: &[CommandHistoryEntry]) -> Result<(), String> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)
                .map_err(|err| format!("Failed to create history dir: {err}"))?;
        }
        let json = serde_json::to_string_pretty(entries)
            .map_err(|err| format!("Failed to serialize history: {err}"))?;
        fs::write(&self.path, json).map_err(|err| format!("Failed to write history: {err}"))
    }

    pub fn record_command(entries: &mut Vec<CommandHistoryEntry>, command: &str) {
        let trimmed = command.trim();
        if trimmed.is_empty() {
            return;
        }
        let was_bookmarked = entries
            .iter()
            .find(|e| e.command() == trimmed)
            .map(|e| e.bookmarked())
            .unwrap_or(false);
        entries.retain(|e| e.command() != trimmed);

        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let mut entry = CommandHistoryEntry::new(trimmed, now);
        if was_bookmarked {
            entry.toggle_bookmark();
        }
        entries.insert(0, entry);
        entries.truncate(MAX_HISTORY);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_dedupes_and_persists_history() {
        let dir = tempfile::tempdir().expect("tempdir");
        let store = HistoryStore::new(dir.path().join("history.json"));

        let mut list = Vec::new();
        HistoryStore::record_command(&mut list, "cargo test");
        HistoryStore::record_command(&mut list, "git status");
        list[1].toggle_bookmark();
        HistoryStore::record_command(&mut list, "cargo test");

        assert_eq!(list.len(), 2);
        assert_eq!(list[0].command(), "cargo test");
        assert!(list[0].bookmarked());

        store.save(&list).expect("save");
        assert_eq!(store.load_or_default(), list);
    }
}
