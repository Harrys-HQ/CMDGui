use cmdgui_shared::CliProfile;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// A CLI profile resolved against the host system `PATH`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DetectedCli {
    pub profile: CliProfile,
    pub resolved_path: Option<String>,
    pub available: bool,
}

/// Resolves a program name or path using `PATH` (and `PATHEXT` on Windows).
pub fn resolve_program_in_path(program: &str) -> Option<String> {
    let trimmed = program.trim();
    if trimmed.is_empty() {
        return None;
    }

    let candidate_path = Path::new(trimmed);
    if candidate_path.components().count() > 1 || candidate_path.is_absolute() {
        return candidate_path
            .is_file()
            .then(|| candidate_path.to_string_lossy().to_string());
    }

    let path_var = std::env::var_os("PATH")?;
    let extensions: Vec<String> = if cfg!(target_os = "windows") {
        let raw = std::env::var("PATHEXT")
            .unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD;.PS1".to_string());
        let mut exts: Vec<String> = raw
            .split(';')
            .map(|s| s.trim().to_ascii_lowercase())
            .filter(|s| !s.is_empty())
            .collect();
        if !exts.iter().any(|e| e == ".ps1") {
            exts.push(".ps1".to_string());
        }
        exts
    } else {
        Vec::new()
    };

    for dir in std::env::split_paths(&path_var) {
        if dir.as_os_str().is_empty() {
            continue;
        }
        let direct = dir.join(trimmed);
        if direct.is_file() {
            return Some(direct.to_string_lossy().to_string());
        }
        if cfg!(target_os = "windows") && candidate_path.extension().is_none() {
            for ext in &extensions {
                let with_ext: PathBuf = dir.join(format!("{trimmed}{ext}"));
                if with_ext.is_file() {
                    return Some(with_ext.to_string_lossy().to_string());
                }
            }
        }
    }

    None
}

/// Merges built-in presets with custom profiles (custom overrides built-in by `id`)
/// and checks availability in `PATH`.
pub fn detect_available_clis(custom_profiles: &[CliProfile]) -> Vec<DetectedCli> {
    let mut merged: Vec<CliProfile> = CliProfile::builtin_presets();
    let mut index_by_id: HashMap<String, usize> = merged
        .iter()
        .enumerate()
        .map(|(i, p)| (p.id.clone(), i))
        .collect();

    for custom in custom_profiles {
        if let Some(&idx) = index_by_id.get(&custom.id) {
            merged[idx] = custom.clone();
        } else {
            index_by_id.insert(custom.id.clone(), merged.len());
            merged.push(custom.clone());
        }
    }

    merged
        .into_iter()
        .map(|profile| {
            let resolved_path = resolve_program_in_path(&profile.program);
            let available = resolved_path.is_some();
            DetectedCli {
                profile,
                resolved_path,
                available,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_known_system_binary_and_rejects_missing() {
        #[cfg(windows)]
        let found = resolve_program_in_path("cmd");
        #[cfg(not(windows))]
        let found = resolve_program_in_path("sh");

        assert!(found.is_some());
        assert!(resolve_program_in_path("definitely_nonexistent_cli_xyz_123").is_none());
    }

    #[test]
    fn detect_available_clis_merges_and_overrides_custom_profiles() {
        let custom = vec![
            CliProfile::new("claude", "My Claude", "custom-claude"),
            CliProfile::new("mytool", "My Tool", "mytool"),
        ];
        let detected = detect_available_clis(&custom);
        let claude = detected.iter().find(|d| d.profile.id == "claude").unwrap();
        assert_eq!(claude.profile.name, "My Claude");
        assert_eq!(claude.profile.program, "custom-claude");
        assert!(detected.iter().any(|d| d.profile.id == "mytool"));
    }
}
