use std::path::Path;

use launcher_platform::paths::MossPaths;
use serde::{Deserialize, Serialize};

/// Preferensi UI non-sensitif yang disimpan di `%APPDATA%\MossClient\ui-settings.json`.
/// TIDAK PERNAH menyimpan token autentikasi atau private key di file ini.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UiSettings {
    pub selected_version: String,
    pub msa_client_id: String,
    pub manifest_source: String,
    pub manifest_public_key: String,
    pub allow_system_java: bool,
    pub max_ram_override_mb: String,
    pub opt_in_iris: bool,
    pub opt_in_c2me: bool,
    pub enable_watchdog: bool,
    pub close_on_launch: bool,
    pub apply_preset: bool,
    pub disable_sodium_check: bool,
    pub compact_object_headers: bool,
}

impl Default for UiSettings {
    fn default() -> Self {
        Self {
            selected_version: "1.21.11".to_string(),
            msa_client_id: std::env::var("MOSS_MSA_CLIENT_ID").unwrap_or_default(),
            manifest_source: std::env::var("MOSS_MANIFEST_URL").unwrap_or_default(),
            manifest_public_key: std::env::var("MOSS_MANIFEST_PUBKEY").unwrap_or_default(),
            allow_system_java: true,
            max_ram_override_mb: String::new(),
            opt_in_iris: false,
            opt_in_c2me: false,
            enable_watchdog: true,
            close_on_launch: true,
            apply_preset: true,
            disable_sodium_check: false,
            compact_object_headers: false,
        }
    }
}

impl UiSettings {
    pub fn load(paths: &MossPaths) -> Self {
        let path = paths.root().join("ui-settings.json");
        let Ok(raw) = std::fs::read_to_string(&path) else {
            return Self::default();
        };
        serde_json::from_str(&raw).unwrap_or_default()
    }

    pub fn save(&self, paths: &MossPaths) -> Result<(), String> {
        let path = paths.root().join("ui-settings.json");
        save_to_path(self, &path)
    }

    pub fn parsed_ram_override(&self) -> Option<u64> {
        let trimmed = self.max_ram_override_mb.trim();
        if trimmed.is_empty() {
            return None;
        }
        trimmed.parse::<u64>().ok()
    }

    pub fn opt_in_mod_ids(&self) -> Vec<String> {
        let mut out = Vec::new();
        if self.opt_in_iris {
            out.push("iris".to_string());
        }
        if self.opt_in_c2me {
            out.push("c2me-fabric".to_string());
        }
        out
    }
}

fn save_to_path(settings: &UiSettings, path: &Path) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("gagal membuat folder config: {e}"))?;
    }
    let json = serde_json::to_string_pretty(settings)
        .map_err(|e| format!("gagal serialize ui-settings: {e}"))?;
    std::fs::write(path, json).map_err(|e| format!("gagal menyimpan ui-settings: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_opt_ins_and_ram_override() {
        let s = UiSettings {
            max_ram_override_mb: "4096".to_string(),
            opt_in_iris: true,
            opt_in_c2me: false,
            ..Default::default()
        };
        assert_eq!(s.parsed_ram_override(), Some(4096));
        assert_eq!(s.opt_in_mod_ids(), vec!["iris".to_string()]);
    }
}
