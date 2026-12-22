use std::time::Duration;

use serde::Deserialize;

use crate::error::{LauncherError, Result};
use crate::events::{EventSink, ProgressEvent};

const MSA_DEVICE_CODE_URL: &str =
    "https://login.microsoftonline.com/consumers/oauth2/v2.0/devicecode";
const MSA_TOKEN_URL: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0/token";
const MSA_SCOPE: &str = "XboxLive.signin offline_access";

#[derive(Debug, Clone, Deserialize)]
pub struct DeviceCodeResponse {
    pub device_code: String,
    pub user_code: String,
    pub verification_uri: String,
    pub expires_in: u64,
    #[serde(default = "default_interval")]
    pub interval: u64,
    #[serde(default)]
    pub message: String,
}

fn default_interval() -> u64 {
    5
}

#[derive(Clone, Deserialize)]
pub struct MicrosoftTokenResponse {
    pub access_token: String,
    pub refresh_token: Option<String>,
    pub expires_in: u64,
}

#[derive(Debug, Deserialize)]
struct OAuthErrorBody {
    error: String,
    #[serde(default)]
    error_description: String,
}

/// Menjalankan alur Microsoft OAuth 2.0 Device Code (public client tanpa secret).
pub async fn login_with_device_code(
    http: &reqwest::Client,
    client_id: &str,
    on_event: &EventSink,
) -> Result<MicrosoftTokenResponse> {
    if client_id.trim().is_empty() {
        return Err(LauncherError::MissingClientId);
    }

    let dc_resp = http
        .post(MSA_DEVICE_CODE_URL)
        .form(&[("client_id", client_id), ("scope", MSA_SCOPE)])
        .send()
        .await
        .map_err(|source| LauncherError::Http {
            context: "request Microsoft device code".to_string(),
            source,
        })?;

    if !dc_resp.status().is_success() {
        let status = dc_resp.status().as_u16();
        let body = dc_resp.text().await.unwrap_or_default();
        return Err(LauncherError::ApiStatus {
            context: "Microsoft device code".to_string(),
            status,
            body,
        });
    }

    let dc: DeviceCodeResponse = dc_resp.json().await.map_err(|source| LauncherError::Http {
        context: "parse Microsoft device code".to_string(),
        source,
    })?;

    on_event(ProgressEvent::DeviceCodePrompt {
        verification_uri: dc.verification_uri.clone(),
        user_code: dc.user_code.clone(),
        message: dc.message.clone(),
    });

    let deadline = tokio::time::Instant::now() + Duration::from_secs(dc.expires_in);
    let mut poll_interval = Duration::from_secs(dc.interval.max(2));

    loop {
        if tokio::time::Instant::now() >= deadline {
            return Err(LauncherError::DeviceCodeFailed(
                "batas waktu verifikasi habis".to_string(),
            ));
        }

        tokio::time::sleep(poll_interval).await;

        let tok_resp = http
            .post(MSA_TOKEN_URL)
            .form(&[
                ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
                ("client_id", client_id),
                ("device_code", dc.device_code.as_str()),
            ])
            .send()
            .await
            .map_err(|source| LauncherError::Http {
                context: "poll Microsoft token".to_string(),
                source,
            })?;

        if tok_resp.status().is_success() {
            return tok_resp
                .json::<MicrosoftTokenResponse>()
                .await
                .map_err(|source| LauncherError::Http {
                    context: "parse Microsoft token".to_string(),
                    source,
                });
        }

        let body = tok_resp.text().await.unwrap_or_default();
        if let Ok(err_body) = serde_json::from_str::<OAuthErrorBody>(&body) {
            match err_body.error.as_str() {
                "authorization_pending" => continue,
                "slow_down" => {
                    poll_interval += Duration::from_secs(5);
                    continue;
                }
                other => {
                    return Err(LauncherError::DeviceCodeFailed(format!(
                        "{other}: {}",
                        err_body.error_description
                    )));
                }
            }
        }

        return Err(LauncherError::DeviceCodeFailed(body));
    }
}

/// Menukar `refresh_token` Microsoft untuk `access_token` baru (silent refresh).
pub async fn refresh_microsoft_token(
    http: &reqwest::Client,
    client_id: &str,
    refresh_token: &str,
) -> Result<MicrosoftTokenResponse> {
    if client_id.trim().is_empty() {
        return Err(LauncherError::MissingClientId);
    }

    let resp = http
        .post(MSA_TOKEN_URL)
        .form(&[
            ("grant_type", "refresh_token"),
            ("client_id", client_id),
            ("refresh_token", refresh_token),
            ("scope", MSA_SCOPE),
        ])
        .send()
        .await
        .map_err(|source| LauncherError::Http {
            context: "refresh Microsoft token".to_string(),
            source,
        })?;

    if !resp.status().is_success() {
        let status = resp.status().as_u16();
        let body = resp.text().await.unwrap_or_default();
        return Err(LauncherError::ApiStatus {
            context: "refresh Microsoft token".to_string(),
            status,
            body,
        });
    }

    resp.json::<MicrosoftTokenResponse>()
        .await
        .map_err(|source| LauncherError::Http {
            context: "parse refreshed Microsoft token".to_string(),
            source,
        })
}
