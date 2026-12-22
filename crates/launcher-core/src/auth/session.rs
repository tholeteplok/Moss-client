use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Metadata publik akun yang boleh disimpan di `%APPDATA%\MossClient\accounts.json`.
/// TIDAK PERNAH menyimpan token apa pun di sini.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountMeta {
    pub uuid: String,
    pub username: String,
    pub xuid: Option<String>,
    pub mc_expires_at: DateTime<Utc>,
    pub last_verified_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AccountsIndex {
    pub active_uuid: Option<String>,
    #[serde(default)]
    pub accounts: Vec<AccountMeta>,
}

/// Bundel token sensitif yang HANYA disimpan terenkripsi lewat Windows DPAPI (`.dpapi`).
/// Custom `Debug` sengaja menyamarkan semua field rahasia.
#[derive(Clone, Serialize, Deserialize)]
pub struct SecretTokenBundle {
    pub ms_refresh_token: String,
    pub mc_access_token: String,
    pub xuid: Option<String>,
    pub mc_expires_at: DateTime<Utc>,
}

impl std::fmt::Debug for SecretTokenBundle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SecretTokenBundle")
            .field("ms_refresh_token", &"***REDACTED***")
            .field("mc_access_token", &"***REDACTED***")
            .field("xuid", &self.xuid.as_ref().map(|_| "***REDACTED***"))
            .field("mc_expires_at", &self.mc_expires_at)
            .finish()
    }
}

/// Sesi aktif siap pakai untuk launch Minecraft.
#[derive(Clone)]
pub struct AuthenticatedSession {
    pub uuid: String,
    pub username: String,
    pub xuid: Option<String>,
    pub mc_access_token: String,
    pub mc_expires_at: DateTime<Utc>,
}

impl std::fmt::Debug for AuthenticatedSession {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AuthenticatedSession")
            .field("uuid", &self.uuid)
            .field("username", &self.username)
            .field("xuid", &self.xuid.as_ref().map(|_| "***REDACTED***"))
            .field("mc_access_token", &"***REDACTED***")
            .field("mc_expires_at", &self.mc_expires_at)
            .finish()
    }
}

impl AuthenticatedSession {
    /// Cek apakah token masih berlaku dengan buffer keamanan 5 menit.
    pub fn is_valid_with_buffer(&self, now: DateTime<Utc>) -> bool {
        self.mc_expires_at > now + chrono::Duration::minutes(5)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_output_never_leaks_tokens() {
        let bundle = SecretTokenBundle {
            ms_refresh_token: "ms_secret_refresh_value".to_string(),
            mc_access_token: "mc_secret_bearer_value".to_string(),
            xuid: Some("2533274790395904".to_string()),
            mc_expires_at: Utc::now(),
        };
        let rendered = format!("{bundle:?}");
        assert!(!rendered.contains("ms_secret_refresh_value"));
        assert!(!rendered.contains("mc_secret_bearer_value"));
        assert!(!rendered.contains("2533274790395904"));
        assert!(rendered.contains("***REDACTED***"));
    }
}
