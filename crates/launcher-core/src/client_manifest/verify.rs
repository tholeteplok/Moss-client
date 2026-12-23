use std::collections::BTreeMap;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use serde_json::{Map, Value};

use crate::client_manifest::schema::SIGNATURE_FIELD;
use crate::error::{LauncherError, Result};

/// Mengubah `serde_json::Value` menjadi canonical JSON bytes:
/// - Semua object key diurutkan secara leksikografis (rekursif)
/// - Field `signature_ed25519` dihapus dari level root (bila ada)
/// - Tanpa whitespace ekstra agar deterministik lintas OS/formatter
pub fn canonical_unsigned_bytes(value: &Value) -> Result<Vec<u8>> {
    let mut normalized = canonicalize_value(value);
    if let Value::Object(ref mut map) = normalized {
        map.remove(SIGNATURE_FIELD);
    }
    serde_json::to_vec(&normalized).map_err(|source| LauncherError::Json {
        context: "canonicalize manifest JSON".to_string(),
        source,
    })
}

fn canonicalize_value(value: &Value) -> Value {
    match value {
        Value::Object(map) => {
            let mut sorted: BTreeMap<&String, &Value> = BTreeMap::new();
            for (k, v) in map {
                sorted.insert(k, v);
            }
            let mut out = Map::with_capacity(sorted.len());
            for (k, v) in sorted {
                out.insert(k.clone(), canonicalize_value(v));
            }
            Value::Object(out)
        }
        Value::Array(items) => Value::Array(items.iter().map(canonicalize_value).collect()),
        other => other.clone(),
    }
}

/// Parse public key Ed25519 dari Base64 (32 byte) atau Hex (64 karakter).
pub fn parse_public_key(encoded: &str) -> Result<VerifyingKey> {
    let trimmed = encoded.trim();
    let bytes = if trimmed.len() == 64 && trimmed.chars().all(|c| c.is_ascii_hexdigit()) {
        hex::decode(trimmed).map_err(|e| LauncherError::InvalidPublicKey(e.to_string()))?
    } else {
        BASE64
            .decode(trimmed)
            .map_err(|e| LauncherError::InvalidPublicKey(e.to_string()))?
    };

    let arr: [u8; 32] = bytes.try_into().map_err(|_| {
        LauncherError::InvalidPublicKey("panjang public key Ed25519 wajib 32 byte".to_string())
    })?;
    VerifyingKey::from_bytes(&arr)
        .map_err(|e| LauncherError::InvalidPublicKey(format!("key tidak valid: {e}")))
}

/// Memverifikasi tanda tangan Ed25519 di atas canonical unsigned JSON dari dokumen mentah.
pub fn verify_signed_json(raw_json: &str, public_key: &VerifyingKey, context: &str) -> Result<()> {
    let value: Value = serde_json::from_str(raw_json).map_err(|source| LauncherError::Json {
        context: context.to_string(),
        source,
    })?;

    let sig_b64 = value
        .get(SIGNATURE_FIELD)
        .and_then(Value::as_str)
        .ok_or_else(|| LauncherError::InvalidSignature {
            context: context.to_string(),
            reason: format!("field '{SIGNATURE_FIELD}' tidak ditemukan"),
        })?;

    let sig_bytes = BASE64
        .decode(sig_b64.trim())
        .map_err(|e| LauncherError::InvalidSignature {
            context: context.to_string(),
            reason: format!("base64 tidak valid: {e}"),
        })?;
    let sig_arr: [u8; 64] = sig_bytes
        .try_into()
        .map_err(|_| LauncherError::InvalidSignature {
            context: context.to_string(),
            reason: "panjang signature wajib 64 byte".to_string(),
        })?;
    let signature = Signature::from_bytes(&sig_arr);

    let canonical = canonical_unsigned_bytes(&value)?;
    public_key
        .verify(&canonical, &signature)
        .map_err(|_| LauncherError::InvalidSignature {
            context: context.to_string(),
            reason: "signature Ed25519 tidak cocok dengan isi manifest (mungkin dimodifikasi)"
                .to_string(),
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn canonical_json_is_key_order_independent() {
        let a = json!({
            "b": 1,
            "a": { "z": true, "y": [3, 2, 1] },
            "signature_ed25519": "AAA"
        });
        let b = json!({
            "signature_ed25519": "BBB",
            "a": { "y": [3, 2, 1], "z": true },
            "b": 1
        });

        assert_eq!(
            canonical_unsigned_bytes(&a).unwrap(),
            canonical_unsigned_bytes(&b).unwrap()
        );
    }

    #[test]
    fn rejects_missing_signature_field() {
        // Public key valid RFC 8032 test vector 1
        let pk_hex = "d75a980182b10ab7d54bfed3c964073a0ee172f3daa62325af021a68f707511a";
        let pk = parse_public_key(pk_hex).unwrap();
        let err = verify_signed_json(r#"{"schema_version":1}"#, &pk, "test").unwrap_err();
        assert!(matches!(err, LauncherError::InvalidSignature { .. }));
    }

    #[test]
    fn accepts_rfc8032_style_ed25519_verification_and_rejects_tamper() {
        use ed25519_dalek::{Signer, SigningKey};

        let secret_bytes = [7u8; 32];
        let sk = SigningKey::from_bytes(&secret_bytes);
        let pk = sk.verifying_key();

        let mut doc = json!({
            "schema_version": 1,
            "minecraft_version": "26.3",
            "files": [{ "id": "sodium", "sha512": "abc123" }]
        });
        let unsigned = canonical_unsigned_bytes(&doc).unwrap();
        let sig = sk.sign(&unsigned);
        doc[SIGNATURE_FIELD] = Value::String(BASE64.encode(sig.to_bytes()));

        let signed_pretty = serde_json::to_string_pretty(&doc).unwrap();
        verify_signed_json(&signed_pretty, &pk, "manifest 26.3").unwrap();

        let tampered = signed_pretty.replace("abc123", "abc124");
        let err = verify_signed_json(&tampered, &pk, "manifest 26.3").unwrap_err();
        assert!(matches!(err, LauncherError::InvalidSignature { .. }));
    }
}
