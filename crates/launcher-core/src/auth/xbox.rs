use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::error::{LauncherError, Result};

const XBL_AUTH_URL: &str = "https://user.auth.xboxlive.com/user/authenticate";
const XSTS_AUTH_URL: &str = "https://xsts.auth.xboxlive.com/xsts/authorize";
const MINECRAFT_RELYING_PARTY: &str = "rp://api.minecraftservices.com/";

#[derive(Clone, Deserialize)]
pub struct XboxAuthResult {
    pub token: String,
    pub user_hash: String,
}

#[derive(Debug, Deserialize)]
struct XboxRawResponse {
    #[serde(rename = "Token")]
    token: String,
    #[serde(rename = "DisplayClaims")]
    display_claims: DisplayClaims,
}

#[derive(Debug, Deserialize)]
struct DisplayClaims {
    xui: Vec<XuiClaim>,
}

#[derive(Debug, Deserialize)]
struct XuiClaim {
    uhs: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct XstsErrorResponse {
    #[serde(rename = "XErr")]
    x_err: Option<u64>,
    #[serde(rename = "Message")]
    message: Option<String>,
}

/// Menukar Microsoft access token -> Xbox Live user token.
pub async fn authenticate_xbl(
    http: &reqwest::Client,
    ms_access_token: &str,
) -> Result<XboxAuthResult> {
    let payload = json!({
        "Properties": {
            "AuthMethod": "RPS",
            "SiteName": "user.auth.xboxlive.com",
            "RpsTicket": format!("d={ms_access_token}")
        },
        "RelyingParty": "http://auth.xboxlive.com",
        "TokenType": "JWT"
    });

    let resp = http
        .post(XBL_AUTH_URL)
        .header("Accept", "application/json")
        .json(&payload)
        .send()
        .await
        .map_err(|source| LauncherError::Http {
            context: "Xbox Live authenticate".to_string(),
            source,
        })?;

    if !resp.status().is_success() {
        let status = resp.status().as_u16();
        let body = resp.text().await.unwrap_or_default();
        return Err(LauncherError::ApiStatus {
            context: "Xbox Live authenticate".to_string(),
            status,
            body,
        });
    }

    let raw: XboxRawResponse = resp.json().await.map_err(|source| LauncherError::Http {
        context: "parse XBL response".to_string(),
        source,
    })?;
    parse_xbox_raw(raw)
}

/// Menukar Xbox Live user token -> XSTS token untuk RelyingParty Minecraft Services.
pub async fn authorize_xsts(
    http: &reqwest::Client,
    xbl_token: &str,
) -> Result<XboxAuthResult> {
    let payload = json!({
        "Properties": {
            "SandboxId": "RETAIL",
            "UserTokens": [xbl_token]
        },
        "RelyingParty": MINECRAFT_RELYING_PARTY,
        "TokenType": "JWT"
    });

    let resp = http
        .post(XSTS_AUTH_URL)
        .header("Accept", "application/json")
        .json(&payload)
        .send()
        .await
        .map_err(|source| LauncherError::Http {
            context: "XSTS authorize".to_string(),
            source,
        })?;

    if !resp.status().is_success() {
        let status = resp.status().as_u16();
        let body = resp.text().await.unwrap_or_default();
        if let Some(err) = decode_xsts_error_body(&body) {
            return Err(err);
        }
        return Err(LauncherError::ApiStatus {
            context: "XSTS authorize".to_string(),
            status,
            body,
        });
    }

    let raw: XboxRawResponse = resp.json().await.map_err(|source| LauncherError::Http {
        context: "parse XSTS response".to_string(),
        source,
    })?;
    parse_xbox_raw(raw)
}

fn parse_xbox_raw(raw: XboxRawResponse) -> Result<XboxAuthResult> {
    let user_hash = raw
        .display_claims
        .xui
        .into_iter()
        .next()
        .map(|c| c.uhs)
        .ok_or_else(|| LauncherError::ApiStatus {
            context: "Xbox DisplayClaims.xui kosong".to_string(),
            status: 200,
            body: String::new(),
        })?;

    Ok(XboxAuthResult {
        token: raw.token,
        user_hash,
    })
}

/// Menerjemahkan kode `XErr` resmi Xbox XSTS ke pesan error yang mudah ditindaklanjuti.
pub fn decode_xsts_error_body(body: &str) -> Option<LauncherError> {
    let parsed: XstsErrorResponse = serde_json::from_str(body).ok()?;
    let code = parsed.x_err?;
    let message = match code {
        2148916233 => "Akun Microsoft ini belum memiliki profil Xbox. Buat profil Xbox dulu di xbox.com.".to_string(),
        2148916235 => "Akun Xbox tidak tersedia di negara/region ini.".to_string(),
        2148916236 | 2148916237 => "Akun memerlukan verifikasi usia dewasa di halaman Xbox.".to_string(),
        2148916238 => "Akun anak harus ditambahkan ke keluarga Microsoft oleh orang tua/wali.".to_string(),
        _ => parsed
            .message
            .unwrap_or_else(|| "otorisasi XSTS ditolak tanpa pesan tambahan".to_string()),
    };
    Some(LauncherError::XstsRejected { code, message })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_known_xsts_error_codes() {
        let body = r#"{"Identity":"0","XErr":2148916233,"Message":"","Redirect":""}"#;
        let err = decode_xsts_error_body(body).unwrap();
        match err {
            LauncherError::XstsRejected { code, message } => {
                assert_eq!(code, 2148916233);
                assert!(message.contains("profil Xbox"));
            }
            other => panic!("unexpected error: {other:?}"),
        }

        let child = r#"{"XErr":2148916238,"Message":""}"#;
        assert!(matches!(
            decode_xsts_error_body(child),
            Some(LauncherError::XstsRejected { code: 2148916238, .. })
        ));
    }
}
