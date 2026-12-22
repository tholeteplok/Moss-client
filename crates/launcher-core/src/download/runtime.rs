use std::path::{Path, PathBuf};

use launcher_platform::java_detect::{find_exe_inside_runtime, find_java_executable};
use launcher_platform::paths::MossPaths;

use crate::download::{DownloadTask, download_single_with_retry};
use crate::error::{LauncherError, Result};
use crate::events::{EventSink, ProgressEvent};

/// URL resmi Adoptium API v3 untuk mengunduh JRE Eclipse Temurin Windows x64 terbaru.
pub fn adoptium_jre_url(java_major: u32) -> String {
    format!(
        "https://api.adoptium.net/v3/binary/latest/{java_major}/ga/windows/x64/jre/hotspot/normal/eclipse"
    )
}

/// Memastikan executable Java sesuai `java_major` tersedia.
/// Jika belum ada di `shared/runtimes/java-<major>/` (dan tidak ditemukan lewat fallback sistem),
/// otomatis mengunduh dan mengekstrak Eclipse Temurin JRE dari Adoptium API v3.
pub async fn ensure_java_runtime(
    http: &reqwest::Client,
    paths: &MossPaths,
    java_major: u32,
    allow_system_fallback: bool,
    on_event: &EventSink,
) -> Result<PathBuf> {
    if let Some(existing) = find_java_executable(paths, java_major, allow_system_fallback) {
        return Ok(existing);
    }

    let url = adoptium_jre_url(java_major);
    on_event(ProgressEvent::RuntimeInstalling {
        java_major,
        source_url: url.clone(),
    });

    let target_dir = paths.runtime_dir(java_major);
    let archive_path = paths
        .runtimes_dir()
        .join(format!("temurin-jre-{java_major}.zip"));

    let task = DownloadTask {
        url,
        dest: archive_path.clone(),
        sha1: None,
        size: None,
    };
    download_single_with_retry(http, &task).await?;

    let target_clone = target_dir.clone();
    let archive_clone = archive_path.clone();
    tokio::task::spawn_blocking(move || extract_zip_safe(&archive_clone, &target_clone))
        .await
        .map_err(|e| LauncherError::Zip {
            path: archive_path.display().to_string(),
            reason: e.to_string(),
        })??;

    let _ = tokio::fs::remove_file(&archive_path).await;

    find_exe_inside_runtime(&target_dir).ok_or_else(|| LauncherError::Zip {
        path: target_dir.display().to_string(),
        reason: format!("javaw.exe/java.exe tidak ditemukan setelah ekstraksi Java {java_major}"),
    })
}

fn extract_zip_safe(archive_path: &Path, dest_dir: &Path) -> Result<()> {
    let file = std::fs::File::open(archive_path).map_err(|source| LauncherError::Io {
        path: archive_path.display().to_string(),
        source,
    })?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| LauncherError::Zip {
        path: archive_path.display().to_string(),
        reason: e.to_string(),
    })?;

    std::fs::create_dir_all(dest_dir).map_err(|source| LauncherError::Io {
        path: dest_dir.display().to_string(),
        source,
    })?;

    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| LauncherError::Zip {
            path: archive_path.display().to_string(),
            reason: e.to_string(),
        })?;
        // enclosed_name() mencegah Zip Slip path traversal
        let Some(safe_rel) = entry.enclosed_name().map(|p| p.to_path_buf()) else {
            continue;
        };
        let out_path = dest_dir.join(safe_rel);
        if entry.is_dir() {
            std::fs::create_dir_all(&out_path).map_err(|source| LauncherError::Io {
                path: out_path.display().to_string(),
                source,
            })?;
        } else {
            if let Some(parent) = out_path.parent() {
                std::fs::create_dir_all(parent).map_err(|source| LauncherError::Io {
                    path: parent.display().to_string(),
                    source,
                })?;
            }
            let mut out = std::fs::File::create(&out_path).map_err(|source| LauncherError::Io {
                path: out_path.display().to_string(),
                source,
            })?;
            std::io::copy(&mut entry, &mut out).map_err(|source| LauncherError::Io {
                path: out_path.display().to_string(),
                source,
            })?;
        }
    }

    Ok(())
}
