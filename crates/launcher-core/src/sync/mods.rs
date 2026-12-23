use std::collections::BTreeSet;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::client_manifest::{ClientManifest, ManifestFile};
use crate::download::{DownloadTask, ExpectedHash, download_batch, verify};
use crate::error::{LauncherError, Result};
use crate::events::EventSink;

pub const MANAGED_STATE_FILE: &str = ".moss-managed.json";

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct ManagedModsState {
    managed_paths: BTreeSet<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ModSyncReport {
    pub downloaded: Vec<String>,
    pub skipped: Vec<String>,
    pub removed: Vec<String>,
}

/// Memilih file manifest yang aktif untuk user (`required == true` atau ID ada di `opt_in`).
pub fn select_active_files<'a>(
    manifest: &'a ClientManifest,
    opt_in_ids: &[String],
) -> Vec<&'a ManifestFile> {
    let opt_set: BTreeSet<String> = opt_in_ids
        .iter()
        .map(|s| s.trim().to_ascii_lowercase())
        .collect();
    manifest
        .files
        .iter()
        .filter(|f| f.required || opt_set.contains(&f.id.to_ascii_lowercase()))
        .collect()
}

/// Memastikan path relatif manifest tidak melakukan traversal ke luar `versions/<ver>/`.
pub fn resolve_safe_relative(version_dir: &Path, rel: &str) -> Result<PathBuf> {
    let path = Path::new(rel);
    if rel.is_empty() || path.is_absolute() {
        return Err(LauncherError::ModSyncFailed(format!(
            "path manifest tidak valid (harus relatif): {rel}"
        )));
    }
    for comp in path.components() {
        match comp {
            Component::Normal(_) => {}
            _ => {
                return Err(LauncherError::ModSyncFailed(format!(
                    "path manifest mengandung segmen berbahaya: {rel}"
                )));
            }
        }
    }
    Ok(version_dir.join(path))
}

/// Delta sync khusus `versions/<ver>/`:
/// 1. Hanya mengunduh file yang hilang atau SHA-512 tidak cocok.
/// 2. Menghapus file lama yang sebelumnya dikelola Moss Client (`.moss-managed.json`)
///    tetapi tidak lagi ada di manifest baru, agar tidak terjadi duplicate mod ID.
/// 3. File mod tambahan manual milik pemain tidak pernah dihapus.
pub async fn sync_manifest_mods(
    http: &reqwest::Client,
    version_dir: &Path,
    manifest: &ClientManifest,
    opt_in_ids: &[String],
    concurrency: usize,
    on_event: &EventSink,
) -> Result<ModSyncReport> {
    let active_files = select_active_files(manifest, opt_in_ids);
    let state_path = version_dir.join(MANAGED_STATE_FILE);
    let prev_state = load_managed_state(&state_path).await;

    let mut report = ModSyncReport::default();
    let mut download_tasks = Vec::new();
    let mut next_managed = BTreeSet::new();

    for entry in active_files {
        let dest = resolve_safe_relative(version_dir, &entry.path)?;
        let normalized_rel = entry.path.replace('\\', "/");
        next_managed.insert(normalized_rel.clone());

        let expected = ExpectedHash::Sha512(entry.sha512.clone());
        let expected_size = if entry.size > 0 {
            Some(entry.size)
        } else {
            None
        };

        if verify::is_file_valid(&dest, Some(&expected), expected_size).await {
            report.skipped.push(normalized_rel);
        } else {
            report.downloaded.push(normalized_rel);
            download_tasks.push(DownloadTask {
                url: entry.url.clone(),
                dest,
                hash: Some(expected),
                size: expected_size,
            });
        }
    }

    if !download_tasks.is_empty() {
        download_batch(http, "mods", download_tasks, concurrency, on_event).await?;
    }

    // Hapus file lama milik manifest sebelumnya yang sudah diganti/dihapus
    for stale_rel in prev_state.managed_paths.difference(&next_managed) {
        if let Ok(stale_path) = resolve_safe_relative(version_dir, stale_rel)
            && stale_path.is_file()
        {
            tokio::fs::remove_file(&stale_path)
                .await
                .map_err(|source| LauncherError::Io {
                    path: stale_path.display().to_string(),
                    source,
                })?;
            report.removed.push(stale_rel.clone());
        }
    }

    save_managed_state(
        &state_path,
        &ManagedModsState {
            managed_paths: next_managed,
        },
    )
    .await?;

    Ok(report)
}

