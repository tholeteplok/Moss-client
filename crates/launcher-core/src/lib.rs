pub mod auth;
pub mod client_manifest;
pub mod download;
pub mod error;
pub mod events;
pub mod launch;
pub mod manifest;
pub mod sync;

pub use error::{LauncherError, Result};
pub use events::{EventSink, ProgressEvent, noop_sink};

/// Membuat HTTP client `rustls` ringan dengan timeout masuk akal.
pub fn build_http_client() -> Result<reqwest::Client> {
    reqwest::Client::builder()
        .user_agent(concat!("MossClient/", env!("CARGO_PKG_VERSION")))
        .connect_timeout(std::time::Duration::from_secs(15))
        .read_timeout(std::time::Duration::from_secs(60))
        .build()
        .map_err(|source| LauncherError::Http {
            context: "build HTTP client".to_string(),
            source,
        })
}
