#![allow(clippy::missing_errors_doc, clippy::must_use_candidate)]

use std::fmt::Write as _;

use serde::{Deserialize, Serialize};
use thiserror::Error;
use vantage_core::UiError;

/// OS keyring service name. All Microsoft/Xbox/Minecraft tokens live here —
/// never in plaintext files.
pub const KEYRING_SERVICE: &str = "dev.vantage.client";

/// Approved Microsoft Entra public client ID for Vantage Client.
pub const CLIENT_ID: &str = "72c21ddb-cf5c-4f90-9a91-6c0754829fb7";

const DEVICE_CODE_URL: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0/devicecode";
const TOKEN_URL: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0/token";
const SCOPE: &str = "XboxLive.signin offline_access";
const XBOX_AUTH_URL: &str = "https://user.auth.xboxlive.com/user/authenticate";
const XSTS_URL: &str = "https://xsts.auth.xboxlive.com/xsts/authorize";
const MC_LOGIN_URL: &str = "https://api.minecraftservices.com/authentication/login_with_xbox";
const MC_ENTITLEMENTS_URL: &str = "https://api.minecraftservices.com/entitlements/mcstore";
const MC_PROFILE_URL: &str = "https://api.minecraftservices.com/minecraft/profile";

#[derive(Debug, Error)]
pub enum Error {
    #[error("authentication flow was cancelled by user")]
    Cancelled,
    #[error("device code expired — start sign-in again")]
    Expired,
    #[error("OS keyring error: {0}")]
    Keyring(String),
    #[error("Microsoft sign-in is not finished yet")]
    Pending,
    #[error("Microsoft sign-in failed: {0}")]
    Http(String),
    #[error("Xbox Live sign-in failed: {0}")]
    Xbox(String),
    #[error(
        "Xbox Live sign-in failed (code {0}); check that this Microsoft account has an Xbox profile and is an adult account"
    )]
    XboxCode(i64),
    #[error("Xbox Live is not available in this account's region")]
    XboxRegion,
    #[error("This Microsoft account does not own Minecraft: Java Edition")]
    NoMinecraft,
    #[error("No saved Microsoft session for this account — sign in again")]
    NoSession,
}

impl From<Error> for UiError {
    fn from(err: Error) -> Self {
        Self {
            code: "AUTH_ERROR".to_owned(),
            message: vantage_core::redact(&err.to_string()),
            remediation: Some("Try signing in with Microsoft again.".to_owned()),
        }
    }
}

/// Keyring entry name for a Minecraft account UUID.
#[must_use]
pub fn keyring_entry(account_uuid: &str) -> String {
    format!("msa:{account_uuid}")
}

/// Public device-code details shown to the player.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceCodeInfo {
    pub user_code: String,
    pub verification_uri: String,
    pub message: String,
    pub interval: u64,
    pub expires_in: u64,
}

/// Completed Microsoft sign-in.
#[derive(Debug, Clone)]
pub struct SignedInAccount {
    pub uuid: String,
    pub name: String,
}

#[derive(Debug, Deserialize)]
struct DeviceCodeResponse {
    device_code: String,
    user_code: String,
    verification_uri: String,
    #[serde(default)]
    message: String,
    #[serde(default = "default_interval")]
    interval: u64,
    #[serde(default = "default_expires")]
    expires_in: u64,
}

fn default_interval() -> u64 {
    5
}
fn default_expires() -> u64 {
    900
}

#[derive(Debug, Deserialize)]
struct TokenResponse {
    #[serde(default)]
    access_token: String,
    #[serde(default)]
    refresh_token: String,
    #[serde(default)]
    error: Option<String>,
    #[serde(default)]
    error_description: Option<String>,
}

#[derive(Debug, Deserialize)]
struct XboxResponse {
    #[serde(rename = "Token")]
    token: String,
    #[serde(rename = "DisplayClaims")]
    display_claims: Option<XboxClaims>,
}

#[derive(Debug, Deserialize)]
struct XboxClaims {
    #[serde(default)]
    xui: Vec<XboxUser>,
}

#[derive(Debug, Deserialize)]
struct XboxUser {
    uhs: String,
}

#[derive(Debug, Deserialize)]
struct McLoginResponse {
    access_token: String,
}

#[derive(Debug, Deserialize)]
struct McProfile {
    id: String,
    name: String,
}

fn form_body(pairs: &[(&str, &str)]) -> String {
    fn encode(value: &str) -> String {
        let mut out = String::with_capacity(value.len());
        for byte in value.bytes() {
            if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
                out.push(byte as char);
            } else {
                let _ = write!(out, "%{byte:02X}");
            }
        }
        out
    }
    pairs
        .iter()
        .map(|(key, value)| format!("{}={}", encode(key), encode(value)))
        .collect::<Vec<_>>()
        .join("&")
}

fn client() -> Result<reqwest::Client, Error> {
    reqwest::Client::builder()
        .user_agent("VantageClient/0.1.0")
        .build()
        .map_err(|err| Error::Http(err.to_string()))
}

