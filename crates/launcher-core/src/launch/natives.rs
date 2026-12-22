use std::path::Path;

use crate::error::{LauncherError, Result};
use crate::manifest::MergedLibrary;

/// Mengekstrak library natives (DLL Windows) ke folder `versions/<ver>/natives/` terisolasi.
/// Aman dari Zip Slip dan melewati folder `META-INF/` maupun aturan `exclude`.
pub fn extract_natives(
    libraries_dir: &Path,
    natives_dir: &Path,
    libraries: &[MergedLibrary],
) -> Result<usize> {
    if natives_dir.exists() {
        std::fs::remove_dir_all(natives_dir).map_err(|source| LauncherError::Io {
            path: natives_dir.display().to_string(),
            source,
        })?;
    }
    std::fs::create_dir_all(natives_dir).map_err(|source| LauncherError::Io {
        path: natives_dir.display().to_string(),
        source,
    })?;

    let mut extracted = 0usize;

    for lib in libraries.iter().filter(|l| l.is_native) {
        let jar_path = libraries_dir.join(&lib.rel_path);
        if !jar_path.is_file() {
            continue;
        }
        let file = std::fs::File::open(&jar_path).map_err(|source| LauncherError::Io {
            path: jar_path.display().to_string(),
            source,
        })?;
        let mut archive = zip::ZipArchive::new(file).map_err(|e| LauncherError::Zip {
            path: jar_path.display().to_string(),
            reason: e.to_string(),
        })?;

        for i in 0..archive.len() {
            let mut entry = archive.by_index(i).map_err(|e| LauncherError::Zip {
                path: jar_path.display().to_string(),
                reason: e.to_string(),
            })?;
            let name = entry.name().to_string();
            if entry.is_dir()
                || name.starts_with("META-INF/")
                || lib.extract_excludes.iter().any(|ex| name.starts_with(ex))
            {
                continue;
            }
            if !name.ends_with(".dll") {
                continue;
            }
            let Some(safe_rel) = entry.enclosed_name().map(|p| p.to_path_buf()) else {
                continue;
            };
            let out_path = natives_dir.join(safe_rel);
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
            extracted += 1;
        }
    }

    Ok(extracted)
}
