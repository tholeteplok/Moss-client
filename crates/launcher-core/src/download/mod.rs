pub mod runtime;
pub mod verify;

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::Duration;

use futures_util::StreamExt;
use futures_util::stream::FuturesUnordered;
use sha1::Sha1;
use sha2::{Digest, Sha512};
use tokio::io::AsyncWriteExt;
use tokio::sync::Semaphore;

use crate::error::{LauncherError, Result};
use crate::events::{EventSink, ProgressEvent};
pub use verify::ExpectedHash;

pub const DEFAULT_CONCURRENCY: usize = 10;
const MAX_RETRIES: u32 = 3;

#[derive(Debug, Clone)]
pub struct DownloadTask {
    pub url: String,
    pub dest: PathBuf,
    pub hash: Option<ExpectedHash>,
    pub size: Option<u64>,
}

/// Mengunduh daftar file secara paralel terbatas (Semaphore 8–12 koneksi) dengan
/// verifikasi SHA-1/SHA-512 streaming dan atomic `.part` rename.
pub async fn download_batch(
    http: &reqwest::Client,
    stage: &str,
    tasks: Vec<DownloadTask>,
    concurrency: usize,
    on_event: &EventSink,
) -> Result<()> {
    let total = tasks.len();
    if total == 0 {
        return Ok(());
    }

    let sem = Arc::new(Semaphore::new(concurrency.clamp(1, 16)));
    let completed = Arc::new(AtomicUsize::new(0));
    let bytes_total = Arc::new(AtomicU64::new(0));
    let mut futures = FuturesUnordered::new();

    for task in tasks {
        let http = http.clone();
        let sem = Arc::clone(&sem);
        let completed = Arc::clone(&completed);
        let bytes_total = Arc::clone(&bytes_total);
        let on_event = Arc::clone(on_event);
        let stage = stage.to_string();

        futures.push(async move {
            let _permit = sem
                .acquire_owned()
                .await
                .map_err(|_| LauncherError::DownloadFailed {
                    url: task.url.clone(),
                    attempts: 0,
                    reason: "semaphore ditutup".to_string(),
                })?;

            let downloaded = download_single_with_retry(&http, &task).await?;
            let done = completed.fetch_add(1, Ordering::Relaxed) + 1;
            let bytes = bytes_total.fetch_add(downloaded, Ordering::Relaxed) + downloaded;

            // Emit tiap kelipatan kecil atau file terakhir agar tidak membanjiri channel UI
            if done == 1 || done == total || done.is_multiple_of(15) {
                on_event(ProgressEvent::DownloadProgress {
                    stage,
                    completed: done,
                    total,
                    bytes_downloaded: bytes,
                });
            }
            Ok::<(), LauncherError>(())
        });
    }

    while let Some(res) = futures.next().await {
        res?;
    }

    Ok(())
}

pub async fn download_single_with_retry(
    http: &reqwest::Client,
    task: &DownloadTask,
) -> Result<u64> {
    if verify::is_file_valid(&task.dest, task.hash.as_ref(), task.size).await {
        return Ok(0);
    }

    if let Some(parent) = task.dest.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|source| LauncherError::Io {
                path: parent.display().to_string(),
                source,
            })?;
    }

    let mut last_reason = String::new();
    for attempt in 1..=MAX_RETRIES {
        match try_download_once(http, task).await {
            Ok(bytes) => return Ok(bytes),
            Err(err) => {
                last_reason = err.to_string();
                if attempt < MAX_RETRIES {
                    tokio::time::sleep(Duration::from_millis(300 * u64::from(attempt))).await;
                }
            }
        }
    }

    Err(LauncherError::DownloadFailed {
        url: task.url.clone(),
        attempts: MAX_RETRIES,
        reason: last_reason,
    })
}

enum StreamHasher {
    None,
    Sha1(Sha1),
    Sha512(Sha512),
}

impl StreamHasher {
    fn from_expected(hash: Option<&ExpectedHash>) -> Self {
        match hash {
            Some(ExpectedHash::Sha1(_)) => Self::Sha1(Sha1::new()),
            Some(ExpectedHash::Sha512(_)) => Self::Sha512(Sha512::new()),
            None => Self::None,
        }
    }

    fn update(&mut self, bytes: &[u8]) {
        match self {
            Self::None => {}
            Self::Sha1(h) => h.update(bytes),
            Self::Sha512(h) => h.update(bytes),
        }
    }

    fn finalize_hex(self) -> Option<String> {
        match self {
            Self::None => None,
            Self::Sha1(h) => Some(hex::encode(h.finalize())),
            Self::Sha512(h) => Some(hex::encode(h.finalize())),
        }
    }
}

async fn try_download_once(http: &reqwest::Client, task: &DownloadTask) -> Result<u64> {
    let resp = http
        .get(&task.url)
        .send()
        .await
        .map_err(|source| LauncherError::Http {
            context: format!("download {}", task.url),
            source,
        })?;

    if !resp.status().is_success() {
        let status = resp.status().as_u16();
        let body = resp.text().await.unwrap_or_default();
        return Err(LauncherError::ApiStatus {
            context: format!("download {}", task.url),
            status,
            body,
        });
    }

    let part_path = task.dest.with_extension(format!(
        "{}.part",
        task.dest
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("tmp")
    ));

    let mut file = tokio::fs::File::create(&part_path)
        .await
        .map_err(|source| LauncherError::Io {
            path: part_path.display().to_string(),
            source,
        })?;

    let mut hasher = StreamHasher::from_expected(task.hash.as_ref());
    let mut written: u64 = 0;
    let mut stream = resp.bytes_stream();

    while let Some(chunk) = stream.next().await {
        let data = chunk.map_err(|source| LauncherError::Http {
            context: format!("stream {}", task.url),
            source,
        })?;
        hasher.update(&data);
        written += data.len() as u64;
        file.write_all(&data)
            .await
            .map_err(|source| LauncherError::Io {
                path: part_path.display().to_string(),
                source,
            })?;
    }

    file.flush().await.map_err(|source| LauncherError::Io {
        path: part_path.display().to_string(),
        source,
    })?;
    drop(file);

    if let (Some(expected), Some(actual)) = (task.hash.as_ref(), hasher.finalize_hex())
        && !actual.eq_ignore_ascii_case(expected.expected_hex())
    {
        let _ = tokio::fs::remove_file(&part_path).await;
        return Err(LauncherError::HashMismatch {
            algorithm: expected.algorithm(),
            path: task.dest.display().to_string(),
            expected: expected.expected_hex().to_string(),
            actual,
        });
    }

    if task.dest.exists() {
        let _ = tokio::fs::remove_file(&task.dest).await;
    }
    tokio::fs::rename(&part_path, &task.dest)
        .await
        .map_err(|source| LauncherError::Io {
            path: task.dest.display().to_string(),
            source,
        })?;

    Ok(written)
}
