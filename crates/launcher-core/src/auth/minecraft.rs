use chrono::{DateTime, Duration, Utc};
use serde::Deserialize;
use serde_json::json;

use crate::error::{LauncherError, Result};

const MC_LOGIN_URL: &str = "https://api.minecraftservices.com/authentication/login_with_xbox";
const MC_ENTITLEMENTS_URL: &str = "https://api.minecraftservices.com/entitlements/mcstore";
const MC_PROFILE_URL: &str = "https://api.minecraftservices.com/minecraft/profile";

#[derive(Clone, Deserialize)]
struct McLoginRaw {
    access_token: String,
    expires_in: i64,
    #[serde(default)]
    username: Option<String>,
}

#[derive(Clone)]
pub struct MinecraftLoginResult {
    pub access_token: String,
    pub expires_at: DateTime<Utc>,
    pub xuid: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct EntitlementsResponse {
    #[serde(default)]
    pub items: Vec<EntitlementItem>,
}

#[derive(Debug, Deserialize)]
pub struct EntitlementItem {
    pub name: String,
}

#[derive(Debug, Deserialize)]
pub struct MinecraftProfile {
    pub id: String,
    pub name: String,
}

/// Menukar XSTS token -> Minecraft Services access token.
/// Mendeteksi secara eksplisit `HTTP 403 Invalid app registration` jika Entra ID belum di-whitelist.
pub async fn login_with_xbox(
    http: &reqwest::Client,
    user_hash: &str,
    xsts_token: &str,
) -> Result<MinecraftLoginResult> {
    let payload = json!({
        "identityToken": format!("XBL3.0 x={user_hash};{xsts_token}")
    });

    let resp = http
        .post(MC_LOGIN_URL)
        .json(&payload)
        .send()
        .await
        .map_err(|source| LauncherError::Http {
            context: "Minecraft login_with_xbox".to_string(),
            source,
        })?;

    if !resp.status().is_success() {
        let status = resp.status().as_u16();
        let body = resp.text().await.unwrap_or_default();
        return Err(map_login_error(status, body));
    }

    let raw: McLoginRaw = resp.json().await.map_err(|source| LauncherError::Http {
        context: "parse Minecraft login_with_xbox".to_string(),
        source,
    })?;

    Ok(MinecraftLoginResult {
        access_token: raw.access_token,
        expires_at: Utc::now() + Duration::seconds(raw.expires_in),
        xuid: raw.username,
    })
}

/// Hard gate wajib: pastikan akun memiliki `product_minecraft` atau `game_minecraft`.
pub async fn verify_entitlement(http: &reqwest::Client, mc_access_token: &str) -> Result<()> {
    let resp = http
        .get(MC_ENTITLEMENTS_URL)
        .bearer_auth(mc_access_token)
        .send()
        .await
        .map_err(|source| LauncherError::Http {
            context: "Minecraft entitlements/mcstore".to_string(),
            source,
        })?;

    if !resp.status().is_success() {
        let status = resp.status().as_u16();
        let body = resp.text().await.unwrap_or_default();
        return Err(LauncherError::ApiStatus {
            context: "entitlements/mcstore".to_string(),
            status,
            body,
        });
    }

    let entitlements: EntitlementsResponse =
        resp.json().await.map_err(|source| LauncherError::Http {
            context: "parse entitlements/mcstore".to_string(),
            source,
        })?;

    if !has_java_entitlement(&entitlements) {
        return Err(LauncherError::NotEntitled);
    }

    Ok(())
}

/// Mengambil profil Minecraft resmi (UUID & username). Menolak tegas HTTP 404.
pub async fn fetch_profile(
    http: &reqwest::Client,
    mc_access_token: &str,
) -> Result<MinecraftProfile> {
    let resp = http
        .get(MC_PROFILE_URL)
        .bearer_auth(mc_access_token)
        .send()
        .await
        .map_err(|source| LauncherError::Http {
            context: "Minecraft profile".to_string(),
            source,
        })?;

    if resp.status() == reqwest::StatusCode::NOT_FOUND {
        return Err(LauncherError::ProfileMissing);
    }

    if !resp.status().is_success() {
        let status = resp.status().as_u16();
        let body = resp.text().await.unwrap_or_default();
        return Err(LauncherError::ApiStatus {
            context: "minecraft/profile".to_string(),
            status,
            body,
        });
    }

    resp.json::<MinecraftProfile>()
        .await
        .map_err(|source| LauncherError::Http {
            context: "parse minecraft/profile".to_string(),
            source,
        })
}

pub fn has_java_entitlement(resp: &EntitlementsResponse) -> bool {
    resp.items
        .iter()
        .any(|i| matches!(i.name.as_str(), "product_minecraft" | "game_minecraft"))
}

pub fn map_login_error(status: u16, body: String) -> LauncherError {
    if status == 403 && body.to_ascii_lowercase().contains("invalid app registration") {
        return LauncherError::AppNotApproved { detail: body };
    }
    LauncherError::ApiStatus {
        context: "login_with_xbox".to_string(),
        status,
        body,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enforces_java_entitlement_items() {
        let empty = EntitlementsResponse { items: vec![] };
        assert!(!has_java_entitlement(&empty));

        let other = EntitlementsResponse {
            items: vec![EntitlementItem {
                name: "product_dungeons".to_string(),
            }],
        };
        assert!(!has_java_entitlement(&other));

        let owned = EntitlementsResponse {
            items: vec![EntitlementItem {
                name: "game_minecraft".to_string(),
            }],
        };
        assert!(has_java_entitlement(&owned));

        let product = EntitlementsResponse {
            items: vec![EntitlementItem {
                name: "product_minecraft".to_string(),
            }],
        };
        assert!(has_java_entitlement(&product));
    }

    #[test]
    fn detects_invalid_app_registration_403() {
        let err = map_login_error(
            403,
            r#"{"error":"FORBIDDEN","errorMessage":"Invalid app registration, see https://aka.ms/AppRegInfo"}"#.to_string(),
        );
        assert!(matches!(err, LauncherError::AppNotApproved { .. }));
    }
}
