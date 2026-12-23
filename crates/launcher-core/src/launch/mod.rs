pub mod jvm_args;
pub mod natives;

use std::path::PathBuf;
use std::process::Child;

use launcher_platform::memory::{compute_safe_memory, query_system_memory};
use launcher_platform::paths::MossPaths;
use launcher_platform::process::{LaunchSpec, spawn_minecraft};

use crate::auth::AuthService;
use crate::client_manifest::{ManifestSource, load_verified_manifest};
use crate::download::runtime::ensure_java_runtime;
use crate::download::{
    DEFAULT_CONCURRENCY, DownloadTask, ExpectedHash, download_batch, download_single_with_retry,
};
use crate::error::{LauncherError, Result};
use crate::events::{EventSink, ProgressEvent};
use crate::manifest::mojang::MOJANG_RESOURCES_BASE;
use crate::manifest::{FabricMetaClient, MojangManifestClient, merge_fabric_over_mojang};
use crate::sync::{DEFAULT_PRESETS_VERSION, apply_default_preset, sync_manifest_mods};

pub use jvm_args::JvmTuningOptions;

#[derive(Debug, Clone)]
pub struct LaunchRequest {
    pub mc_version: String,
    pub fabric_loader: Option<String>,
    pub allow_system_java: bool,
    pub max_memory_override_mb: Option<u64>,
    pub concurrency: usize,
    pub manifest_source: Option<ManifestSource>,
    pub manifest_public_key: Option<String>,
    pub opt_in_mods: Vec<String>,
    pub apply_preset: bool,
    pub preset_dir_override: Option<PathBuf>,
    pub jvm_tuning: JvmTuningOptions,
}

impl LaunchRequest {
    pub fn new(mc_version: impl Into<String>) -> Self {
        Self {
            mc_version: mc_version.into(),
            fabric_loader: None,
            allow_system_java: false,
            max_memory_override_mb: None,
            concurrency: DEFAULT_CONCURRENCY,
            manifest_source: None,
            manifest_public_key: None,
            opt_in_mods: Vec::new(),
            apply_preset: true,
            preset_dir_override: None,
            jvm_tuning: JvmTuningOptions::default(),
        }
    }
}

