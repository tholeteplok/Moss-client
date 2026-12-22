use std::path::{Path, PathBuf};

use crate::{PlatformError, Result};

/// Layout direktori terisolasi Moss Client di `%APPDATA%\MossClient\`.
#[derive(Debug, Clone)]
pub struct MossPaths {
    root: PathBuf,
}

impl MossPaths {
    /// Membuat `MossPaths` memakai `%APPDATA%\MossClient\`.
    pub fn default_windows() -> Result<Self> {
        let app_data = std::env::var_os("APPDATA").ok_or(PlatformError::MissingAppData)?;
        Ok(Self::from_root(PathBuf::from(app_data).join("MossClient")))
    }

    /// Membuat `MossPaths` dari direktori root kustom (berguna untuk testing & portable mode).
    pub fn from_root(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn accounts_json(&self) -> PathBuf {
        self.root.join("accounts.json")
    }

    pub fn auth_dir(&self) -> PathBuf {
        self.root.join("auth")
    }

    pub fn token_file(&self, uuid: &str) -> Result<PathBuf> {
        validate_segment(uuid)?;
        Ok(self.auth_dir().join(format!("{uuid}.dpapi")))
    }

    pub fn shared_dir(&self) -> PathBuf {
        self.root.join("shared")
    }

    pub fn assets_dir(&self) -> PathBuf {
        self.shared_dir().join("assets")
    }

    pub fn assets_indexes_dir(&self) -> PathBuf {
        self.assets_dir().join("indexes")
    }

    pub fn assets_objects_dir(&self) -> PathBuf {
        self.assets_dir().join("objects")
    }

    pub fn libraries_dir(&self) -> PathBuf {
        self.shared_dir().join("libraries")
    }

    pub fn versions_cache_dir(&self) -> PathBuf {
        self.shared_dir().join("versions-cache")
    }

    pub fn runtimes_dir(&self) -> PathBuf {
        self.shared_dir().join("runtimes")
    }

    pub fn runtime_dir(&self, java_major: u32) -> PathBuf {
        self.runtimes_dir().join(format!("java-{java_major}"))
    }

    pub fn versions_dir(&self) -> PathBuf {
        self.root.join("versions")
    }

    pub fn version_dir(&self, mc_version: &str) -> Result<PathBuf> {
        validate_segment(mc_version)?;
        Ok(self.versions_dir().join(mc_version))
    }

    pub fn mods_dir(&self, mc_version: &str) -> Result<PathBuf> {
        Ok(self.version_dir(mc_version)?.join("mods"))
    }

    pub fn config_dir(&self, mc_version: &str) -> Result<PathBuf> {
        Ok(self.version_dir(mc_version)?.join("config"))
    }

    pub fn saves_dir(&self, mc_version: &str) -> Result<PathBuf> {
        Ok(self.version_dir(mc_version)?.join("saves"))
    }

    pub fn logs_dir(&self, mc_version: &str) -> Result<PathBuf> {
        Ok(self.version_dir(mc_version)?.join("logs"))
    }

    pub fn natives_dir(&self, mc_version: &str) -> Result<PathBuf> {
        Ok(self.version_dir(mc_version)?.join("natives"))
    }

    pub fn client_jar(&self, mc_version: &str) -> Result<PathBuf> {
        validate_segment(mc_version)?;
        Ok(self
            .versions_cache_dir()
            .join(mc_version)
            .join(format!("{mc_version}.jar")))
    }

    pub fn ensure_shared_dirs(&self) -> Result<()> {
        for dir in [
            self.auth_dir(),
            self.assets_indexes_dir(),
            self.assets_objects_dir(),
            self.libraries_dir(),
            self.versions_cache_dir(),
            self.runtimes_dir(),
            self.versions_dir(),
        ] {
            create_dir_all(&dir)?;
        }
        Ok(())
    }

    pub fn ensure_version_dirs(&self, mc_version: &str) -> Result<()> {
        self.ensure_shared_dirs()?;
        for dir in [
            self.version_dir(mc_version)?,
            self.mods_dir(mc_version)?,
            self.config_dir(mc_version)?,
            self.saves_dir(mc_version)?,
            self.logs_dir(mc_version)?,
            self.natives_dir(mc_version)?,
        ] {
            create_dir_all(&dir)?;
        }
        Ok(())
    }
}

/// Menolak segmen yang bisa memicu path traversal di Windows/POSIX.
pub fn validate_segment(segment: &str) -> Result<()> {
    let invalid = segment.is_empty()
        || segment == "."
        || segment == ".."
        || segment.contains("..")
        || segment.contains('/')
        || segment.contains('\\')
        || segment.contains(':')
        || segment.contains('\0');
    if invalid {
        return Err(PlatformError::InvalidPathSegment(segment.to_string()));
    }
    Ok(())
}

fn create_dir_all(path: &Path) -> Result<()> {
    std::fs::create_dir_all(path).map_err(|source| PlatformError::Io {
        path: path.display().to_string(),
        source,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn isolates_version_directories() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = MossPaths::from_root(tmp.path());
        paths.ensure_version_dirs("1.21.11").unwrap();
        paths.ensure_version_dirs("26.3").unwrap();

        assert_ne!(
            paths.mods_dir("1.21.11").unwrap(),
            paths.mods_dir("26.3").unwrap()
        );
        assert_ne!(
            paths.saves_dir("1.21.11").unwrap(),
            paths.saves_dir("26.3").unwrap()
        );
        assert!(paths.assets_objects_dir().is_dir());
        assert!(paths.libraries_dir().is_dir());
        assert!(paths.runtimes_dir().is_dir());
        assert!(paths.version_dir("1.21.11").unwrap().is_dir());
        assert!(paths.version_dir("26.3").unwrap().is_dir());
    }

    #[test]
    fn rejects_path_traversal_segments() {
        let paths = MossPaths::from_root("C:\\temp\\moss");
        for bad in ["", ".", "..", "../1.21", "a/b", "a\\b", "C:foo"] {
            assert!(paths.version_dir(bad).is_err(), "expected error for {bad:?}");
            assert!(paths.token_file(bad).is_err(), "expected error for {bad:?}");
        }
    }
}
