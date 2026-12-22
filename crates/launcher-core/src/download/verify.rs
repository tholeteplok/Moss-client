use std::path::Path;

use sha1::{Digest, Sha1};
use tokio::io::AsyncReadExt;

use crate::error::{LauncherError, Result};

const CHUNK_SIZE: usize = 64 * 1024;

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

/// Memeriksa apakah file lokal sudah valid (ukuran & SHA-1 cocok bila tersedia).
pub async fn is_file_valid(
    path: &Path,
    expected_sha1: Option<&str>,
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
    if let Some(expected) = expected_sha1 {
        match compute_file_sha1(path).await {
            Ok(actual) => actual.eq_ignore_ascii_case(expected),
            Err(_) => false,
        }
    } else {
        true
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

        let expected = hex::encode(Sha1::digest(b"moss-client"));
        assert!(is_file_valid(&path, Some(&expected), Some(11)).await);
        assert!(!is_file_valid(&path, Some(&expected), Some(12)).await);
        assert!(!is_file_valid(&path, Some("0000"), Some(11)).await);
    }
}
