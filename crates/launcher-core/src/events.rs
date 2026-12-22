/// Event progres & status yang dipancarkan `launcher-core` agar dapat dikonsumsi
/// baik oleh `launcher-cli` maupun `launcher-ui` (`iced`) di Fase 3 tanpa coupling UI.
#[derive(Debug, Clone)]
pub enum ProgressEvent {
    Status(String),
    DeviceCodePrompt {
        verification_uri: String,
        user_code: String,
        message: String,
    },
    DownloadProgress {
        stage: String,
        completed: usize,
        total: usize,
        bytes_downloaded: u64,
    },
    RuntimeInstalling {
        java_major: u32,
        source_url: String,
    },
    Launched {
        mc_version: String,
        java_major: u32,
        pid: u32,
    },
}

pub type EventSink = std::sync::Arc<dyn Fn(ProgressEvent) + Send + Sync>;

pub fn noop_sink() -> EventSink {
    std::sync::Arc::new(|_| {})
}