/// Orkestrasi penuh Fase 1 + Fase 2:
/// 1. Validasi sesi Microsoft resmi + hard entitlement check (+ silent refresh).
/// 2. Opsional: muat & verifikasi Ed25519 manifest client (`versions-index.json` + `<ver>/manifest.json`).
/// 3. Fetch manifest Mojang + Fabric Loader + merge profil + deteksi `java_major`.
/// 4. Siapkan runtime Java (`shared/runtimes/java-<major>` atau fallback sistem).
/// 5. Unduh paralel (Semaphore 8–12) client jar, libraries, natives, dan assets (SHA-1 streaming).
/// 6. Delta sync bundled mods per versi (SHA-512 streaming + prune stale managed jar).
/// 7. Terapkan preset `vega6-default` secara write-once (tidak menimpa config user).
/// 8. Ekstrak natives terisolasi & spawn `javaw.exe` dengan heap clamping + G1GC 4-core.
pub async fn prepare_and_launch(
    http: &reqwest::Client,
    paths: &MossPaths,
    auth: &AuthService,
    req: &LaunchRequest,
    on_event: &EventSink,
) -> Result<Child> {
    paths.ensure_version_dirs(&req.mc_version)?;

    let session = auth.ensure_active_session(on_event).await?;

    // Verifikasi & muat client manifest terpisah per versi (bila dikonfigurasi)
    let client_manifest = if let Some(source) = &req.manifest_source {
        on_event(ProgressEvent::Status(format!(
            "Memverifikasi manifest Moss Client (Ed25519) untuk {}...",
            req.mc_version
        )));
        let (_index, manifest) = load_verified_manifest(
            http,
            source,
            &req.mc_version,
            req.manifest_public_key.as_deref(),
        )
        .await?;
        Some(manifest)
    } else {
        None
    };

    on_event(ProgressEvent::Status(format!(
        "Mengambil manifest Mojang & Fabric untuk {}...",
        req.mc_version
    )));
    let mojang_client = MojangManifestClient::new(http.clone());
    let fabric_client = FabricMetaClient::new(http.clone());

    let manifest_cache = paths.versions_cache_dir().join("version_manifest_v2.json");
    let manifest = mojang_client.fetch_manifest(&manifest_cache).await?;
    let summary = manifest
        .versions
        .iter()
        .find(|v| v.id == req.mc_version)
        .ok_or_else(|| LauncherError::VersionNotFound(req.mc_version.clone()))?;

    let meta_cache = paths
        .versions_cache_dir()
        .join(&req.mc_version)
        .join(format!("{}.json", req.mc_version));
    let mojang_meta = mojang_client
        .fetch_version_metadata(summary, &meta_cache)
        .await?;

    let pinned_loader = req
        .fabric_loader
        .as_deref()
        .or_else(|| client_manifest.as_ref().map(|m| m.loader.version.as_str()));
    let loader_ver = fabric_client
        .resolve_loader_version(&req.mc_version, pinned_loader)
        .await?;
    let fabric_cache = paths
        .versions_cache_dir()
        .join(&req.mc_version)
        .join(format!("fabric-{loader_ver}.json"));
    let fabric_profile = fabric_client
        .fetch_profile(&req.mc_version, &loader_ver, &fabric_cache)
        .await?;

    let merged = merge_fabric_over_mojang(&mojang_meta, &fabric_profile, "windows", "x86_64")?;

    on_event(ProgressEvent::Status(format!(
        "Memeriksa runtime Java {} untuk Minecraft {}...",
        merged.java_major, merged.mc_version
    )));
    let java_exe = ensure_java_runtime(
        http,
        paths,
        merged.java_major,
        req.allow_system_java,
        on_event,
    )
    .await?;

    // Download client jar
    let client_jar = paths.client_jar(&merged.mc_version)?;
    on_event(ProgressEvent::Status(
        "Memverifikasi client jar...".to_string(),
    ));
    download_single_with_retry(
        http,
        &DownloadTask {
            url: merged.client_jar_url.clone(),
            dest: client_jar,
            hash: merged.client_jar_sha1.clone().map(ExpectedHash::Sha1),
            size: merged.client_jar_size,
        },
    )
    .await?;

    // Download libraries + natives
    let lib_tasks: Vec<DownloadTask> = merged
        .libraries
        .iter()
        .map(|lib| DownloadTask {
            url: lib.url.clone(),
            dest: paths.libraries_dir().join(&lib.rel_path),
            hash: lib.sha1.clone().map(ExpectedHash::Sha1),
            size: lib.size,
        })
        .collect();
    download_batch(http, "libraries", lib_tasks, req.concurrency, on_event).await?;

    // Download asset index & objects
    let index_cache = paths
        .assets_indexes_dir()
        .join(format!("{}.json", merged.asset_index.id));
    let asset_index = mojang_client
        .fetch_asset_index(&merged.asset_index, &index_cache)
        .await?;

    let asset_tasks: Vec<DownloadTask> = asset_index
        .objects
        .values()
        .map(|obj| {
            let prefix = &obj.hash[..2.min(obj.hash.len())];
            DownloadTask {
                url: format!("{MOJANG_RESOURCES_BASE}/{prefix}/{}", obj.hash),
                dest: paths.assets_objects_dir().join(prefix).join(&obj.hash),
                hash: Some(ExpectedHash::Sha1(obj.hash.clone())),
                size: Some(obj.size),
            }
        })
        .collect();
    download_batch(http, "assets", asset_tasks, req.concurrency, on_event).await?;

    let game_dir = paths.version_dir(&merged.mc_version)?;

    // Delta sync bundel mod khusus versi ini (SHA-512)
    if let Some(cm) = &client_manifest {
        on_event(ProgressEvent::Status(format!(
            "Sinkronisasi delta modpack {}...",
            merged.mc_version
        )));
        let sync_report = sync_manifest_mods(
            http,
            &game_dir,
            cm,
            &req.opt_in_mods,
            req.concurrency,
            on_event,
        )
        .await?;
        on_event(ProgressEvent::Status(format!(
            "Mod sync selesai: {} diunduh, {} up-to-date, {} usang dihapus",
            sync_report.downloaded.len(),
            sync_report.skipped.len(),
            sync_report.removed.len()
        )));
    }

    // Injeksi preset awal vega6-default (write-once, aman untuk setting manual user)
    if req.apply_preset {
        let presets_ver = client_manifest
            .as_ref()
            .map(|m| m.presets_version)
            .unwrap_or(DEFAULT_PRESETS_VERSION);
        let preset_report =
            apply_default_preset(&game_dir, presets_ver, req.preset_dir_override.as_deref())?;
        if !preset_report.written.is_empty() {
            on_event(ProgressEvent::Status(format!(
                "Preset vega6-default diterapkan: {}",
                preset_report.written.join(", ")
            )));
        }
    }

    // Ekstrak natives terisolasi per versi
    let natives_dir = paths.natives_dir(&merged.mc_version)?;
    let libs_dir = paths.libraries_dir();
    let libs_clone = merged.libraries.clone();
    tokio::task::spawn_blocking(move || natives::extract_natives(&libs_dir, &natives_dir, &libs_clone))
        .await
        .map_err(|e| LauncherError::Zip {
            path: "natives".to_string(),
            reason: e.to_string(),
        })??;

    // Hitung batas memori aman
    let mem_snapshot = query_system_memory()?;
    let memory_plan = compute_safe_memory(
        mem_snapshot.total_mb,
        mem_snapshot.available_mb,
        req.max_memory_override_mb,
    );

    let args = jvm_args::build_launch_args(&jvm_args::JvmArgsContext {
        paths,
        profile: &merged,
        session: &session,
        memory: memory_plan,
        tuning: req.jvm_tuning,
        target_os: "windows",
        target_arch: "x86_64",
    })?;

    let child = spawn_minecraft(&LaunchSpec {
        java_executable: java_exe,
        working_dir: game_dir,
        args,
    })?;

    on_event(ProgressEvent::Launched {
        mc_version: merged.mc_version,
        java_major: merged.java_major,
        pid: child.id(),
    });

    Ok(child)
}
