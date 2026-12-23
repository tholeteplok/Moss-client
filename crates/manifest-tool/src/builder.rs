use std::path::Path;

use chrono::Utc;
use ed25519_dalek::SigningKey;
use launcher_core::client_manifest::{
    ClientManifest, LoaderSpec, ManifestFile, RuntimeSpec, VersionIndexEntry, VersionsIndex,
    parse_public_key, verify_signed_json,
};
use launcher_core::download::verify::compute_file_sha512;
use launcher_core::manifest::{FabricMetaClient, MojangManifestClient};

use crate::modrinth::ModrinthResolver;
use crate::sign::sign_to_pretty_json;

pub struct BuildConfig<'a> {
    pub versions: &'a [String],
    pub channel: &'a str,
    pub presets_version: u32,
    pub out_dir: &'a Path,
    pub manifest_base_url: Option<&'a str>,
    pub local_client_mod_dir: Option<&'a Path>,
    pub client_mod_base_url: Option<&'a str>,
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

        let mut files = modrinth.resolve_stack_for_version(mc_ver).await?;
        if let Some(mod_dir) = cfg.local_client_mod_dir
            && let Some(entry) =
                find_and_hash_client_mod(mod_dir, mc_ver, cfg.client_mod_base_url).await?
        {
            files.push(entry);
        }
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

/// Mencari artefak `moss-client-mod-<ver>.jar` (atau `moss-client-mod-<ver>-*.jar`),
/// menghitung SHA-512 streaming, dan mengembalikan `ManifestFile` siap dibundel.
pub async fn find_and_hash_client_mod(
    mod_dir: &Path,
    mc_version: &str,
    base_url: Option<&str>,
) -> Result<Option<ManifestFile>, String> {
    let entries = std::fs::read_dir(mod_dir)
        .map_err(|e| format!("gagal membaca {}: {e}", mod_dir.display()))?;

    let exact_name = format!("moss-client-mod-{mc_version}.jar");
    let prefix = format!("moss-client-mod-{mc_version}-");

    let mut matched = None;
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if !name.ends_with(".jar") || name.ends_with("-sources.jar") || name.ends_with("-dev.jar") {
            continue;
        }
        if name == exact_name || name.starts_with(&prefix) {
            matched = Some((name, entry.path()));
            break;
        }
    }

    let Some((filename, full_path)) = matched else {
        tracing::warn!(
            mc_version,
            dir = %mod_dir.display(),
            "artefak moss-client-mod tidak ditemukan untuk versi ini"
        );
        return Ok(None);
    };

    let sha512 = compute_file_sha512(&full_path)
        .await
        .map_err(|e| e.to_string())?;
    let size = std::fs::metadata(&full_path)
        .map_err(|e| format!("gagal membaca ukuran {}: {e}", full_path.display()))?
        .len();

    let url = match base_url {
        Some(base) => format!("{}/{filename}", base.trim_end_matches('/')),
        None => format!("local://client-mod/{filename}"),
    };

    Ok(Some(ManifestFile {
        id: "mossclient".to_string(),
        path: format!("mods/{filename}"),
        url,
        sha512,
        size,
        category: "client-mod".to_string(),
        required: true,
        version: Some(env!("CARGO_PKG_VERSION").to_string()),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn finds_and_hashes_client_mod_skipping_sources_jar() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(tmp.path().join("moss-client-mod-26.3-0.1.0+26.3-sources.jar"), b"src")
            .unwrap();
        std::fs::write(tmp.path().join("moss-client-mod-26.3-0.1.0+26.3.jar"), b"mod-jar-bytes")
            .unwrap();

        let entry = find_and_hash_client_mod(
            tmp.path(),
            "26.3",
            Some("https://cdn.example.com/mods"),
        )
        .await
        .unwrap()
        .unwrap();

        assert_eq!(entry.id, "mossclient");
        assert_eq!(entry.category, "client-mod");
        assert!(entry.required);
        assert_eq!(entry.path, "mods/moss-client-mod-26.3-0.1.0+26.3.jar");
        assert_eq!(
            entry.url,
            "https://cdn.example.com/mods/moss-client-mod-26.3-0.1.0+26.3.jar"
        );
        assert_eq!(entry.size, 13);
        assert_eq!(entry.sha512.len(), 128);
    }
}
