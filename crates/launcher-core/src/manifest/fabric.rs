use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::{LauncherError, Result};
use crate::manifest::mojang::{Arguments, Library};

pub const FABRIC_META_BASE: &str = "https://meta.fabricmc.net/v2";

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct FabricLoaderEntry {
    pub loader: FabricLoaderInfo,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct FabricLoaderInfo {
    pub version: String,
    pub stable: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct FabricProfileJson {
    pub id: String,
    #[serde(rename = "inheritsFrom")]
    pub inherits_from: String,
    #[serde(rename = "mainClass")]
    pub main_class: String,
    #[serde(default)]
    pub arguments: Option<Arguments>,
    #[serde(default)]
    pub libraries: Vec<Library>,
}

#[derive(Clone)]
pub struct FabricMetaClient {
    http: reqwest::Client,
}

impl FabricMetaClient {
    pub fn new(http: reqwest::Client) -> Self {
        Self { http }
    }

    pub async fn fetch_loaders(&self, mc_version: &str) -> Result<Vec<FabricLoaderEntry>> {
        let url = format!("{FABRIC_META_BASE}/versions/loader/{mc_version}");
        let resp = self
            .http
            .get(&url)
            .send()
            .await
            .map_err(|source| LauncherError::Http {
                context: format!("fabric loaders for {mc_version}"),
                source,
            })?;

        if !resp.status().is_success() {
            let status = resp.status().as_u16();
            let body = resp.text().await.unwrap_or_default();
            return Err(LauncherError::ApiStatus {
                context: format!("fabric loaders {mc_version}"),
                status,
                body,
            });
        }

        let text = resp.text().await.map_err(|source| LauncherError::Http {
            context: format!("read fabric loaders for {mc_version}"),
            source,
        })?;
        serde_json::from_str(&text).map_err(|source| LauncherError::Json {
            context: format!("fabric loaders {mc_version}"),
            source,
        })
    }

    pub async fn resolve_loader_version(
        &self,
        mc_version: &str,
        pinned: Option<&str>,
    ) -> Result<String> {
        if let Some(version) = pinned {
            return Ok(version.to_string());
        }
        let entries = self.fetch_loaders(mc_version).await?;
        entries
            .iter()
            .find(|e| e.loader.stable)
            .or_else(|| entries.first())
            .map(|e| e.loader.version.clone())
            .ok_or_else(|| LauncherError::FabricLoaderNotFound {
                mc_version: mc_version.to_string(),
            })
    }

    pub async fn fetch_profile(
        &self,
        mc_version: &str,
        loader_version: &str,
        cache_file: &Path,
    ) -> Result<FabricProfileJson> {
        let url = format!("{FABRIC_META_BASE}/versions/loader/{mc_version}/{loader_version}/profile/json");
        let resp = self
            .http
            .get(&url)
            .send()
            .await
            .map_err(|source| LauncherError::Http {
                context: format!("fabric profile {mc_version}/{loader_version}"),
                source,
            })?;

        if !resp.status().is_success() {
            let status = resp.status().as_u16();
            let body = resp.text().await.unwrap_or_default();
            return Err(LauncherError::ApiStatus {
                context: format!("fabric profile {mc_version}/{loader_version}"),
                status,
                body,
            });
        }

        let text = resp.text().await.map_err(|source| LauncherError::Http {
            context: format!("read fabric profile {mc_version}/{loader_version}"),
            source,
        })?;
        let profile: FabricProfileJson =
            serde_json::from_str(&text).map_err(|source| LauncherError::Json {
                context: format!("fabric profile {mc_version}/{loader_version}"),
                source,
            })?;

        if let Some(parent) = cache_file.parent() {
            let _ = tokio::fs::create_dir_all(parent).await;
        }
        let _ = tokio::fs::write(cache_file, text.as_bytes()).await;

        Ok(profile)
    }
}
