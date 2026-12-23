use std::path::PathBuf;

use launcher_core::auth::AuthService;
use launcher_core::auth::session::AccountMeta;
use launcher_core::build_http_client;
use launcher_core::client_manifest::ManifestSource;
use launcher_core::events::ProgressEvent;
use launcher_core::launch::{JvmTuningOptions, LaunchRequest, prepare_and_launch};
use launcher_core::manifest::{MojangManifestClient, is_version_in_supported_range};
use launcher_platform::gpu::primary_amd_warning;
use launcher_platform::paths::MossPaths;

use crate::config::UiSettings;
use crate::splash::SplashCache;

pub const DEFAULT_VERSION_LIST: &[&str] = &["1.21.11", "26.1", "26.1.1", "26.1.2", "26.2", "26.3"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavTab {
    Home,
    Versions,
    Mods,
    Settings,
}

#[derive(Debug, Clone)]
pub struct VersionItem {
    pub mc_version: String,
    pub release_time: String,
    pub java_major_hint: u32,
}

#[derive(Debug, Clone)]
pub struct DeviceCodeState {
    pub verification_uri: String,
    pub user_code: String,
}

#[derive(Debug, Clone)]
pub struct LaunchedInfo {
    pub mc_version: String,
    pub java_major: u32,
    pub pid: u32,
    pub version_dir: PathBuf,
}

#[derive(Debug, Clone)]
pub enum Message {
    SelectTab(NavTab),
    SelectVersion(String),
    ToggleAccountMenu,
    DismissGpuWarning,
    DismissError,
    StartLogin,
    LoginDeviceCode(DeviceCodeState),
    LoginFinished(Result<AccountMeta, String>),
    Logout,
    VersionsLoaded(Result<Vec<VersionItem>, String>),
    PlayPressed,
    SyncStatus(String),
    SyncProgress {
        stage: String,
        completed: usize,
        total: usize,
    },
    LaunchFinished(Result<LaunchedInfo, String>),
    // Settings mutations
    ClientIdChanged(String),
    ManifestSourceChanged(String),
    PublicKeyChanged(String),
    RamOverrideChanged(String),
    ToggleSystemJava(bool),
    ToggleOptInIris(bool),
    ToggleOptInC2me(bool),
    ToggleWatchdog(bool),
    ToggleCloseOnLaunch(bool),
    ToggleApplyPreset(bool),
    ToggleDisableSodiumCheck(bool),
    ToggleCompactObjectHeaders(bool),
    SaveSettings,
}

pub struct AppState {
    pub paths: MossPaths,
    pub settings: UiSettings,
    pub active_tab: NavTab,
    pub versions: Vec<VersionItem>,
    pub active_account: Option<AccountMeta>,
    pub account_menu_open: bool,
    pub device_code: Option<DeviceCodeState>,
    pub splash_cache: SplashCache,
    pub gpu_warning: Option<String>,
    pub error_message: Option<String>,
    pub status_line: String,
    pub is_busy: bool,
    pub is_logging_in: bool,
    pub sync_progress: Option<f32>,
    pub logs: Vec<String>,
}

impl AppState {
    pub fn boot() -> (Self, iced::Task<Message>) {
        let paths = MossPaths::default_windows()
            .unwrap_or_else(|_| MossPaths::from_root(std::env::temp_dir().join("MossClient")));
        let _ = paths.ensure_shared_dirs();
        let settings = UiSettings::load(&paths);
        let mut splash_cache = SplashCache::new(&paths);
        for &v in DEFAULT_VERSION_LIST {
            splash_cache.ensure_loaded(v);
        }

        let active_account = load_initial_account(&paths);
        let gpu_warning = primary_amd_warning();

        let versions: Vec<VersionItem> = DEFAULT_VERSION_LIST
            .iter()
            .map(|&v| VersionItem {
                mc_version: v.to_string(),
                release_time: String::new(),
                java_major_hint: if v.starts_with("26.") { 25 } else { 21 },
            })
            .collect();

        let mut state = Self {
            paths: paths.clone(),
            settings,
            active_tab: NavTab::Home,
            versions,
            active_account,
            account_menu_open: false,
            device_code: None,
            splash_cache,
            gpu_warning,
            error_message: None,
            status_line: "Siap diluncurkan".to_string(),
            is_busy: false,
            is_logging_in: false,
            sync_progress: None,
            logs: Vec::new(),
        };
        if let Some(warn) = &state.gpu_warning {
            state.push_log(format!("[gpu] {warn}"));
        }

        let load_versions_task = iced::Task::perform(fetch_mojang_versions(paths), Message::VersionsLoaded);
        (state, load_versions_task)
    }

    pub fn push_log(&mut self, line: String) {
        self.logs.push(line);
        if self.logs.len() > 80 {
            let drain = self.logs.len() - 80;
            self.logs.drain(0..drain);
        }
    }

    pub fn sync_button_label(&self) -> String {
        if let Some(p) = self.sync_progress {
            format!("SYNCING {}%", (p * 100.0).round() as u32)
        } else {
            "SYNCING...".to_string()
        }
    }

    pub fn highlighted_versions(&self) -> Vec<&VersionItem> {
        let preferred = ["1.21.11", "26.1", "26.3"];
        let mut out: Vec<&VersionItem> = preferred
            .iter()
            .filter_map(|id| self.versions.iter().find(|v| v.mc_version == *id))
            .collect();
        if out.is_empty() {
            out = self.versions.iter().take(3).collect();
        }
        // Pastikan versi aktif selalu terlihat di tumpukan kartu Home
        if !out
            .iter()
            .any(|v| v.mc_version == self.settings.selected_version)
            && let Some(selected) = self
                .versions
                .iter()
                .find(|v| v.mc_version == self.settings.selected_version)
        {
            if out.len() >= 3 {
                out.pop();
            }
            out.push(selected);
        }
        out
    }

    pub fn resolve_manifest_source(&self) -> Option<ManifestSource> {
        let raw = self.settings.manifest_source.trim();
        if raw.is_empty() {
            return None;
        }
        if raw.starts_with("http://") || raw.starts_with("https://") {
            Some(ManifestSource::RemoteBaseUrl(raw.to_string()))
        } else {
            Some(ManifestSource::LocalDir(PathBuf::from(raw)))
        }
    }
}

fn load_initial_account(paths: &MossPaths) -> Option<AccountMeta> {
    let http = build_http_client().ok()?;
    let auth = AuthService::new(http, paths.clone(), String::new());
    let index = auth.list_accounts().ok()?;
    let active_uuid = index.active_uuid?;
    index.accounts.into_iter().find(|a| a.uuid == active_uuid)
}

async fn fetch_mojang_versions(paths: MossPaths) -> Result<Vec<VersionItem>, String> {
    let http = build_http_client().map_err(|e| e.to_string())?;
    let client = MojangManifestClient::new(http);
    let cache = paths.versions_cache_dir().join("version_manifest_v2.json");
    let manifest = client.fetch_manifest(&cache).await.map_err(|e| e.to_string())?;

    let items: Vec<VersionItem> = manifest
        .versions
        .into_iter()
        .filter(|v| v.kind == "release" && is_version_in_supported_range(&v.id))
        .map(|v| {
            let java_major_hint = if v.id.starts_with("26.") { 25 } else { 21 };
            VersionItem {
                mc_version: v.id,
                release_time: v.release_time,
                java_major_hint,
            }
        })
        .collect();

    if items.is_empty() {
        return Err("Tidak ada versi release didukung ditemukan".to_string());
    }
    Ok(items)
}

pub fn build_launch_request(state: &AppState) -> LaunchRequest {
    let mut req = LaunchRequest::new(&state.settings.selected_version);
    req.allow_system_java = state.settings.allow_system_java;
    req.max_memory_override_mb = state.settings.parsed_ram_override();
    req.manifest_source = state.resolve_manifest_source();
    let pk = state.settings.manifest_public_key.trim();
    if !pk.is_empty() {
        req.manifest_public_key = Some(pk.to_string());
    }
    req.opt_in_mods = state.settings.opt_in_mod_ids();
    req.apply_preset = state.settings.apply_preset;
    req.jvm_tuning = JvmTuningOptions {
        disable_sodium_issue2561_check: state.settings.disable_sodium_check,
        use_compact_object_headers: state.settings.compact_object_headers,
    };
    req
}

pub fn map_core_event(event: ProgressEvent) -> Option<Message> {
    match event {
        ProgressEvent::Status(msg) => Some(Message::SyncStatus(msg)),
        ProgressEvent::DeviceCodePrompt {
            verification_uri,
            user_code,
            ..
        } => Some(Message::LoginDeviceCode(DeviceCodeState {
            verification_uri,
            user_code,
        })),
        ProgressEvent::DownloadProgress {
            stage,
            completed,
            total,
            ..
        } => Some(Message::SyncProgress {
            stage,
            completed,
            total,
        }),
        ProgressEvent::RuntimeInstalling { java_major, .. } => Some(Message::SyncStatus(format!(
            "Mengunduh Eclipse Temurin JRE {java_major}..."
        ))),
        ProgressEvent::Launched { .. } => None,
    }
}

pub fn run_launch_stream(
    paths: MossPaths,
    client_id: String,
    req: LaunchRequest,
) -> iced::Task<Message> {
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel::<Message>();
    let sink: launcher_core::EventSink = std::sync::Arc::new(move |ev| {
        if let Some(msg) = map_core_event(ev) {
            let _ = tx.send(msg);
        }
    });

    let launch_task = tokio::spawn(async move {
        let http = match build_http_client() {
            Ok(h) => h,
            Err(e) => return Err(e.to_string()),
        };
        let auth = AuthService::new(http.clone(), paths.clone(), client_id);
        let child = prepare_and_launch(&http, &paths, &auth, &req, &sink)
            .await
            .map_err(|e| e.to_string())?;
        let pid = child.id();
        let version_dir = paths.version_dir(&req.mc_version).map_err(|e| e.to_string())?;
        let java_major = if req.mc_version.starts_with("26.") {
            25
        } else {
            21
        };
        Ok(LaunchedInfo {
            mc_version: req.mc_version,
            java_major,
            pid,
            version_dir,
        })
    });

    let stream = futures_stream_from_channel_and_join(rx, launch_task, Message::LaunchFinished);
    iced::Task::stream(stream)
}

pub fn run_login_stream(paths: MossPaths, client_id: String) -> iced::Task<Message> {
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel::<Message>();
    let sink: launcher_core::EventSink = std::sync::Arc::new(move |ev| {
        if let Some(msg) = map_core_event(ev) {
            let _ = tx.send(msg);
        }
    });

    let login_task = tokio::spawn(async move {
        let http = match build_http_client() {
            Ok(h) => h,
            Err(e) => return Err(e.to_string()),
        };
        let auth = AuthService::new(http, paths, client_id);
        let session = auth.login(&sink).await.map_err(|e| e.to_string())?;
        Ok(AccountMeta {
            uuid: session.uuid,
            username: session.username,
            xuid: session.xuid,
            mc_expires_at: session.mc_expires_at,
            last_verified_at: chrono::Utc::now(),
        })
    });

    let stream = futures_stream_from_channel_and_join(rx, login_task, Message::LoginFinished);
    iced::Task::stream(stream)
}

/// Menjalankan `launcher-watchdog.exe` terlepas di samping `moss-launcher.exe`
/// agar proses UI bisa keluar penuh (close-on-launch).
pub fn spawn_watchdog_detached(info: &LaunchedInfo) {
    let Ok(current_exe) = std::env::current_exe() else {
        return;
    };
    let Some(dir) = current_exe.parent() else {
        return;
    };
    let watchdog = dir.join("launcher-watchdog.exe");
    if !watchdog.is_file() {
        return;
    }

    let _ = std::process::Command::new(watchdog)
        .arg("--pid")
        .arg(info.pid.to_string())
        .arg("--version-dir")
        .arg(&info.version_dir)
        .arg("--mc-version")
        .arg(&info.mc_version)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
}

/// Bridge sederhana dari mpsc event channel + JoinHandle menjadi Iced stream
/// tanpa menambah crate `async-stream` atau `tokio-stream`.
fn futures_stream_from_channel_and_join<T, F>(
    rx: tokio::sync::mpsc::UnboundedReceiver<Message>,
    handle: tokio::task::JoinHandle<Result<T, String>>,
    map_done: F,
) -> impl iced::futures::Stream<Item = Message> + Send
where
    T: Send + 'static,
    F: Fn(Result<T, String>) -> Message + Send + 'static,
{
    iced::futures::stream::unfold(
        (rx, Some(handle), map_done),
        |(mut rx, mut handle, map_done)| async move {
            loop {
                if let Ok(msg) = rx.try_recv() {
                    return Some((msg, (rx, handle, map_done)));
                }
                let h = handle.as_mut()?;
                tokio::select! {
                    maybe_msg = rx.recv() => {
                        if let Some(msg) = maybe_msg {
                            return Some((msg, (rx, handle, map_done)));
                        }
                    }
                    joined = h => {
                        handle.take();
                        let res = match joined {
                            Ok(inner) => inner,
                            Err(e) => Err(format!("worker panic: {e}")),
                        };
                        return Some((map_done(res), (rx, handle, map_done)));
                    }
                }
            }
        },
    )
}
