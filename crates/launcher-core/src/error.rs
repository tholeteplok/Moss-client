use launcher_platform::PlatformError;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum LauncherError {
    #[error(transparent)]
    Platform(#[from] PlatformError),

    #[error("kesalahan HTTP ({context}): {source}")]
    Http {
        context: String,
        #[source]
        source: reqwest::Error,
    },

    #[error("respons API gagal ({context}, HTTP {status}): {body}")]
    ApiStatus {
        context: String,
        status: u16,
        body: String,
    },

    #[error("Microsoft Entra ID client_id belum dikonfigurasi (set env MOSS_MSA_CLIENT_ID atau flag --client-id)")]
    MissingClientId,

    #[error("autentikasi Minecraft ditolak (HTTP 403 Invalid app registration): Client ID Microsoft Entra ID ini belum di-whitelist oleh Mojang/Microsoft untuk mengakses api.minecraftservices.com")]
    AppNotApproved { detail: String },

    #[error("autentikasi Xbox XSTS ditolak ({code}): {message}")]
    XstsRejected { code: u64, message: String },

    #[error("akun Microsoft ini tidak memiliki lisensi resmi Minecraft: Java Edition (hard entitlement check gagal)")]
    NotEntitled,

    #[error("profil Minecraft tidak ditemukan pada akun Microsoft ini")]
    ProfileMissing,

    #[error("device code kedaluwarsa atau ditolak pengguna: {0}")]
    DeviceCodeFailed(String),

    #[error("belum ada akun Microsoft aktif; silakan jalankan login terlebih dahulu")]
    NotAuthenticated,

    #[error("versi Minecraft tidak ditemukan di manifest Mojang: {0}")]
    VersionNotFound(String),

    #[error("versi Fabric Loader tidak ditemukan untuk Minecraft {mc_version}")]
    FabricLoaderNotFound { mc_version: String },

    #[error("format JSON/manifest tidak valid ({context}): {source}")]
    Json {
        context: String,
        #[source]
        source: serde_json::Error,
    },

    #[error("koordinat Maven tidak valid: {0}")]
    InvalidMavenCoordinate(String),

    #[error("verifikasi hash {algorithm} gagal pada {path}: expected {expected}, actual {actual}")]
    HashMismatch {
        algorithm: &'static str,
        path: String,
        expected: String,
        actual: String,
    },

    #[error("tanda tangan Ed25519 manifest tidak valid ({context}): {reason}")]
    InvalidSignature { context: String, reason: String },

    #[error("public key Ed25519 tidak valid: {0}")]
    InvalidPublicKey(String),

    #[error("manifest client tidak ditemukan pada {0}")]
    ManifestNotFound(String),

    #[error("sinkronisasi mod gagal: {0}")]
    ModSyncFailed(String),

    #[error("preset tidak dapat diterapkan: {0}")]
    PresetError(String),

    #[error("gagal mengunduh {url} setelah {attempts} percobaan: {reason}")]
    DownloadFailed {
        url: String,
        attempts: u32,
        reason: String,
    },

    #[error("kesalahan arsip zip ({path}): {reason}")]
    Zip { path: String, reason: String },

    #[error("kesalahan I/O ({path}): {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },

    #[error("gagal membuat argumen peluncuran: {0}")]
    LaunchBuild(String),
}

pub type Result<T> = std::result::Result<T, LauncherError>;
