mod builder;
mod modrinth;
mod sign;

use std::path::PathBuf;

use clap::{Parser, Subcommand};

const DEFAULT_VERSIONS: &str = "1.21.11,26.1,26.1.1,26.1.2,26.2,26.3";

#[derive(Debug, Parser)]
#[command(
    name = "manifest-tool",
    about = "Moss Client Phase 2 Manifest Builder & Ed25519 Signer"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// Buat pasangan kunci Ed25519 baru (simpan private key di LUAR git repo!)
    Keygen {
        #[arg(long)]
        out_dir: PathBuf,
        #[arg(long, default_value = "moss-manifest")]
        name: String,
    },
    /// Bangun & tanda tangani manifest per versi + versions-index.json dari Modrinth & Mojang
    Build {
        #[arg(long)]
        out_dir: PathBuf,
        #[arg(long)]
        private_key: PathBuf,
        #[arg(long, default_value = DEFAULT_VERSIONS)]
        versions: String,
        #[arg(long, default_value = "stable")]
        channel: String,
        #[arg(long, default_value_t = 1)]
        presets_version: u32,
        #[arg(long)]
        manifest_base_url: Option<String>,
        /// Direktori berisi hasil build `moss-client-mod-<ver>.jar` untuk ikut dibundel
        #[arg(long)]
        local_client_mod_dir: Option<PathBuf>,
        /// Base URL unduhan untuk artefak `moss-client-mod` (opsional)
        #[arg(long)]
        client_mod_base_url: Option<String>,
    },
    /// Verifikasi tanda tangan Ed25519 pada versions-index.json & seluruh manifest versi lokal
    Verify {
        #[arg(long)]
        manifest_dir: PathBuf,
        #[arg(long, env = "MOSS_MANIFEST_PUBKEY")]
        public_key: String,
    },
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

async fn run() -> Result<(), String> {
    let cli = Cli::parse();
    match cli.command {
        Commands::Keygen { out_dir, name } => {
            let kp = sign::generate_keypair(&out_dir, &name)?;
            if kp.inside_git_repo {
                eprintln!(
                    "PERINGATAN: Direktori '{}' berada di dalam git repository! Jangan pernah commit private key ke Git.",
                    out_dir.display()
                );
            }
            println!("Private key : {}", kp.private_path.display());
            println!("Public key  : {}", kp.public_path.display());
            println!("Pub (Base64): {}", kp.public_key_b64);
            println!("Pub (Hex)   : {}", kp.public_key_hex);
        }
        Commands::Build {
            out_dir,
            private_key,
            versions,
            channel,
            presets_version,
            manifest_base_url,
            local_client_mod_dir,
            client_mod_base_url,
        } => {
            let version_list: Vec<String> = versions
                .split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
            if version_list.is_empty() {
                return Err("daftar --versions tidak boleh kosong".to_string());
            }

            let signing_key = sign::load_signing_key(&private_key)?;
            let http = reqwest::Client::builder()
                .user_agent(concat!("MossClient-ManifestTool/", env!("CARGO_PKG_VERSION")))
                .connect_timeout(std::time::Duration::from_secs(15))
                .read_timeout(std::time::Duration::from_secs(60))
                .build()
                .map_err(|e| format!("build HTTP client gagal: {e}"))?;

            builder::build_and_sign_all(
                &http,
                &builder::BuildConfig {
                    versions: &version_list,
                    channel: &channel,
                    presets_version,
                    out_dir: &out_dir,
                    manifest_base_url: manifest_base_url.as_deref(),
                    local_client_mod_dir: local_client_mod_dir.as_deref(),
                    client_mod_base_url: client_mod_base_url.as_deref(),
                    signing_key: &signing_key,
                },
            )
            .await?;
        }
        Commands::Verify {
            manifest_dir,
            public_key,
        } => {
            let count = builder::verify_manifest_dir(&manifest_dir, &public_key)?;
            println!("OK: versions-index.json + {count} manifest versi valid (Ed25519).");
        }
    }

    Ok(())
}
