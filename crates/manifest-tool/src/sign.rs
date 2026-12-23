use std::path::Path;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use ed25519_dalek::{Signer, SigningKey};
use launcher_core::client_manifest::{SIGNATURE_FIELD, canonical_unsigned_bytes};
use rand::RngCore;
use rand::rngs::OsRng;
use serde::Serialize;
use serde_json::Value;

pub struct GeneratedKeypair {
    pub private_path: std::path::PathBuf,
    pub public_path: std::path::PathBuf,
    pub public_key_b64: String,
    pub public_key_hex: String,
    pub inside_git_repo: bool,
}

/// Menghasilkan keypair Ed25519 baru untuk menandatangani manifest Moss Client.
pub fn generate_keypair(out_dir: &Path, name: &str) -> Result<GeneratedKeypair, String> {
    std::fs::create_dir_all(out_dir).map_err(|e| format!("gagal membuat {}: {e}", out_dir.display()))?;
    let inside_git_repo = is_inside_git_repo(out_dir);

    let mut secret_bytes = [0u8; 32];
    OsRng.fill_bytes(&mut secret_bytes);
    let signing_key = SigningKey::from_bytes(&secret_bytes);
    let verifying_key = signing_key.verifying_key();

    let priv_b64 = BASE64.encode(signing_key.to_bytes());
    let pub_b64 = BASE64.encode(verifying_key.to_bytes());
    let pub_hex = hex::encode(verifying_key.to_bytes());

    let private_path = out_dir.join(format!("{name}.ed25519"));
    let public_path = out_dir.join(format!("{name}.pub"));

    std::fs::write(&private_path, format!("{priv_b64}\n"))
        .map_err(|e| format!("gagal menulis {}: {e}", private_path.display()))?;
    std::fs::write(&public_path, format!("{pub_b64}\n"))
        .map_err(|e| format!("gagal menulis {}: {e}", public_path.display()))?;

    Ok(GeneratedKeypair {
        private_path,
        public_path,
        public_key_b64: pub_b64,
        public_key_hex: pub_hex,
        inside_git_repo,
    })
}

/// Memuat private key Ed25519 (Base64 32 byte atau Hex 64 karakter).
pub fn load_signing_key(path: &Path) -> Result<SigningKey, String> {
    let raw = std::fs::read_to_string(path)
        .map_err(|e| format!("gagal membaca private key {}: {e}", path.display()))?;
    let trimmed = raw.trim();
    let bytes = if trimmed.len() == 64 && trimmed.chars().all(|c| c.is_ascii_hexdigit()) {
        hex::decode(trimmed).map_err(|e| format!("hex private key tidak valid: {e}"))?
    } else {
        BASE64
            .decode(trimmed)
            .map_err(|e| format!("base64 private key tidak valid: {e}"))?
    };

    let arr: [u8; 32] = bytes
        .try_into()
        .map_err(|_| "panjang private key Ed25519 wajib 32 byte".to_string())?;
    Ok(SigningKey::from_bytes(&arr))
}

/// Menandatangani payload serializable menjadi pretty JSON dengan `signature_ed25519`
/// atas canonical unsigned JSON bytes.
pub fn sign_to_pretty_json<T: Serialize>(
    payload: &T,
    signing_key: &SigningKey,
) -> Result<String, String> {
    let mut value: Value =
        serde_json::to_value(payload).map_err(|e| format!("gagal serialize JSON: {e}"))?;
    let canonical = canonical_unsigned_bytes(&value).map_err(|e| e.to_string())?;
    let signature = signing_key.sign(&canonical);
    let sig_b64 = BASE64.encode(signature.to_bytes());

    if let Value::Object(ref mut map) = value {
        map.insert(SIGNATURE_FIELD.to_string(), Value::String(sig_b64));
    } else {
        return Err("root manifest wajib berupa JSON object".to_string());
    }

    serde_json::to_string_pretty(&value).map_err(|e| format!("gagal format JSON: {e}"))
}

fn is_inside_git_repo(dir: &Path) -> bool {
    let abs = std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
    for ancestor in abs.ancestors() {
        if ancestor.join(".git").exists() {
            return true;
        }
    }
    false
}
