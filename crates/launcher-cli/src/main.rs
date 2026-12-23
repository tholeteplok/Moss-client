use std::path::PathBuf;
use std::sync::Arc;

use clap::{Parser, Subcommand};
use launcher_core::auth::AuthService;
use launcher_core::client_manifest::{ManifestSource, load_verified_manifest};
use launcher_core::launch::{JvmTuningOptions, LaunchRequest, prepare_and_launch};
use launcher_core::manifest::{MojangManifestClient, is_version_in_supported_range};
use launcher_core::sync::{apply_default_preset, sync_manifest_mods};
use launcher_core::{EventSink, ProgressEvent, build_http_client};
use launcher_platform::paths::MossPaths;

#[derive(Debug, Parser)]
#[command(
    name = "moss-cli",
    about = "Moss Client CLI Launcher (Fase 1 + Fase 2: Auth, Manifest Ed25519, Delta Sync, Preset Vega 6)"
)]
struct Cli {
    /// Override direktori data (default: %APPDATA%\MossClient\)
    #[arg(long, global = true)]
    data_dir: Option<PathBuf>,

    /// Microsoft Entra ID Client ID (atau set env MOSS_MSA_CLIENT_ID)
    #[arg(long, global = true, env = "MOSS_MSA_CLIENT_ID", default_value = "")]
    client_id: String,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// Kelola autentikasi akun Microsoft resmi
    Auth {
        #[command(subcommand)]
        action: AuthAction,
    },
    /// Kelola & lihat daftar versi Minecraft (1.21.11 – 26.3)
    Versions {
        #[command(subcommand)]
        action: VersionsAction,
    },
    /// Verifikasi manifest Ed25519, jalankan delta sync mods, dan terapkan preset vega6-default tanpa launch
    Sync {
        #[arg(long)]
        mc_version: String,

        /// Direktori manifest lokal (berisi versions-index.json & <ver>/manifest.json)
        #[arg(long, conflicts_with = "manifest_url")]
        manifest_dir: Option<PathBuf>,

        /// URL dasar manifest remote (berisi versions-index.json & <ver>/manifest.json)
        #[arg(long, env = "MOSS_MANIFEST_URL", conflicts_with = "manifest_dir")]
        manifest_url: Option<String>,

        /// Public key Ed25519 (Base64 atau Hex) untuk verifikasi manifest
        #[arg(long, env = "MOSS_MANIFEST_PUBKEY")]
        public_key: Option<String>,

        /// Mod opt-in yang ingin diaktifkan (bisa diulang, mis. --opt-in iris)
        #[arg(long = "opt-in")]
        opt_in_mods: Vec<String>,

        /// Lewati injeksi preset vega6-default
        #[arg(long, default_value_t = false)]
        no_preset: bool,

        /// Jumlah koneksi download paralel (1–16)
        #[arg(long, default_value_t = 10)]
        concurrency: usize,
    },
    /// Sinkronkan dan luncurkan Minecraft dengan Fabric Loader
    Launch {
        /// Versi target Minecraft (contoh: 1.21.11 atau 26.3)
        #[arg(long)]
        mc_version: String,

        /// Pin versi Fabric Loader tertentu (default: stable terbaru)
        #[arg(long)]
        fabric_loader: Option<String>,

        /// Izinkan fallback ke JDK sistem bila runtime terkelola belum ada
        #[arg(long, default_value_t = false)]
        use_system_java: bool,

        /// Override alokasi RAM maksimum (MB), tetap di-clamp aman
        #[arg(long)]
        max_ram_mb: Option<u64>,

        /// Jumlah koneksi download paralel (1–16)
        #[arg(long, default_value_t = 10)]
        concurrency: usize,

        /// Direktori manifest lokal (opsional untuk bundled Sodium stack)
        #[arg(long, conflicts_with = "manifest_url")]
        manifest_dir: Option<PathBuf>,

        /// URL dasar manifest remote (opsional untuk bundled Sodium stack)
        #[arg(long, env = "MOSS_MANIFEST_URL", conflicts_with = "manifest_dir")]
        manifest_url: Option<String>,

        /// Public key Ed25519 (Base64 atau Hex)
        #[arg(long, env = "MOSS_MANIFEST_PUBKEY")]
        public_key: Option<String>,

        /// Mod opt-in yang ingin diaktifkan (mis. --opt-in iris --opt-in c2me-fabric)
        #[arg(long = "opt-in")]
        opt_in_mods: Vec<String>,

        /// Lewati injeksi preset vega6-default
        #[arg(long, default_value_t = false)]
        no_preset: bool,

        /// Opsional: nonaktifkan pengecekan driver issue #2561 milik Sodium
        #[arg(long, default_value_t = false)]
        disable_sodium_check: bool,

        /// Opsional eksperimental Java 25+: aktifkan -XX:+UseCompactObjectHeaders
        #[arg(long, default_value_t = false)]
        compact_object_headers: bool,
    },
}

