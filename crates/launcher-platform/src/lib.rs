pub mod gpu;
pub mod java_detect;
pub mod memory;
pub mod paths;
pub mod process;
pub mod secret_store;
pub mod win_wait;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum PlatformError {
    #[error("variabel lingkungan APPDATA tidak ditemukan")]
    MissingAppData,

    #[error("identifier tidak valid untuk path filesystem: {0}")]
    InvalidPathSegment(String),

    #[error("operasi I/O gagal pada {path}: {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },

    #[error("operasi enkripsi DPAPI gagal (Win32 error {code}): {context}")]
    Dpapi { context: &'static str, code: u32 },

    #[error("penyimpanan secret DPAPI hanya didukung di Windows")]
    UnsupportedPlatform,

    #[error("gagal membaca status memori sistem (Win32 error {0})")]
    MemoryQuery(u32),

    #[error("runtime Java {major} tidak ditemukan")]
    JavaNotFound { major: u32 },
}

pub type Result<T> = std::result::Result<T, PlatformError>;
