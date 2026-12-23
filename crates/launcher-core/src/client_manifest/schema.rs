use serde::{Deserialize, Serialize};

pub const SIGNATURE_FIELD: &str = "signature_ed25519";

/// Indeks seluruh versi Minecraft yang didukung Moss Client (`1.21.11` – `26.3`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VersionsIndex {
    pub schema_version: u32,
    pub channel: String,
    pub generated_at: String,
    pub versions: Vec<VersionIndexEntry>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signature_ed25519: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VersionIndexEntry {
    pub minecraft_version: String,
    pub java_major: u32,
    pub loader_version: String,
    /// Path relatif (mis. `26.3/manifest.json`) atau URL absolut ke manifest versi.
    pub manifest: String,
}

/// Manifest modpack terpisah per versi Minecraft dengan hash SHA-512 & signature Ed25519.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClientManifest {
    pub schema_version: u32,
    pub channel: String,
    pub minecraft_version: String,
    pub loader: LoaderSpec,
    pub runtime: RuntimeSpec,
    pub files: Vec<ManifestFile>,
    pub presets_version: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signature_ed25519: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LoaderSpec {
    #[serde(rename = "type")]
    pub kind: String,
    pub version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuntimeSpec {
    pub java_major: u32,
    pub distribution: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManifestFile {
    /// Identifier ringkas mod (mis. `sodium`, `fabric-api`, `iris`).
    pub id: String,
    /// Path relatif terhadap `versions/<ver>/` (contoh: `mods/sodium-mc26.3.jar`).
    pub path: String,
    pub url: String,
    pub sha512: String,
    pub size: u64,
    pub category: String,
    pub required: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
}