async fn load_managed_state(path: &Path) -> ManagedModsState {
    let Ok(raw) = tokio::fs::read_to_string(path).await else {
        return ManagedModsState::default();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

async fn save_managed_state(path: &Path, state: &ManagedModsState) -> Result<()> {
    if let Some(parent) = path.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|source| LauncherError::Io {
                path: parent.display().to_string(),
                source,
            })?;
    }
    let json = serde_json::to_string_pretty(state).map_err(|source| LauncherError::Json {
        context: "serialize .moss-managed.json".to_string(),
        source,
    })?;
    tokio::fs::write(path, json)
        .await
        .map_err(|source| LauncherError::Io {
            path: path.display().to_string(),
            source,
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::client_manifest::{LoaderSpec, RuntimeSpec};
    use crate::events::noop_sink;
    use sha2::{Digest, Sha512};

    fn make_manifest(mc: &str, files: Vec<ManifestFile>) -> ClientManifest {
        ClientManifest {
            schema_version: 1,
            channel: "stable".to_string(),
            minecraft_version: mc.to_string(),
            loader: LoaderSpec {
                kind: "fabric".to_string(),
                version: "0.16.10".to_string(),
            },
            runtime: RuntimeSpec {
                java_major: if mc.starts_with("26.") { 25 } else { 21 },
                distribution: "temurin".to_string(),
            },
            files,
            presets_version: 1,
            signature_ed25519: None,
        }
    }

    #[test]
    fn rejects_traversal_in_manifest_paths() {
        let dir = Path::new("C:\\temp\\v26");
        assert!(resolve_safe_relative(dir, "../1.21.11/mods/evil.jar").is_err());
        assert!(resolve_safe_relative(dir, "mods/../../evil.jar").is_err());
        assert!(resolve_safe_relative(dir, "C:\\evil.jar").is_err());
        assert!(resolve_safe_relative(dir, "mods/sodium.jar").is_ok());
    }

    #[tokio::test]
    async fn delta_sync_prunes_stale_managed_mod_and_isolates_other_versions() {
        let tmp = tempfile::tempdir().unwrap();
        let v121 = tmp.path().join("versions/1.21.11");
        let v263 = tmp.path().join("versions/26.3");
        tokio::fs::create_dir_all(v121.join("mods")).await.unwrap();
        tokio::fs::create_dir_all(v263.join("mods")).await.unwrap();

        let jar_a_bytes = b"sodium-old-bytes";
        let jar_a_sha = hex::encode(Sha512::digest(jar_a_bytes));
        let jar_b_bytes = b"sodium-new-bytes";
        let jar_b_sha = hex::encode(Sha512::digest(jar_b_bytes));
        let user_mod_bytes = b"user-manual-mod";

        // File existing pada kedua versi + 1 mod manual user di 26.3
        tokio::fs::write(v121.join("mods/sodium-old.jar"), jar_a_bytes)
            .await
            .unwrap();
        tokio::fs::write(v263.join("mods/sodium-old.jar"), jar_a_bytes)
            .await
            .unwrap();
        tokio::fs::write(v263.join("mods/sodium-new.jar"), jar_b_bytes)
            .await
            .unwrap();
        tokio::fs::write(v263.join("mods/custom-user.jar"), user_mod_bytes)
            .await
            .unwrap();

        let http = reqwest::Client::new();
        let sink = noop_sink();

        // Sync awal 26.3 mencatat sodium-old.jar sebagai file kelolaan
        let m1 = make_manifest(
            "26.3",
            vec![ManifestFile {
                id: "sodium".to_string(),
                path: "mods/sodium-old.jar".to_string(),
                url: "https://example.invalid/old.jar".to_string(),
                sha512: jar_a_sha,
                size: jar_a_bytes.len() as u64,
                category: "core-perf".to_string(),
                required: true,
                version: Some("1.0".to_string()),
            }],
        );
        let r1 = sync_manifest_mods(&http, &v263, &m1, &[], 4, &sink)
            .await
            .unwrap();
        assert_eq!(r1.skipped, vec!["mods/sodium-old.jar"]);
        assert!(r1.downloaded.is_empty());

        // Update manifest 26.3 ke sodium-new.jar -> sodium-old.jar terhapus, mod manual & 1.21.11 aman
        let m2 = make_manifest(
            "26.3",
            vec![ManifestFile {
                id: "sodium".to_string(),
                path: "mods/sodium-new.jar".to_string(),
                url: "https://example.invalid/new.jar".to_string(),
                sha512: jar_b_sha,
                size: jar_b_bytes.len() as u64,
                category: "core-perf".to_string(),
                required: true,
                version: Some("2.0".to_string()),
            }],
        );
        let r2 = sync_manifest_mods(&http, &v263, &m2, &[], 4, &sink)
            .await
            .unwrap();
        assert_eq!(r2.skipped, vec!["mods/sodium-new.jar"]);
        assert_eq!(r2.removed, vec!["mods/sodium-old.jar"]);
        assert!(!v263.join("mods/sodium-old.jar").exists());
        assert!(v263.join("mods/custom-user.jar").exists());
        assert!(v121.join("mods/sodium-old.jar").exists());
    }
}
