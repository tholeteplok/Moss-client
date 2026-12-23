use std::path::Path;

use chrono::Utc;
use ed25519_dalek::SigningKey;
use launcher_core::client_manifest::{
    ClientManifest, LoaderSpec, RuntimeSpec, VersionIndexEntry, VersionsIndex,
    parse_public_key, verify_signed_json,
};
use launcher_core::manifest::{FabricMetaClient, MojangManifestClient};

use crate::modrinth::ModrinthResolver;
use crate::sign::sign_to_pretty_json;

pub struct BuildConfig<'a> {
    pub versions: &'a [String],
    pub channel: &'a str,
    pub presets_version: u32,
    pub out_dir: &'a Path,
    pub manifest_base_url: Option<&'a str>,
    pub signing_key: &'a SigningKey,
}

/// Menghasilkan `manifest.json` per versi + `versions-index.json` yang semuanya ditandatangani Ed25519.
pub async fn build_and_sign_all(
    http: &reqwest::Client,
    cfg: &BuildConfig<'_>,
) -> Result<VersionsIndex, String> {
    std::fs::create_dir_all(cfg.out_dir)
        .map_err(|e| format!("gagal membuat {}: {e}", cfg.out_dir.display()))?;

    let mojang_client = MojangManifestClient::new(http.clone());
    let fabric_client = FabricMetaClient::new(http.clone());
    let modrinth = ModrinthResolver::new(http.clone());

    let cache_dir = std::env::temp_dir().join("moss-manifest-tool-cache");
    let mojang_manifest = mojang_client
        .fetch_manifest(&cache_dir.join("version_manifest_v2.json"))
        .await
        .map_err(|e| e.to_string())?;

    let mut index_entries = Vec::new();

    for mc_ver in cfg.versions {
        let summary = mojang_manifest
            .versions
            .iter()
            .find(|v| v.id == *mc_ver)
            .ok_or_else(|| format!("versi Minecraft '{mc_ver}' tidak ditemukan di manifest Mojang"))?;

        let meta = mojang_client
            .fetch_version_metadata(summary, &cache_dir.join(format!("{mc_ver}.json")))
            .await
            .map_err(|e| e.to_string())?;

        let java_major = meta
            .java_version
            .as_ref()
            .map(|j| j.major_version)
            .unwrap_or(21);

        let loader_ver = fabric_client
            .resolve_loader_version(mc_ver, None)
            .await
            .map_err(|e| e.to_string())?;

        let files = modrinth.resolve_stack_for_version(mc_ver).await?;
        let required_count = files.iter().filter(|f| f.required).count();
        let opt_in_count = files.len() - required_count;

        let manifest = ClientManifest {
            schema_version: 1,
            channel: cfg.channel.to_string(),
            minecraft_version: mc_ver.clone(),
            loader: LoaderSpec {
                kind: "fabric".to_string(),
                version: loader_ver.clone(),
            },
            runtime: RuntimeSpec {
                java_major,
                distribution: "temurin".to_string(),
            },
            files,
            presets_version: cfg.presets_version,
            signature_ed25519: None,
        };

        let ver_dir = cfg.out_dir.join(mc_ver);
        std::fs::create_dir_all(&ver_dir)
            .map_err(|e| format!("gagal membuat {}: {e}", ver_dir.display()))?;
        let signed_manifest = sign_to_pretty_json(&manifest, cfg.signing_key)?;
        let out_file = ver_dir.join("manifest.json");
        std::fs::write(&out_file, signed_manifest)
            .map_err(|e| format!("gagal menulis {}: {e}", out_file.display()))?;

        let manifest_ref = match cfg.manifest_base_url {
            Some(base) => format!("{}/{mc_ver}/manifest.json", base.trim_end_matches('/')),
            None => format!("{mc_ver}/manifest.json"),
        };

        println!(
            "[built] {mc_ver} (Java {java_major}, Fabric {loader_ver}) — {required_count} required + {opt_in_count} opt-in"
        );

        index_entries.push(VersionIndexEntry {
            minecraft_version: mc_ver.clone(),
            java_major,
            loader_version: loader_ver,
            manifest: manifest_ref,
        });
    }

    let index = VersionsIndex {
        schema_version: 1,
        channel: cfg.channel.to_string(),
        generated_at: Utc::now().to_rfc3339(),
        versions: index_entries,
        signature_ed25519: None,
    };

    let signed_index = sign_to_pretty_json(&index, cfg.signing_key)?;
    let index_path = cfg.out_dir.join("versions-index.json");
    std::fs::write(&index_path, signed_index)
        .map_err(|e| format!("gagal menulis {}: {e}", index_path.display()))?;

    println!("[signed] {}", index_path.display());
    Ok(index)
}

/// Memverifikasi `versions-index.json` beserta seluruh `<ver>/manifest.json` lokal terhadap public key.
pub fn verify_manifest_dir(manifest_dir: &Path, public_key_encoded: &str) -> Result<usize, String> {
    let pk = parse_public_key(public_key_encoded).map_err(|e| e.to_string())?;
    let index_path = manifest_dir.join("versions-index.json");
    let index_raw = std::fs::read_to_string(&index_path)
        .map_err(|e| format!("gagal membaca {}: {e}", index_path.display()))?;

    verify_signed_json(&index_raw, &pk, "versions-index.json").map_err(|e| e.to_string())?;
    let index: VersionsIndex =
        serde_json::from_str(&index_raw).map_err(|e| format!("parse versions-index.json: {e}"))?;

    let mut verified_count = 0usize;
    for entry in &index.versions {
        let local_rel = format!("{}/manifest.json", entry.minecraft_version);
        let path = manifest_dir.join(&local_rel);
        let raw = std::fs::read_to_string(&path)
            .map_err(|e| format!("gagal membaca {}: {e}", path.display()))?;
        verify_signed_json(&raw, &pk, &local_rel).map_err(|e| e.to_string())?;
        verified_count += 1;
    }

    Ok(verified_count)
}