#[derive(Debug, Subcommand)]
enum AuthAction {
    /// Login interaktif memakai Microsoft OAuth 2.0 Device Code
    Login,
    /// Tampilkan status akun Microsoft resmi yang tersimpan
    Status,
    /// Hapus sesi & token DPAPI akun aktif (atau UUID tertentu)
    Logout {
        #[arg(long)]
        uuid: Option<String>,
    },
}

#[derive(Debug, Subcommand)]
enum VersionsAction {
    /// Ambil daftar versi resmi Mojang dalam rentang Moss Client (1.21.11 – 26.3)
    List,
}

fn resolve_manifest_source(
    manifest_dir: Option<PathBuf>,
    manifest_url: Option<String>,
) -> Option<ManifestSource> {
    if let Some(dir) = manifest_dir {
        Some(ManifestSource::LocalDir(dir))
    } else {
        manifest_url.map(ManifestSource::RemoteBaseUrl)
    }
}

fn console_event_sink() -> EventSink {
    Arc::new(|event| match event {
        ProgressEvent::Status(msg) => println!("[status] {msg}"),
        ProgressEvent::DeviceCodePrompt {
            verification_uri,
            user_code,
            message,
        } => {
            println!("\n=== LOGIN MICROSOFT ===");
            if !message.is_empty() {
                println!("{message}");
            } else {
                println!("Buka {verification_uri} dan masukkan kode: {user_code}");
            }
            println!("=======================\n");
        }
        ProgressEvent::DownloadProgress {
            stage,
            completed,
            total,
            bytes_downloaded,
        } => {
            let mib = bytes_downloaded as f64 / (1024.0 * 1024.0);
            println!("[download:{stage}] {completed}/{total} ({mib:.2} MiB diunduh)");
        }
        ProgressEvent::RuntimeInstalling {
            java_major,
            source_url,
        } => {
            println!("[runtime] Mengunduh Eclipse Temurin JRE {java_major} dari {source_url}");
        }
        ProgressEvent::Launched {
            mc_version,
            java_major,
            pid,
        } => {
            println!(
                "[launched] Minecraft {mc_version} (Java {java_major}) berjalan dengan PID {pid}"
            );
        }
    })
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    if let Err(err) = run().await {
        eprintln!("Error: {err}");
        std::process::exit(1);
    }
}

