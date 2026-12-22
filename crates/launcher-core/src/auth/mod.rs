pub mod microsoft;
pub mod minecraft;
pub mod session;
pub mod xbox;

use chrono::Utc;
use launcher_platform::paths::MossPaths;
use launcher_platform::secret_store::SecretStore;

use crate::error::{LauncherError, Result};
use crate::events::{EventSink, ProgressEvent};
use session::{AccountMeta, AccountsIndex, AuthenticatedSession, SecretTokenBundle};

/// Manajer autentikasi akun Microsoft resmi (tanpa mode offline/cracked).
#[derive(Clone)]
pub struct AuthService {
    http: reqwest::Client,
    paths: MossPaths,
    secrets: SecretStore,
    client_id: String,
}

impl AuthService {
    pub fn new(http: reqwest::Client, paths: MossPaths, client_id: String) -> Self {
        let secrets = SecretStore::new(paths.clone());
        Self {
            http,
            paths,
            secrets,
            client_id,
        }
    }

    pub fn list_accounts(&self) -> Result<AccountsIndex> {
        let path = self.paths.accounts_json();
        if !path.exists() {
            return Ok(AccountsIndex::default());
        }
        let raw = std::fs::read_to_string(&path).map_err(|source| LauncherError::Io {
            path: path.display().to_string(),
            source,
        })?;
        serde_json::from_str(&raw).map_err(|source| LauncherError::Json {
            context: "accounts.json".to_string(),
            source,
        })
    }

    fn save_accounts_index(&self, index: &AccountsIndex) -> Result<()> {
        let path = self.paths.accounts_json();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|source| LauncherError::Io {
                path: parent.display().to_string(),
                source,
            })?;
        }
        let json = serde_json::to_string_pretty(index).map_err(|source| LauncherError::Json {
            context: "serialize accounts.json".to_string(),
            source,
        })?;
        std::fs::write(&path, json).map_err(|source| LauncherError::Io {
            path: path.display().to_string(),
            source,
        })
    }

    /// Menjalankan login interaktif penuh via Device Code + hard entitlement gate.
    pub async fn login(&self, on_event: &EventSink) -> Result<AuthenticatedSession> {
        on_event(ProgressEvent::Status(
            "Memulai login Microsoft OAuth 2.0...".to_string(),
        ));
        let ms = microsoft::login_with_device_code(&self.http, &self.client_id, on_event).await?;
        let ms_refresh = ms.refresh_token.ok_or_else(|| {
            LauncherError::DeviceCodeFailed(
                "refresh_token tidak dikembalikan Microsoft (cek scope offline_access)".to_string(),
            )
        })?;

        self.exchange_and_persist(&ms.access_token, &ms_refresh, on_event)
            .await
    }

    /// Mengambil sesi aktif; otomatis menjalankan silent refresh bila token kedaluwarsa.
    pub async fn ensure_active_session(
        &self,
        on_event: &EventSink,
    ) -> Result<AuthenticatedSession> {
        let index = self.list_accounts()?;
        let active_uuid = index.active_uuid.ok_or(LauncherError::NotAuthenticated)?;
        let meta = index
            .accounts
            .iter()
            .find(|a| a.uuid == active_uuid)
            .ok_or(LauncherError::NotAuthenticated)?
            .clone();

        let raw_secret = self
            .secrets
            .load_secret(&active_uuid)?
            .ok_or(LauncherError::NotAuthenticated)?;
        let bundle: SecretTokenBundle =
            serde_json::from_slice(&raw_secret).map_err(|source| LauncherError::Json {
                context: "DPAPI token bundle".to_string(),
                source,
            })?;

        let current = AuthenticatedSession {
            uuid: meta.uuid,
            username: meta.username,
            xuid: bundle.xuid.clone(),
            mc_access_token: bundle.mc_access_token,
            mc_expires_at: bundle.mc_expires_at,
        };

        if current.is_valid_with_buffer(Utc::now()) {
            // Hard check entitlement tetap dijalankan sebelum launch
            minecraft::verify_entitlement(&self.http, &current.mc_access_token).await?;
            return Ok(current);
        }

        on_event(ProgressEvent::Status(
            "Memperbarui sesi Microsoft secara otomatis (silent refresh)...".to_string(),
        ));
        let refreshed =
            microsoft::refresh_microsoft_token(&self.http, &self.client_id, &bundle.ms_refresh_token)
                .await?;
        let next_refresh = refreshed.refresh_token.unwrap_or(bundle.ms_refresh_token);

        self.exchange_and_persist(&refreshed.access_token, &next_refresh, on_event)
            .await
    }

    pub fn logout(&self, uuid: Option<&str>) -> Result<()> {
        let mut index = self.list_accounts()?;
        let target_uuid = uuid
            .map(ToOwned::to_owned)
            .or_else(|| index.active_uuid.clone());

        let Some(target) = target_uuid else {
            return Ok(());
        };

        self.secrets.delete_secret(&target)?;
        index.accounts.retain(|a| a.uuid != target);
        if index.active_uuid.as_deref() == Some(target.as_str()) {
            index.active_uuid = index.accounts.first().map(|a| a.uuid.clone());
        }
        self.save_accounts_index(&index)
    }

    async fn exchange_and_persist(
        &self,
        ms_access_token: &str,
        ms_refresh_token: &str,
        on_event: &EventSink,
    ) -> Result<AuthenticatedSession> {
        on_event(ProgressEvent::Status(
            "Menukar token Xbox Live & XSTS...".to_string(),
        ));
        let xbl = xbox::authenticate_xbl(&self.http, ms_access_token).await?;
        let xsts = xbox::authorize_xsts(&self.http, &xbl.token).await?;

        on_event(ProgressEvent::Status(
            "Autentikasi Minecraft Services & verifikasi lisensi...".to_string(),
        ));
        let mc = minecraft::login_with_xbox(&self.http, &xsts.user_hash, &xsts.token).await?;

        // Hard entitlement gate: jika gagal, jangan simpan token apa pun!
        minecraft::verify_entitlement(&self.http, &mc.access_token).await?;
        let profile = minecraft::fetch_profile(&self.http, &mc.access_token).await?;

        let now = Utc::now();
        let bundle = SecretTokenBundle {
            ms_refresh_token: ms_refresh_token.to_string(),
            mc_access_token: mc.access_token.clone(),
            xuid: mc.xuid.clone(),
            mc_expires_at: mc.expires_at,
        };
        let encoded = serde_json::to_vec(&bundle).map_err(|source| LauncherError::Json {
            context: "serialize token bundle".to_string(),
            source,
        })?;
        self.secrets.save_secret(&profile.id, &encoded)?;

        let mut index = self.list_accounts()?;
        index.accounts.retain(|a| a.uuid != profile.id);
        index.accounts.push(AccountMeta {
            uuid: profile.id.clone(),
            username: profile.name.clone(),
            xuid: mc.xuid.clone(),
            mc_expires_at: mc.expires_at,
            last_verified_at: now,
        });
        index.active_uuid = Some(profile.id.clone());
        self.save_accounts_index(&index)?;

        Ok(AuthenticatedSession {
            uuid: profile.id,
            username: profile.name,
            xuid: mc.xuid,
            mc_access_token: mc.access_token,
            mc_expires_at: mc.expires_at,
        })
    }
}
