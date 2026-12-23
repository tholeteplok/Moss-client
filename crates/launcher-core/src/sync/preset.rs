use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::{LauncherError, Result};

pub const PRESET_STATE_FILE: &str = ".moss-preset-state.json";
pub const DEFAULT_PRESET_ID: &str = "vega6-default";
pub const DEFAULT_PRESETS_VERSION: u32 = 1;

const EMBEDDED_OPTIONS_TXT: &str = include_str!("../../../../presets/vega6-default/options.txt");
const EMBEDDED_SODIUM_JSON: &str =
    include_str!("../../../../presets/vega6-default/sodium-options.json");
const EMBEDDED_IMMEDIATELYFAST_JSON: &str =
    include_str!("../../../../presets/vega6-default/immediatelyfast.json");

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PresetState {
    pub preset_id: String,
    pub applied_version: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PresetReport {
    pub written: Vec<String>,
    pub skipped_existing: Vec<String>,
}

/// Menuliskan preset awal `vega6-default` ke `versions/<ver>/` hanya ketika file target
/// belum ada (write-once), sehingga tuning manual pemain tidak pernah tertimpa.
pub fn apply_default_preset(
    version_dir: &Path,
    presets_version: u32,
    custom_preset_dir: Option<&Path>,
) -> Result<PresetReport> {
    let entries: Vec<(&str, String)> = match custom_preset_dir {
        Some(dir) => vec![
            (
                "options.txt",
                read_optional_preset_file(&dir.join("options.txt"), EMBEDDED_OPTIONS_TXT)?,
            ),
            (
                "config/sodium-options.json",
                read_optional_preset_file(
                    &dir.join("sodium-options.json"),
                    EMBEDDED_SODIUM_JSON,
                )?,
            ),
            (
                "config/immediatelyfast.json",
                read_optional_preset_file(
                    &dir.join("immediatelyfast.json"),
                    EMBEDDED_IMMEDIATELYFAST_JSON,
                )?,
            ),
        ],
        None => vec![
            ("options.txt", EMBEDDED_OPTIONS_TXT.to_string()),
            ("config/sodium-options.json", EMBEDDED_SODIUM_JSON.to_string()),
            (
                "config/immediatelyfast.json",
                EMBEDDED_IMMEDIATELYFAST_JSON.to_string(),
            ),
        ],
    };

    let mut report = PresetReport::default();

    for (rel, contents) in entries {
        let target = version_dir.join(rel);
        if target.exists() {
            report.skipped_existing.push(rel.to_string());
            continue;
        }
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(|source| LauncherError::Io {
                path: parent.display().to_string(),
                source,
            })?;
        }
        std::fs::write(&target, contents.as_bytes()).map_err(|source| LauncherError::Io {
            path: target.display().to_string(),
            source,
        })?;
        report.written.push(rel.to_string());
    }

    let state_path = version_dir.join(PRESET_STATE_FILE);
    let state = PresetState {
        preset_id: DEFAULT_PRESET_ID.to_string(),
        applied_version: presets_version.max(DEFAULT_PRESETS_VERSION),
    };
    let json = serde_json::to_string_pretty(&state).map_err(|source| LauncherError::Json {
        context: "serialize .moss-preset-state.json".to_string(),
        source,
    })?;
    std::fs::write(&state_path, json).map_err(|source| LauncherError::Io {
        path: state_path.display().to_string(),
        source,
    })?;

    Ok(report)
}

fn read_optional_preset_file(path: &Path, fallback: &str) -> Result<String> {
    if !path.exists() {
        return Ok(fallback.to_string());
    }
    std::fs::read_to_string(path).map_err(|source| LauncherError::Io {
        path: path.display().to_string(),
        source,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_preset_once_and_never_overwrites_user_options() {
        let tmp = tempfile::tempdir().unwrap();
        let ver_dir = tmp.path().join("versions/26.3");
        std::fs::create_dir_all(&ver_dir).unwrap();

        let first = apply_default_preset(&ver_dir, 1, None).unwrap();
        assert_eq!(first.written.len(), 3);
        assert!(ver_dir.join("options.txt").is_file());
        assert!(ver_dir.join("config/sodium-options.json").is_file());
        assert!(ver_dir.join("config/immediatelyfast.json").is_file());
        assert!(ver_dir.join(PRESET_STATE_FILE).is_file());

        // Simulasi perubahan manual user
        std::fs::write(ver_dir.join("options.txt"), "renderDistance:14\n").unwrap();

        let second = apply_default_preset(&ver_dir, 2, None).unwrap();
        assert!(second.written.is_empty());
        assert_eq!(second.skipped_existing.len(), 3);
        let preserved = std::fs::read_to_string(ver_dir.join("options.txt")).unwrap();
        assert_eq!(preserved, "renderDistance:14\n");
    }
}