/// Starts the Microsoft device-code flow.
pub async fn request_device_code() -> Result<(DeviceCodeInfo, String), Error> {
    let client = client()?;
    let response = client
        .post(DEVICE_CODE_URL)
        .header(
            reqwest::header::CONTENT_TYPE,
            "application/x-www-form-urlencoded",
        )
        .body(form_body(&[("client_id", CLIENT_ID), ("scope", SCOPE)]))
        .send()
        .await
        .map_err(|err| Error::Http(err.to_string()))?;
    if !response.status().is_success() {
        return Err(Error::Http(format!(
            "device code HTTP {}",
            response.status()
        )));
    }
    let body: DeviceCodeResponse = response
        .json()
        .await
        .map_err(|err| Error::Http(err.to_string()))?;
    let info = DeviceCodeInfo {
        user_code: body.user_code,
        verification_uri: body.verification_uri,
        message: if body.message.is_empty() {
            "Open the link and enter the code to sign in.".to_owned()
        } else {
            body.message
        },
        interval: body.interval.max(1),
        expires_in: body.expires_in,
    };
    Ok((info, body.device_code))
}

/// Polls the device-code token endpoint once. `Ok(None)` means keep waiting.
pub async fn poll_device_code(device_code: &str) -> Result<Option<SignedInAccount>, Error> {
    let client = client()?;
    let response = client
        .post(TOKEN_URL)
        .header(
            reqwest::header::CONTENT_TYPE,
            "application/x-www-form-urlencoded",
        )
        .body(form_body(&[
            ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
            ("client_id", CLIENT_ID),
            ("device_code", device_code),
        ]))
        .send()
        .await
        .map_err(|err| Error::Http(err.to_string()))?;
    let status = response.status();
    let body: TokenResponse = response
        .json()
        .await
        .map_err(|err| Error::Http(err.to_string()))?;
    if !status.is_success() || body.access_token.is_empty() {
        return match body.error.as_deref() {
            Some("authorization_pending" | "slow_down") => Ok(None),
            Some("expired_token") => Err(Error::Expired),
            Some("access_denied" | "authorization_declined") => Err(Error::Cancelled),
            Some(other) => Err(Error::Http(format!(
                "{other}: {}",
                body.error_description.unwrap_or_default()
            ))),
            None => Err(Error::Http(format!("token HTTP {status}"))),
        };
    }
    let account = complete_login(&client, &body.refresh_token).await?;
    Ok(Some(account))
}

async fn complete_login(
    client: &reqwest::Client,
    msa_refresh_token: &str,
) -> Result<SignedInAccount, Error> {
    let ms = refresh_msa_token(client, msa_refresh_token).await?;
    let (xbl_token, uhs) = xbox_live(client, &ms.access_token).await?;
    let xsts = xsts_authorize(client, &xbl_token).await?;
    let mc_token = minecraft_login(client, &uhs, &xsts).await?;

    let entitlements = client
        .get(MC_ENTITLEMENTS_URL)
        .bearer_auth(&mc_token)
        .send()
        .await
        .map_err(|err| Error::Http(err.to_string()))?;
    if entitlements.status() == reqwest::StatusCode::UNAUTHORIZED {
        return Err(Error::NoMinecraft);
    }
    if entitlements.status().is_success() {
        let value: serde_json::Value = entitlements
            .json()
            .await
            .map_err(|err| Error::Http(err.to_string()))?;
        let owned = value
            .get("items")
            .and_then(serde_json::Value::as_array)
            .is_some_and(|items| !items.is_empty());
        if !owned && value.get("items").is_some() {
            return Err(Error::NoMinecraft);
        }
    }

    let profile_response = client
        .get(MC_PROFILE_URL)
        .bearer_auth(&mc_token)
        .send()
        .await
        .map_err(|err| Error::Http(err.to_string()))?;
    if !profile_response.status().is_success() {
        return Err(Error::NoMinecraft);
    }
    let profile: McProfile = profile_response
        .json()
        .await
        .map_err(|err| Error::Http(err.to_string()))?;

    store_refresh_token(&profile.id, &ms.refresh_token)?;
    Ok(SignedInAccount {
        uuid: profile.id,
        name: profile.name,
    })
}

async fn refresh_msa_token(
    client: &reqwest::Client,
    refresh_token: &str,
) -> Result<TokenResponse, Error> {
    let response = client
        .post(TOKEN_URL)
        .header(
            reqwest::header::CONTENT_TYPE,
            "application/x-www-form-urlencoded",
        )
        .body(form_body(&[
            ("grant_type", "refresh_token"),
            ("client_id", CLIENT_ID),
            ("refresh_token", refresh_token),
            ("scope", SCOPE),
        ]))
        .send()
        .await
        .map_err(|err| Error::Http(err.to_string()))?;
    let body: TokenResponse = response
        .json()
        .await
        .map_err(|err| Error::Http(err.to_string()))?;
    if body.access_token.is_empty() {
        return Err(Error::NoSession);
    }
    Ok(TokenResponse {
        access_token: body.access_token,
        refresh_token: if body.refresh_token.is_empty() {
            refresh_token.to_owned()
        } else {
            body.refresh_token
        },
        error: None,
        error_description: None,
    })
}

