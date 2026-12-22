pub mod jvm_args;
pub mod natives;

use std::process::Child;

use launcher_platform::memory::{compute_safe_memory, query_system_memory};
use launcher_platform::paths::MossPaths;
use launcher_platform::process::{LaunchSpec, spawn_minecraft};

use crate::auth::AuthService;
use crate::download::runtime::ensure_java_runtime;
use crate::download::{DEFAULT_CONCURRENCY, DownloadTask, download_batch, download_single_with_retry};
use crate::error::{LauncherError, Result};
use crate::events::{EventSink, ProgressEvent};
use crate::manifest::mojang::MOJANG_RESOURCES_BASE;
use crate::manifest::{FabricMetaClient, MojangManifestClient, merge_fabric_over_mojang};

#[derive(Debug, Clone)]
pub struct LaunchRequest {
    pub mc_version: String,
    pub fabric_loader: Option<String>,
    pub allow_system_java: bool,
    pub max_memory_override_mb: Option<u64>,
    pub concurrency: usize,
}

impl LaunchRequest {
    pub fn new(mc_version: impl Into<String>) -> Self {
        Self {
            mc_version: mc_version.into(),
            fabric_loader: None,
            allow_system_java: false,
            max_memory_override_mb: None,
            concurrency: DEFAULT_CONCURRENCY,
        }
    }
}

/// Orkestrasi penuh Fase 1:
/// 1. Validasi sesi Microsoft resmi + hard entitlement check (+ silent refresh).
/// 2. Fetch manifest Mojang + Fabric Loader + merge profil + deteksi `java_major`.
/// 3. Siapkan runtime Java (`shared/runtimes/java-<major>` atau fallback sistem).
/// 4. Unduh paralel (Semaphore 8–12) client jar, libraries, natives, dan assets (SHA-1 streaming).
/// 5. Ekstrak natives terisolasi ke `versions/<ver>/natives/`.
/// 6. Spawn `javaw.exe` dengan heap clamping aman.
pub async fn prepare_and_launch(
    http: &reqwest::Client,
    paths: &MossPaths,
    auth: &AuthService,
    req: &LaunchRequest,
    on_event: &EventSink,
) -> Result<Child> {
    paths.ensure_version_dirs(&req.mc_version)?;

    let session = auth.ensure_active_session(on_event).await?;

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

    let loader_ver = fabric_client
        .resolve_loader_version(&req.mc_version, req.fabric_loader.as_deref())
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
    on_event(ProgressEvent::Status("Memverifikasi client jar...".to_string()));
    download_single_with_retry(
        http,
        &DownloadTask {
            url: merged.client_jar_url.clone(),
            dest: client_jar,
            sha1: merged.client_jar_sha1.clone(),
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
            sha1: lib.sha1.clone(),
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
                sha1: Some(obj.hash.clone()),
                size: Some(obj.size),
            }
        })
        .collect();
    download_batch(http, "assets", asset_tasks, req.concurrency, on_event).await?;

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
        target_os: "windows",
        target_arch: "x86_64",
    })?;

    let game_dir = paths.version_dir(&merged.mc_version)?;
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
