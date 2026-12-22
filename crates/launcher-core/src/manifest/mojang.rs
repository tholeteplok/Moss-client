use std::collections::HashMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::{LauncherError, Result};

pub const MOJANG_MANIFEST_URL: &str =
    "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";
pub const MOJANG_RESOURCES_BASE: &str = "https://resources.download.minecraft.net";

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct VersionManifestV2 {
    pub latest: LatestVersions,
    pub versions: Vec<VersionSummary>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct LatestVersions {
    pub release: String,
    pub snapshot: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct VersionSummary {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub url: String,
    pub sha1: Option<String>,
    #[serde(rename = "releaseTime")]
    pub release_time: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct VersionMetadata {
    pub id: String,
    #[serde(rename = "mainClass")]
    pub main_class: String,
    #[serde(rename = "assetIndex")]
    pub asset_index: AssetIndexRef,
    pub assets: String,
    pub downloads: VersionDownloads,
    #[serde(rename = "javaVersion")]
    pub java_version: Option<JavaVersionRef>,
    pub libraries: Vec<Library>,
    #[serde(default)]
    pub arguments: Option<Arguments>,
    #[serde(rename = "minecraftArguments")]
    pub minecraft_arguments: Option<String>,
    #[serde(rename = "type")]
    pub kind: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct AssetIndexRef {
    pub id: String,
    pub sha1: String,
    pub size: u64,
    pub url: String,
    #[serde(rename = "totalSize")]
    pub total_size: Option<u64>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct VersionDownloads {
    pub client: DownloadArtifact,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct JavaVersionRef {
    pub component: Option<String>,
    #[serde(rename = "majorVersion")]
    pub major_version: u32,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct DownloadArtifact {
    pub path: Option<String>,
    pub sha1: Option<String>,
    pub size: Option<u64>,
    pub url: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Library {
    pub name: String,
    pub url: Option<String>,
    pub downloads: Option<LibraryDownloads>,
    #[serde(default)]
    pub rules: Vec<Rule>,
    #[serde(default)]
    pub natives: HashMap<String, String>,
    pub extract: Option<ExtractSpec>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ExtractSpec {
    #[serde(default)]
    pub exclude: Vec<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct LibraryDownloads {
    pub artifact: Option<DownloadArtifact>,
    #[serde(default)]
    pub classifiers: HashMap<String, DownloadArtifact>,
}

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct Arguments {
    #[serde(default)]
    pub game: Vec<ArgEntry>,
    #[serde(default)]
    pub jvm: Vec<ArgEntry>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(untagged)]
pub enum ArgEntry {
    Simple(String),
    Conditional {
        rules: Vec<Rule>,
        value: StringOrVec,
    },
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(untagged)]
pub enum StringOrVec {
    One(String),
    Many(Vec<String>),
}

impl StringOrVec {
    pub fn into_vec(self) -> Vec<String> {
        match self {
            Self::One(s) => vec![s],
            Self::Many(v) => v,
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Rule {
    pub action: String,
    pub os: Option<RuleOs>,
    #[serde(default)]
    pub features: HashMap<String, bool>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct RuleOs {
    pub name: Option<String>,
    pub arch: Option<String>,
    pub version: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct AssetIndexJson {
    pub objects: HashMap<String, AssetObject>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct AssetObject {
    pub hash: String,
    pub size: u64,
}

/// Evaluasi aturan OS/feature Mojang untuk target Windows x64 (atau x86 jika diatur).
pub fn evaluate_rules(rules: &[Rule], target_os: &str, target_arch: &str) -> bool {
    if rules.is_empty() {
        return true;
    }

    let mut allowed = false;
    for rule in rules {
        let mut matched = true;

        if let Some(os) = &rule.os {
            if let Some(name) = &os.name
                && name != target_os
            {
                matched = false;
            }
            if let Some(arch) = &os.arch {
                let normalized_target = match target_arch {
                    "x86_64" | "amd64" => "x64",
                    other => other,
                };
                let normalized_rule = match arch.as_str() {
                    "x86_64" | "amd64" => "x64",
                    other => other,
                };
                if normalized_rule != normalized_target {
                    matched = false;
                }
            }
        }

        // Semua feature opsional (is_demo_user, has_custom_resolution, dll.) bernilai false.
        if matched && !rule.features.is_empty() {
            for &expected in rule.features.values() {
                if expected {
                    matched = false;
                    break;
                }
            }
        }

        if matched {
            allowed = rule.action == "allow";
        }
    }

    allowed
}

/// Filter rentang versi Moss Client (`1.21.11` – `26.3`, rilis resmi).
pub fn is_version_in_supported_range(version_id: &str) -> bool {
    let Some(parsed) = parse_mc_tuple(version_id) else {
        return false;
    };
    let min = (1, 21, 11);
    let max = (26, 3, u32::MAX);
    parsed >= min && parsed <= max
}

fn parse_mc_tuple(version_id: &str) -> Option<(u32, u32, u32)> {
    let parts: Vec<&str> = version_id.split('.').collect();
    if parts.len() < 2 || parts.len() > 3 {
        return None;
    }
    let major = parts[0].parse::<u32>().ok()?;
    let minor = parts[1].parse::<u32>().ok()?;
    let patch = if parts.len() == 3 {
        parts[2].parse::<u32>().ok()?
    } else {
        0
    };
    Some((major, minor, patch))
}

#[derive(Clone)]
pub struct MojangManifestClient {
    http: reqwest::Client,
}

impl MojangManifestClient {
    pub fn new(http: reqwest::Client) -> Self {
        Self { http }
    }

    pub async fn fetch_manifest(&self, cache_file: &Path) -> Result<VersionManifestV2> {
        let resp = self
            .http
            .get(MOJANG_MANIFEST_URL)
            .send()
            .await
            .map_err(|source| LauncherError::Http {
                context: "fetch version_manifest_v2.json".to_string(),
                source,
            })?;

        if !resp.status().is_success() {
            let status = resp.status().as_u16();
            let body = resp.text().await.unwrap_or_default();
            return Err(LauncherError::ApiStatus {
                context: "version_manifest_v2.json".to_string(),
                status,
                body,
            });
        }

        let text = resp.text().await.map_err(|source| LauncherError::Http {
            context: "read version_manifest_v2.json".to_string(),
            source,
        })?;
        let manifest: VersionManifestV2 =
            serde_json::from_str(&text).map_err(|source| LauncherError::Json {
                context: "version_manifest_v2.json".to_string(),
                source,
            })?;

        if let Some(parent) = cache_file.parent() {
            let _ = tokio::fs::create_dir_all(parent).await;
        }
        let _ = tokio::fs::write(cache_file, text.as_bytes()).await;

        Ok(manifest)
    }

    pub async fn fetch_version_metadata(
        &self,
        summary: &VersionSummary,
        cache_file: &Path,
    ) -> Result<VersionMetadata> {
        let resp = self
            .http
            .get(&summary.url)
            .send()
            .await
            .map_err(|source| LauncherError::Http {
                context: format!("fetch metadata {}", summary.id),
                source,
            })?;

        if !resp.status().is_success() {
            let status = resp.status().as_u16();
            let body = resp.text().await.unwrap_or_default();
            return Err(LauncherError::ApiStatus {
                context: format!("metadata {}", summary.id),
                status,
                body,
            });
        }

        let text = resp.text().await.map_err(|source| LauncherError::Http {
            context: format!("read metadata {}", summary.id),
            source,
        })?;
        let meta: VersionMetadata =
            serde_json::from_str(&text).map_err(|source| LauncherError::Json {
                context: format!("metadata {}", summary.id),
                source,
            })?;

        if let Some(parent) = cache_file.parent() {
            let _ = tokio::fs::create_dir_all(parent).await;
        }
        let _ = tokio::fs::write(cache_file, text.as_bytes()).await;

        Ok(meta)
    }

    pub async fn fetch_asset_index(
        &self,
        asset_ref: &AssetIndexRef,
        cache_file: &Path,
    ) -> Result<AssetIndexJson> {
        let resp = self
            .http
            .get(&asset_ref.url)
            .send()
            .await
            .map_err(|source| LauncherError::Http {
                context: format!("fetch asset index {}", asset_ref.id),
                source,
            })?;

        if !resp.status().is_success() {
            let status = resp.status().as_u16();
            let body = resp.text().await.unwrap_or_default();
            return Err(LauncherError::ApiStatus {
                context: format!("asset index {}", asset_ref.id),
                status,
                body,
            });
        }

        let text = resp.text().await.map_err(|source| LauncherError::Http {
            context: format!("read asset index {}", asset_ref.id),
            source,
        })?;
        let parsed: AssetIndexJson =
            serde_json::from_str(&text).map_err(|source| LauncherError::Json {
                context: format!("asset index {}", asset_ref.id),
                source,
            })?;

        if let Some(parent) = cache_file.parent() {
            let _ = tokio::fs::create_dir_all(parent).await;
        }
        let _ = tokio::fs::write(cache_file, text.as_bytes()).await;

        Ok(parsed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evaluates_windows_rules_correctly() {
        let rules = vec![
            Rule {
                action: "allow".to_string(),
                os: Some(RuleOs {
                    name: Some("windows".to_string()),
                    arch: Some("x64".to_string()),
                    version: None,
                }),
                features: HashMap::new(),
            },
            Rule {
                action: "disallow".to_string(),
                os: Some(RuleOs {
                    name: Some("linux".to_string()),
                    arch: None,
                    version: None,
                }),
                features: HashMap::new(),
            },
        ];

        assert!(evaluate_rules(&rules, "windows", "x86_64"));
        assert!(!evaluate_rules(&rules, "windows", "x86"));
        assert!(!evaluate_rules(&rules, "osx", "x86_64"));
    }

    #[test]
    fn checks_supported_mc_range() {
        assert!(!is_version_in_supported_range("1.21.10"));
        assert!(is_version_in_supported_range("1.21.11"));
        assert!(is_version_in_supported_range("26.1"));
        assert!(is_version_in_supported_range("26.2"));
        assert!(is_version_in_supported_range("26.3"));
        assert!(!is_version_in_supported_range("26.4"));
        assert!(!is_version_in_supported_range("25w14craftmine"));
    }
}