async fn run() -> Result<(), Box<dyn std::error::Error>> {
    let cli = Cli::parse();
    let paths = match cli.data_dir {
        Some(dir) => MossPaths::from_root(dir),
        None => MossPaths::default_windows()?,
    };
    let http = build_http_client()?;
    let auth = AuthService::new(http.clone(), paths.clone(), cli.client_id);
    let sink = console_event_sink();

    match cli.command {
        Commands::Auth { action } => match action {
            AuthAction::Login => {
                let session = auth.login(&sink).await?;
                println!(
                    "Login berhasil: {} (UUID: {}, token berakhir: {})",
                    session.username, session.uuid, session.mc_expires_at
                );
            }
            AuthAction::Status => {
                let index = auth.list_accounts()?;
                if index.accounts.is_empty() {
                    println!("Belum ada akun Microsoft tersimpan.");
                } else {
                    for acc in &index.accounts {
                        let active = index.active_uuid.as_deref() == Some(acc.uuid.as_str());
                        println!(
                            "{} {} ({}) — expires {}",
                            if active { "*" } else { " " },
                            acc.username,
                            acc.uuid,
                            acc.mc_expires_at
                        );
                    }
                }
            }
            AuthAction::Logout { uuid } => {
                auth.logout(uuid.as_deref())?;
                println!("Logout selesai; token DPAPI terkait telah dihapus.");
            }
        },
        Commands::Versions { action } => match action {
            VersionsAction::List => {
                let client = MojangManifestClient::new(http);
                let cache = paths.versions_cache_dir().join("version_manifest_v2.json");
                let manifest = client.fetch_manifest(&cache).await?;
                let supported: Vec<_> = manifest
                    .versions
                    .iter()
                    .filter(|v| v.kind == "release" && is_version_in_supported_range(&v.id))
                    .collect();

                if supported.is_empty() {
                    println!("Tidak ada versi release dalam rentang 1.21.11 – 26.3 ditemukan.");
                } else {
                    println!("Versi release didukung ({} ditemukan):", supported.len());
                    for v in supported {
                        println!("  - {:<10} (rilis {})", v.id, v.release_time);
                    }
                }
            }
        },
        Commands::Sync {
            mc_version,
            manifest_dir,
            manifest_url,
            public_key,
            opt_in_mods,
            no_preset,
            concurrency,
        } => {
            let source = resolve_manifest_source(manifest_dir, manifest_url)
                .ok_or("harus menentukan --manifest-dir atau --manifest-url")?;
            paths.ensure_version_dirs(&mc_version)?;

            let (_index, manifest) =
                load_verified_manifest(&http, &source, &mc_version, public_key.as_deref()).await?;
            let ver_dir = paths.version_dir(&mc_version)?;

            let mod_report =
                sync_manifest_mods(&http, &ver_dir, &manifest, &opt_in_mods, concurrency, &sink)
                    .await?;
            println!(
                "[sync] {mc_version}: {} diunduh, {} up-to-date, {} usang dihapus",
                mod_report.downloaded.len(),
                mod_report.skipped.len(),
                mod_report.removed.len()
            );

            if !no_preset {
                let preset_report =
                    apply_default_preset(&ver_dir, manifest.presets_version, None)?;
                println!(
                    "[preset] ditulis: {}, dipertahankan: {}",
                    preset_report.written.len(),
                    preset_report.skipped_existing.len()
                );
            }
        }
        Commands::Launch {
            mc_version,
            fabric_loader,
            use_system_java,
            max_ram_mb,
            concurrency,
            manifest_dir,
            manifest_url,
            public_key,
            opt_in_mods,
            no_preset,
            disable_sodium_check,
            compact_object_headers,
        } => {
            let mut req = LaunchRequest::new(mc_version);
            req.fabric_loader = fabric_loader;
            req.allow_system_java = use_system_java;
            req.max_memory_override_mb = max_ram_mb;
            req.concurrency = concurrency;
            req.manifest_source = resolve_manifest_source(manifest_dir, manifest_url);
            req.manifest_public_key = public_key;
            req.opt_in_mods = opt_in_mods;
            req.apply_preset = !no_preset;
            req.jvm_tuning = JvmTuningOptions {
                disable_sodium_issue2561_check: disable_sodium_check,
                use_compact_object_headers: compact_object_headers,
            };

            let _child = prepare_and_launch(&http, &paths, &auth, &req, &sink).await?;
        }
    }

    Ok(())
}
