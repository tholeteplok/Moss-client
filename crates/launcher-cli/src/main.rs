use std::path::PathBuf;
use std::sync::Arc;

use clap::{Parser, Subcommand};
use launcher_core::auth::AuthService;
use launcher_core::launch::{LaunchRequest, prepare_and_launch};
use launcher_core::manifest::{MojangManifestClient, is_version_in_supported_range};
use launcher_core::{EventSink, ProgressEvent, build_http_client};
use launcher_platform::paths::MossPaths;

#[derive(Debug, Parser)]
#[command(
    name = "moss-cli",
    about = "Moss Client Phase 1 MVP CLI Launcher (Rust + Fabric)"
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
        Commands::Launch {
            mc_version,
            fabric_loader,
            use_system_java,
            max_ram_mb,
            concurrency,
        } => {
            let mut req = LaunchRequest::new(mc_version);
            req.fabric_loader = fabric_loader;
            req.allow_system_java = use_system_java;
            req.max_memory_override_mb = max_ram_mb;
            req.concurrency = concurrency;

            let _child = prepare_and_launch(&http, &paths, &auth, &req, &sink).await?;
        }
    }

    Ok(())
}
