pub mod schema;
pub mod verify;

use std::path::PathBuf;

pub use schema::{
    ClientManifest, LoaderSpec, ManifestFile, RuntimeSpec, SIGNATURE_FIELD, VersionIndexEntry,
    VersionsIndex,
};
pub use verify::{canonical_unsigned_bytes, parse_public_key, verify_signed_json};

use crate::error::{LauncherError, Result};

/// Sumber manifest client: direktori lokal (testing/offline distribusi) atau HTTP URL (CDN/Releases).
#[derive(Debug, Clone)]
pub enum ManifestSource {
    LocalDir(PathBuf),
    RemoteBaseUrl(String),
}

/// Memuat `versions-index.json` dan `manifest.json` versi tertentu, lalu wajib
/// memverifikasi tanda tangan Ed25519 terhadap `public_key` bila diberikan.
pub async fn load_verified_manifest(
    http: &reqwest::Client,
    source: &ManifestSource,
    mc_version: &str,
    public_key_encoded: Option<&str>,
) -> Result<(VersionsIndex, ClientManifest)> {
    let public_key = public_key_encoded
        .filter(|s| !s.trim().is_empty())
        .map(parse_public_key)
        .transpose()?;

    let index_raw = fetch_text(http, source, "versions-index.json").await?;
    if let Some(pk) = &public_key {
        verify_signed_json(&index_raw, pk, "versions-index.json")?;
    }
    let index: VersionsIndex =
        serde_json::from_str(&index_raw).map_err(|source| LauncherError::Json {
            context: "versions-index.json".to_string(),
            source,
        })?;

    let entry = index
        .versions
        .iter()
        .find(|v| v.minecraft_version == mc_version)
        .ok_or_else(|| {
            LauncherError::ManifestNotFound(format!("versi {mc_version} tidak ada di versions-index.json"))
        })?;

    let manifest_raw = if entry.manifest.starts_with("http://") || entry.manifest.starts_with("https://") {
        fetch_url_text(http, &entry.manifest).await?
    } else {
        fetch_text(http, source, &entry.manifest).await?
    };

    if let Some(pk) = &public_key {
        verify_signed_json(&manifest_raw, pk, &format!("manifest {mc_version}"))?;
    }

    let manifest: ClientManifest =
        serde_json::from_str(&manifest_raw).map_err(|source| LauncherError::Json {
            context: format!("manifest {mc_version}"),
            source,
        })?;

    Ok((index, manifest))
}

async fn fetch_text(
    http: &reqwest::Client,
    source: &ManifestSource,
    relative: &str,
) -> Result<String> {
    match source {
        ManifestSource::LocalDir(dir) => {
            let path = dir.join(relative);
            if !path.is_file() {
                return Err(LauncherError::ManifestNotFound(path.display().to_string()));
            }
            tokio::fs::read_to_string(&path)
                .await
                .map_err(|source| LauncherError::Io {
                    path: path.display().to_string(),
                    source,
                })
        }
        ManifestSource::RemoteBaseUrl(base) => {
            let base_trimmed = base.trim_end_matches('/');
            let rel_trimmed = relative.trim_start_matches('/');
            let url = format!("{base_trimmed}/{rel_trimmed}");
            fetch_url_text(http, &url).await
        }
    }
}

async fn fetch_url_text(http: &reqwest::Client, url: &str) -> Result<String> {
    let resp = http
        .get(url)
        .send()
        .await
        .map_err(|source| LauncherError::Http {
            context: format!("fetch {url}"),
            source,
        })?;
    if !resp.status().is_success() {
        let status = resp.status().as_u16();
        let body = resp.text().await.unwrap_or_default();
        return Err(LauncherError::ApiStatus {
            context: format!("fetch {url}"),
            status,
            body,
        });
    }
    resp.text().await.map_err(|source| LauncherError::Http {
        context: format!("read {url}"),
        source,
    })
}
