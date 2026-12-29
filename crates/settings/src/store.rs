use cmdgui_shared::AppConfig;
use std::fs;
use std::path::{Path, PathBuf};

/// Returns the default per-user configuration file path (`config.json`).
pub fn default_config_path() -> PathBuf {
    let app_dir = if cfg!(debug_assertions) {
        "CMDGui-GPUI-Dev"
    } else {
        "CMDGui-GPUI"
    };

    let base = if let Ok(appdata) = std::env::var("APPDATA") {
        PathBuf::from(appdata).join(app_dir)
    } else if let Ok(home) = std::env::var("HOME") {
        PathBuf::from(home).join(".config").join(app_dir)
    } else {
        PathBuf::from(app_dir)
    };

    base.join("config.json")
}

/// Persists and loads `AppConfig` as JSON on disk.
#[derive(Clone, Debug)]
pub struct ConfigStore {
    path: PathBuf,
}

impl ConfigStore {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    pub fn default_location() -> Self {
        Self::new(default_config_path())
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn load_or_default(&self) -> AppConfig {
        let Ok(content) = fs::read_to_string(&self.path) else {
            return AppConfig::default();
        };
        serde_json::from_str(&content).unwrap_or_default()
    }

    pub fn save(&self, config: &AppConfig) -> Result<(), String> {
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)
                .map_err(|err| format!("Failed to create config dir: {err}"))?;
        }

        let json = serde_json::to_string_pretty(config)
            .map_err(|err| format!("Failed to serialize config: {err}"))?;

        let tmp_path = self.path.with_extension("json.tmp");
        fs::write(&tmp_path, &json)
            .map_err(|err| format!("Failed to write temp config: {err}"))?;

        if fs::rename(&tmp_path, &self.path).is_err() {
            let _ = fs::remove_file(&tmp_path);
            fs::write(&self.path, json)
                .map_err(|err| format!("Failed to write config: {err}"))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cmdgui_shared::{AppSettings, Project, ProjectId, ShellKind, ThemePreference};

    #[test]
    fn missing_file_returns_default_config() {
        let dir = tempfile::tempdir().expect("tempdir");
        let store = ConfigStore::new(dir.path().join("missing.json"));
        assert_eq!(store.load_or_default(), AppConfig::default());
    }

    #[test]
    fn corrupt_json_returns_default_config() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("corrupt.json");
        fs::write(&path, "{not valid json").expect("write");
        let store = ConfigStore::new(path);
        assert_eq!(store.load_or_default(), AppConfig::default());
    }

    #[test]
    fn save_and_load_round_trip() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("nested").join("config.json");
        let store = ConfigStore::new(path);

        let settings = AppSettings::default()
            .with_theme(ThemePreference::Light)
            .with_default_shell(ShellKind::Bash)
            .with_font_size(16);
        let project = Project::new("p1", "Demo", r"C:\Demo").with_default_shell(ShellKind::Bash);
        let config = AppConfig::new(settings, vec![project], Some(ProjectId::new("p1")));

        store.save(&config).expect("save config");
        let loaded = store.load_or_default();
        assert_eq!(loaded, config);
    }
}
