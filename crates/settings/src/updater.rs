use serde::{Deserialize, Serialize};

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const DEFAULT_UPDATE_URL: &str =
    "https://github.com/Harrys-HQ/CMDGui/releases/latest/download/latest.json";

/// Fetches a remote `latest.json` manifest using PowerShell (`Invoke-WebRequest`) and evaluates it.
pub fn check_for_updates(url: &str) -> Result<UpdateStatus, String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let script = format!(
            "[Console]::OutputEncoding = [System.Text.Encoding]::UTF8; \
             $r = Invoke-WebRequest -UseBasicParsing -TimeoutSec 8 -Uri '{}'; \
             [System.Text.Encoding]::UTF8.GetString($r.RawContentStream.ToArray())",
            url.replace('\'', "''")
        );
        let output = std::process::Command::new("powershell")
            .args(["-NoProfile", "-Command", &script])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|err| format!("Failed to check updates: {err}"))?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
            return Err(if stderr.is_empty() {
                "Update check failed".to_string()
            } else {
                stderr
            });
        }
        let body = String::from_utf8_lossy(&output.stdout);
        evaluate_manifest_json(&body, APP_VERSION)
    }
    #[cfg(not(windows))]
    {
        let _ = url;
        Err("Update check is only supported on Windows".to_string())
    }
}

/// Release manifest compatible with `dist/latest.json`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateManifest {
    version: String,
    #[serde(default)]
    notes: String,
    #[serde(default)]
    pub_date: String,
    #[serde(default)]
    download_url: String,
    #[serde(default)]
    sha256: String,
}

impl UpdateManifest {
    pub fn version(&self) -> &str {
        &self.version
    }

    pub fn notes(&self) -> &str {
        &self.notes
    }

    pub fn pub_date(&self) -> &str {
        &self.pub_date
    }

    pub fn download_url(&self) -> &str {
        &self.download_url
    }

    pub fn sha256(&self) -> &str {
        &self.sha256
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UpdateStatus {
    UpToDate,
    UpdateAvailable(UpdateManifest),
}

fn parse_semver_triplet(raw: &str) -> Option<(u64, u64, u64)> {
    let trimmed = raw.trim().trim_start_matches('v');
    let core = trimmed.split('-').next().unwrap_or(trimmed);
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next()?.parse::<u64>().ok()?;
    let patch = parts.next()?.parse::<u64>().ok()?;
    Some((major, minor, patch))
}

/// Returns `true` if `candidate` is strictly newer than `current` (semver `major.minor.patch`).
pub fn is_newer_version(candidate: &str, current: &str) -> bool {
    match (parse_semver_triplet(candidate), parse_semver_triplet(current)) {
        (Some(cand), Some(curr)) => cand > curr,
        _ => false,
    }
}

/// Parses a `latest.json` manifest and compares its version against `current_version`.
pub fn evaluate_manifest_json(json: &str, current_version: &str) -> Result<UpdateStatus, String> {
    let clean = json.trim_start_matches('\u{feff}').trim();
    let manifest: UpdateManifest =
        serde_json::from_str(clean).map_err(|err| format!("Invalid update manifest: {err}"))?;

    if is_newer_version(manifest.version(), current_version) {
        Ok(UpdateStatus::UpdateAvailable(manifest))
    } else {
        Ok(UpdateStatus::UpToDate)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_comparison_handles_leading_v_and_numeric_order() {
        assert!(is_newer_version("0.2.0", "0.1.0"));
        assert!(is_newer_version("v0.1.10", "0.1.2"));
        assert!(!is_newer_version("0.1.0", "0.1.0"));
        assert!(!is_newer_version("0.1.0", "0.2.0"));
    }

    #[test]
    fn evaluate_manifest_detects_update_and_up_to_date() {
        let json = r#"{
            "version": "0.2.0",
            "notes": "Slice 5 release",
            "pub_date": "2026-12-23T00:00:00Z",
            "download_url": "https://example.com/CMDGui-GPUI_0.2.0_x64-setup.exe",
            "sha256": "abc123"
        }"#;

        match evaluate_manifest_json(json, "0.1.0").expect("parse") {
            UpdateStatus::UpdateAvailable(m) => assert_eq!(m.version(), "0.2.0"),
            UpdateStatus::UpToDate => panic!("expected UpdateAvailable"),
        }

        assert_eq!(
            evaluate_manifest_json(json, "0.2.0").expect("parse"),
            UpdateStatus::UpToDate
        );
    }

    #[test]
    fn legacy_tauri_manifest_is_up_to_date_for_v3() {
        let legacy_json = r#"{
            "version": "2.6.2",
            "notes": "Legacy Tauri release",
            "pub_date": "2026-12-20T00:00:00Z",
            "platforms": {
                "windows-x86_64": {
                    "signature": "sig",
                    "url": "https://example.com/setup.exe"
                }
            }
        }"#;

        assert_eq!(
            evaluate_manifest_json(legacy_json, APP_VERSION).expect("parse legacy manifest"),
            UpdateStatus::UpToDate
        );
    }

    #[test]
    fn evaluate_manifest_handles_utf8_bom() {
        let bom_json = "\u{feff}{\"version\":\"3.0.0\",\"notes\":\"CmdGUI v3.0.0\"}";
        assert_eq!(
            evaluate_manifest_json(bom_json, "3.0.0").expect("parse BOM manifest"),
            UpdateStatus::UpToDate
        );
    }
}