async fn xbox_live(
    client: &reqwest::Client,
    ms_access_token: &str,
) -> Result<(String, String), Error> {
    let response = client
        .post(XBOX_AUTH_URL)
        .json(&serde_json::json!({
            "Properties": {
                "AuthMethod": "RPS",
                "SiteName": "user.auth.xboxlive.com",
                "RpsTicket": format!("d={ms_access_token}")
            },
            "RelyingParty": "http://auth.xboxlive.com",
            "TokenType": "JWT"
        }))
        .send()
        .await
        .map_err(|err| Error::Http(err.to_string()))?;
    if !response.status().is_success() {
        return Err(Error::Xbox(format!("Xbox Live HTTP {}", response.status())));
    }
    let body: XboxResponse = response
        .json()
        .await
        .map_err(|err| Error::Xbox(err.to_string()))?;
    let uhs = body
        .display_claims
        .and_then(|claims| claims.xui.into_iter().next().map(|user| user.uhs))
        .ok_or_else(|| Error::Xbox("missing Xbox user hash".to_owned()))?;
    Ok((body.token, uhs))
}

async fn xsts_authorize(client: &reqwest::Client, xbl_token: &str) -> Result<String, Error> {
    let response = client
        .post(XSTS_URL)
        .json(&serde_json::json!({
            "Properties": {
                "SandboxId": "RETAIL",
                "UserTokens": [xbl_token]
            },
            "RelyingParty": "rp://api.minecraftservices.com/",
            "TokenType": "JWT"
        }))
        .send()
        .await
        .map_err(|err| Error::Http(err.to_string()))?;
    let status = response.status();
    let value: serde_json::Value = response
        .json()
        .await
        .map_err(|err| Error::Xbox(err.to_string()))?;
    if !status.is_success() {
        if let Some(code) = value.get("XErr").and_then(serde_json::Value::as_i64) {
            if code == 2_148_916_235 {
                return Err(Error::XboxRegion);
            }
            return Err(Error::XboxCode(code));
        }
        return Err(Error::Xbox(format!("XSTS HTTP {status}")));
    }
    value
        .get("Token")
        .and_then(serde_json::Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| Error::Xbox("missing XSTS token".to_owned()))
}

async fn minecraft_login(
    client: &reqwest::Client,
    uhs: &str,
    xsts_token: &str,
) -> Result<String, Error> {
    let response = client
        .post(MC_LOGIN_URL)
        .json(&serde_json::json!({
            "identityToken": format!("XBL3.0 x={uhs};{xsts_token}")
        }))
        .send()
        .await
        .map_err(|err| Error::Http(err.to_string()))?;
    if !response.status().is_success() {
        return Err(Error::Http(format!(
            "Minecraft login HTTP {}",
            response.status()
        )));
    }
    let body: McLoginResponse = response
        .json()
        .await
        .map_err(|err| Error::Http(err.to_string()))?;
    Ok(body.access_token)
}

/// Exchanges the stored refresh token for a fresh Minecraft access token.
pub async fn minecraft_access_token(account_uuid: &str) -> Result<String, Error> {
    let refresh = load_refresh_token(account_uuid)?;
    let client = client()?;
    let ms = refresh_msa_token(&client, &refresh).await?;
    store_refresh_token(account_uuid, &ms.refresh_token)?;
    let (xbl_token, uhs) = xbox_live(&client, &ms.access_token).await?;
    let xsts = xsts_authorize(&client, &xbl_token).await?;
    minecraft_login(&client, &uhs, &xsts).await
}

fn store_refresh_token(account_uuid: &str, refresh_token: &str) -> Result<(), Error> {
    let entry = keyring::Entry::new(KEYRING_SERVICE, &keyring_entry(account_uuid))
        .map_err(|err| Error::Keyring(err.to_string()))?;
    entry
        .set_password(refresh_token)
        .map_err(|err| Error::Keyring(err.to_string()))
}

fn load_refresh_token(account_uuid: &str) -> Result<String, Error> {
    let entry = keyring::Entry::new(KEYRING_SERVICE, &keyring_entry(account_uuid))
        .map_err(|err| Error::Keyring(err.to_string()))?;
    entry.get_password().map_err(|err| match err {
        keyring::Error::NoEntry => Error::NoSession,
        other => Error::Keyring(other.to_string()),
    })
}

/// Removes a stored Microsoft session for an account.
pub fn sign_out(account_uuid: &str) -> Result<(), Error> {
    let entry = keyring::Entry::new(KEYRING_SERVICE, &keyring_entry(account_uuid))
        .map_err(|err| Error::Keyring(err.to_string()))?;
    match entry.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(err) => Err(Error::Keyring(err.to_string())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn client_id_is_configured() {
        assert_eq!(CLIENT_ID.len(), 36);
        assert_eq!(keyring_entry("abc"), "msa:abc");
    }
}
