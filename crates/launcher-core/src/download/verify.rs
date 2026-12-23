use std::path::Path;

use sha1::Sha1;
use sha2::{Digest, Sha512};
use tokio::io::AsyncReadExt;

use crate::error::{LauncherError, Result};

const CHUNK_SIZE: usize = 64 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExpectedHash {
    Sha1(String),
    Sha512(String),
}

impl ExpectedHash {
    pub fn algorithm(&self) -> &'static str {
        match self {
            Self::Sha1(_) => "SHA-1",
            Self::Sha512(_) => "SHA-512",
        }
    }

    pub fn expected_hex(&self) -> &str {
        match self {
            Self::Sha1(s) | Self::Sha512(s) => s.as_str(),
        }
    }
}

/// Menghitung SHA-1 file secara streaming agar tidak memuat seluruh `.jar`/asset ke RAM.
pub async fn compute_file_sha1(path: &Path) -> Result<String> {
    let mut file = tokio::fs::File::open(path)
        .await
        .map_err(|source| LauncherError::Io {
            path: path.display().to_string(),
            source,
        })?;
    let mut hasher = Sha1::new();
    let mut buf = vec![0u8; CHUNK_SIZE];

    loop {
        let n = file.read(&mut buf).await.map_err(|source| LauncherError::Io {
            path: path.display().to_string(),
            source,
        })?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }

    Ok(hex::encode(hasher.finalize()))
}

/// Menghitung SHA-512 file secara streaming (digunakan untuk bundel mod & manifest Fase 2).
pub async fn compute_file_sha512(path: &Path) -> Result<String> {
    let mut file = tokio::fs::File::open(path)
        .await
        .map_err(|source| LauncherError::Io {
            path: path.display().to_string(),
            source,
        })?;
    let mut hasher = Sha512::new();
    let mut buf = vec![0u8; CHUNK_SIZE];

    loop {
        let n = file.read(&mut buf).await.map_err(|source| LauncherError::Io {
            path: path.display().to_string(),
            source,
        })?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }

    Ok(hex::encode(hasher.finalize()))
}

/// Memeriksa apakah file lokal sudah valid (ukuran & hash SHA-1/SHA-512 cocok bila tersedia).
pub async fn is_file_valid(
    path: &Path,
    expected_hash: Option<&ExpectedHash>,
    expected_size: Option<u64>,
) -> bool {
    let Ok(meta) = tokio::fs::metadata(path).await else {
        return false;
    };
    if !meta.is_file() || meta.len() == 0 {
        return false;
    }
    if let Some(size) = expected_size
        && meta.len() != size
    {
        return false;
    }
    match expected_hash {
        Some(ExpectedHash::Sha1(expected)) => match compute_file_sha1(path).await {
            Ok(actual) => actual.eq_ignore_ascii_case(expected),
            Err(_) => false,
        },
        Some(ExpectedHash::Sha512(expected)) => match compute_file_sha512(path).await {
            Ok(actual) => actual.eq_ignore_ascii_case(expected),
            Err(_) => false,
        },
        None => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn verifies_streaming_sha1_and_detects_corruption() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("sample.bin");
        tokio::fs::write(&path, b"moss-client").await.unwrap();

        let expected = ExpectedHash::Sha1(hex::encode(Sha1::digest(b"moss-client")));
        assert!(is_file_valid(&path, Some(&expected), Some(11)).await);
        assert!(!is_file_valid(&path, Some(&expected), Some(12)).await);
        assert!(
            !is_file_valid(&path, Some(&ExpectedHash::Sha1("0000".to_string())), Some(11)).await
        );
    }

    #[tokio::test]
    async fn verifies_streaming_sha512_and_detects_corruption() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("mod.jar");
        tokio::fs::write(&path, b"sodium-vega6").await.unwrap();

        let expected = ExpectedHash::Sha512(hex::encode(Sha512::digest(b"sodium-vega6")));
        assert!(is_file_valid(&path, Some(&expected), Some(12)).await);
        assert!(!is_file_valid(&path, Some(&expected), Some(13)).await);
        assert!(
            !is_file_valid(
                &path,
                Some(&ExpectedHash::Sha512("deadbeef".to_string())),
                Some(12)
            )
            .await
        );
    }
}
