#![allow(clippy::missing_errors_doc, clippy::must_use_candidate)]

use std::fmt::Write as _;
use std::io::Cursor;
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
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
const MC_SKINS_URL: &str = "https://api.minecraftservices.com/minecraft/profile/skins";
const MC_ACTIVE_SKIN_URL: &str = "https://api.minecraftservices.com/minecraft/profile/skins/active";
const MC_ACTIVE_CAPE_URL: &str = "https://api.minecraftservices.com/minecraft/profile/capes/active";
const SESSION_PROFILE_URL: &str = "https://sessionserver.mojang.com/session/minecraft/profile/";
const MAX_SKIN_BYTES: usize = 1024 * 1024;
const MAX_SKIN_UPLOAD_BYTES: usize = 64 * 1024;
const SKIN_HOST: &str = "textures.minecraft.net";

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
    #[error("Minecraft skin could not be read: {0}")]
    Skin(String),
    #[error("Minecraft profile change failed: {0}")]
    Profile(String),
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

/// One skin listed on the authenticated Minecraft profile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountSkin {
    pub id: String,
    pub active: bool,
    pub variant: String,
    pub url: String,
}

/// One cape listed on the authenticated Minecraft profile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccountCape {
    pub id: String,
    pub active: bool,
    pub alias: String,
    pub url: String,
}

/// Current skins and owned capes for a Microsoft account.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AccountTextures {
    pub skins: Vec<AccountSkin>,
    pub capes: Vec<AccountCape>,
}

#[derive(Debug, Deserialize)]
struct McProfileTextures {
    #[serde(default)]
    skins: Vec<McProfileSkin>,
    #[serde(default)]
    capes: Vec<McProfileCape>,
}

#[derive(Debug, Deserialize)]
struct McProfileSkin {
    #[serde(default)]
    id: String,
    #[serde(default)]
    state: String,
    #[serde(default)]
    url: String,
    #[serde(default)]
    variant: String,
}

#[derive(Debug, Deserialize)]
struct McProfileCape {
    #[serde(default)]
    id: String,
    #[serde(default)]
    state: String,
    #[serde(default)]
    url: String,
    #[serde(default)]
    alias: String,
}

#[derive(Debug, Deserialize)]
struct SessionProfile {
    #[serde(default)]
    properties: Vec<ProfileProperty>,
}

#[derive(Debug, Deserialize)]
struct ProfileProperty {
    name: String,
    value: String,
}

#[derive(Debug, Deserialize)]
struct TexturePayload {
    textures: Option<TextureMap>,
}

#[derive(Debug, Deserialize)]
struct TextureMap {
    #[serde(rename = "SKIN")]
    skin: Option<TextureRef>,
}

#[derive(Debug, Deserialize)]
struct TextureRef {
    url: String,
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

fn normalize_account_id(account_uuid: &str) -> Result<String, Error> {
    let id: String = account_uuid.chars().filter(|ch| *ch != '-').collect();
    if id.len() != 32 || !id.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err(Error::Skin("invalid account id".to_owned()));
    }
    Ok(id)
}

fn validated_skin_url(raw: &str) -> Result<String, Error> {
    let mut url =
        reqwest::Url::parse(raw).map_err(|err| Error::Skin(format!("invalid skin URL: {err}")))?;
    if url.host_str() != Some(SKIN_HOST)
        || url.port().is_some()
        || !url.username().is_empty()
        || url.password().is_some()
        || !url.path().starts_with("/texture/")
    {
        return Err(Error::Skin("unexpected skin URL".to_owned()));
    }
    if url.scheme() == "http" {
        url.set_scheme("https")
            .map_err(|()| Error::Skin("could not upgrade skin URL".to_owned()))?;
    }
    if url.scheme() != "https" {
        return Err(Error::Skin("unexpected skin URL scheme".to_owned()));
    }
    Ok(url.to_string())
}

fn skin_url_from_profile(profile: &SessionProfile) -> Result<Option<String>, Error> {
    let Some(property) = profile
        .properties
        .iter()
        .find(|property| property.name == "textures")
    else {
        return Ok(None);
    };
    let decoded = STANDARD
        .decode(property.value.as_bytes())
        .map_err(|err| Error::Skin(format!("texture payload base64: {err}")))?;
    let payload: TexturePayload = serde_json::from_slice(&decoded)
        .map_err(|err| Error::Skin(format!("texture payload JSON: {err}")))?;
    let Some(skin) = payload.textures.and_then(|textures| textures.skin) else {
        return Ok(None);
    };
    validated_skin_url(&skin.url).map(Some)
}

/// Fetches the account's current Minecraft skin and returns an 8x8 face PNG
/// with the hat layer composited over the base face.
pub async fn fetch_skin_face(account_uuid: &str) -> Result<Option<Vec<u8>>, Error> {
    let id = normalize_account_id(account_uuid)?;
    let client = client()?;
    let profile_response = client
        .get(format!("{SESSION_PROFILE_URL}{id}"))
        .timeout(Duration::from_secs(10))
        .send()
        .await
        .map_err(|err| Error::Http(err.to_string()))?;
    let status = profile_response.status();
    if matches!(
        status,
        reqwest::StatusCode::NO_CONTENT | reqwest::StatusCode::NOT_FOUND
    ) {
        return Ok(None);
    }
    if !status.is_success() {
        return Err(Error::Http(format!("profile HTTP {status}")));
    }
    let profile: SessionProfile = profile_response
        .json()
        .await
        .map_err(|err| Error::Http(err.to_string()))?;
    let Some(skin_url) = skin_url_from_profile(&profile)? else {
        return Ok(None);
    };

    let skin_response = client
        .get(&skin_url)
        .timeout(Duration::from_secs(10))
        .send()
        .await
        .map_err(|err| Error::Http(err.to_string()))?;
    let status = skin_response.status();
    if !status.is_success() {
        return Err(Error::Skin(format!("skin HTTP {status}")));
    }
    let max_bytes = u64::try_from(MAX_SKIN_BYTES).unwrap_or(u64::MAX);
    if skin_response
        .content_length()
        .is_some_and(|length| length > max_bytes)
    {
        return Err(Error::Skin("skin image is too large".to_owned()));
    }
    let bytes = skin_response
        .bytes()
        .await
        .map_err(|err| Error::Http(err.to_string()))?;
    if bytes.len() > MAX_SKIN_BYTES {
        return Err(Error::Skin("skin image is too large".to_owned()));
    }
    if !bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        return Err(Error::Skin("skin is not a PNG image".to_owned()));
    }
    crop_skin_face(&bytes).map(Some)
}

/// Wraps cropped face PNG bytes as a data URL the `WebView` can display.
#[must_use]
pub fn skin_data_url(face_png: &[u8]) -> String {
    format!("data:image/png;base64,{}", STANDARD.encode(face_png))
}

/// Crops an 8x8 face from an uploaded skin PNG for an immediate local preview.
pub fn skin_face_data_url_from_png(skin_png: &[u8]) -> Result<String, Error> {
    crop_skin_face(skin_png).map(|face| skin_data_url(&face))
}

fn normalize_variant(variant: &str) -> String {
    if variant.eq_ignore_ascii_case("slim") {
        "slim".to_owned()
    } else {
        "classic".to_owned()
    }
}

fn validate_variant(variant: &str) -> Result<&'static str, Error> {
    if variant.eq_ignore_ascii_case("classic") {
        Ok("classic")
    } else if variant.eq_ignore_ascii_case("slim") {
        Ok("slim")
    } else {
        Err(Error::Skin("skin model must be classic or slim".to_owned()))
    }
}

fn validate_skin_png(png_bytes: &[u8]) -> Result<(), Error> {
    if png_bytes.is_empty() {
        return Err(Error::Skin("skin PNG is empty".to_owned()));
    }
    if png_bytes.len() > MAX_SKIN_UPLOAD_BYTES {
        return Err(Error::Skin(format!(
            "skin PNG is larger than {} KB",
            MAX_SKIN_UPLOAD_BYTES / 1024
        )));
    }
    if !png_bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        return Err(Error::Skin("skin is not a PNG image".to_owned()));
    }
    let decoder = png::Decoder::new(Cursor::new(png_bytes));
    let reader = decoder
        .read_info()
        .map_err(|err| Error::Skin(format!("invalid skin PNG: {err}")))?;
    let width = reader.info().width;
    let height = reader.info().height;
    match (width, height) {
        (64, 32 | 64) => Ok(()),
        _ => Err(Error::Skin(format!(
            "skin PNG must be 64x64 or 64x32 pixels (got {width}x{height})"
        ))),
    }
}

fn choose_boundary(bytes: &[u8]) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    let mut boundary = format!("----VantageSkin{hash:016x}");
    while bytes
        .windows(boundary.len())
        .any(|window| window == boundary.as_bytes())
    {
        boundary.push('x');
    }
    boundary
}

fn multipart_skin_body(png_bytes: &[u8], variant: &str) -> (String, Vec<u8>) {
    let boundary = choose_boundary(png_bytes);
    let mut body = Vec::with_capacity(png_bytes.len() + 256);
    body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"variant\"\r\n\r\n{variant}\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"skin.png\"\r\nContent-Type: image/png\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(png_bytes);
    body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    (format!("multipart/form-data; boundary={boundary}"), body)
}

fn mojang_error_detail(body: &str) -> String {
    let parsed = serde_json::from_str::<serde_json::Value>(body).ok();
    let message = parsed
        .as_ref()
        .and_then(|value| {
            ["errorMessage", "error", "message", "details"]
                .iter()
                .find_map(|key| value.get(*key).and_then(serde_json::Value::as_str))
        })
        .map(str::trim)
        .filter(|message| !message.is_empty());
    if let Some(message) = message {
        message.chars().take(240).collect()
    } else {
        let trimmed = body.trim();
        if trimmed.is_empty() {
            "no details returned".to_owned()
        } else {
            trimmed.chars().take(240).collect()
        }
    }
}

async fn ensure_profile_success(response: reqwest::Response, action: &str) -> Result<(), Error> {
    let status = response.status();
    if status.is_success() {
        return Ok(());
    }
    if status == reqwest::StatusCode::UNAUTHORIZED {
        return Err(Error::NoSession);
    }
    let body = response.text().await.unwrap_or_default();
    Err(Error::Profile(format!(
        "{action} failed ({status}): {}",
        mojang_error_detail(&body)
    )))
}

/// Lists the account's skins and owned capes using its Minecraft access token.
pub async fn account_textures(account_uuid: &str) -> Result<AccountTextures, Error> {
    let token = minecraft_access_token(account_uuid).await?;
    let client = client()?;
    let response = client
        .get(MC_PROFILE_URL)
        .bearer_auth(&token)
        .timeout(Duration::from_secs(15))
        .send()
        .await
        .map_err(|err| Error::Http(err.to_string()))?;
    let status = response.status();
    if status == reqwest::StatusCode::UNAUTHORIZED {
        return Err(Error::NoSession);
    }
    if !status.is_success() {
        let body = response.text().await.unwrap_or_default();
        return Err(Error::Profile(format!(
            "loading profile textures failed ({status}): {}",
            mojang_error_detail(&body)
        )));
    }
    let profile: McProfileTextures = response
        .json()
        .await
        .map_err(|err| Error::Profile(format!("invalid profile textures JSON: {err}")))?;
    let mut skins = Vec::new();
    for skin in profile.skins {
        if skin.id.is_empty() || skin.url.is_empty() {
            continue;
        }
        let url = validated_skin_url(&skin.url)?;
        skins.push(AccountSkin {
            id: skin.id,
            active: skin.state.eq_ignore_ascii_case("active"),
            variant: normalize_variant(&skin.variant),
            url,
        });
    }
    let mut capes = Vec::new();
    for cape in profile.capes {
        if cape.id.is_empty() || cape.url.is_empty() {
            continue;
        }
        let url = validated_skin_url(&cape.url)?;
        capes.push(AccountCape {
            id: cape.id,
            active: cape.state.eq_ignore_ascii_case("active"),
            alias: if cape.alias.trim().is_empty() {
                "Cape".to_owned()
            } else {
                cape.alias.trim().to_owned()
            },
            url,
        });
    }
    Ok(AccountTextures { skins, capes })
}

/// Uploads a 64x64 or 64x32 skin PNG as the account's active Minecraft skin.
pub async fn upload_skin(account_uuid: &str, png_bytes: &[u8], variant: &str) -> Result<(), Error> {
    let variant = validate_variant(variant)?;
    validate_skin_png(png_bytes)?;
    let token = minecraft_access_token(account_uuid).await?;
    let client = client()?;
    let (content_type, body) = multipart_skin_body(png_bytes, variant);
    let response = client
        .post(MC_SKINS_URL)
        .bearer_auth(&token)
        .header(reqwest::header::CONTENT_TYPE, content_type)
        .timeout(Duration::from_secs(30))
        .body(body)
        .send()
        .await
        .map_err(|err| Error::Http(err.to_string()))?;
    ensure_profile_success(response, "Uploading skin").await
}

/// Removes the active skin from the account's Minecraft profile.
pub async fn reset_skin(account_uuid: &str) -> Result<(), Error> {
    let token = minecraft_access_token(account_uuid).await?;
    let client = client()?;
    let response = client
        .delete(MC_ACTIVE_SKIN_URL)
        .bearer_auth(&token)
        .timeout(Duration::from_secs(20))
        .send()
        .await
        .map_err(|err| Error::Http(err.to_string()))?;
    ensure_profile_success(response, "Resetting skin").await
}

fn validate_cape_id(cape_id: &str) -> Result<(), Error> {
    if cape_id.is_empty()
        || cape_id.len() > 128
        || !cape_id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    {
        return Err(Error::Skin("invalid cape id".to_owned()));
    }
    Ok(())
}

/// Equips an owned cape by id, or removes the active cape when `cape_id` is None.
pub async fn set_active_cape(account_uuid: &str, cape_id: Option<&str>) -> Result<(), Error> {
    if let Some(id) = cape_id {
        validate_cape_id(id)?;
    }
    let token = minecraft_access_token(account_uuid).await?;
    let client = client()?;
    let response = match cape_id {
        Some(id) => client
            .put(MC_ACTIVE_CAPE_URL)
            .bearer_auth(&token)
            .json(&serde_json::json!({ "capeId": id }))
            .timeout(Duration::from_secs(20))
            .send()
            .await
            .map_err(|err| Error::Http(err.to_string()))?,
        None => client
            .delete(MC_ACTIVE_CAPE_URL)
            .bearer_auth(&token)
            .timeout(Duration::from_secs(20))
            .send()
            .await
            .map_err(|err| Error::Http(err.to_string()))?,
    };
    ensure_profile_success(response, "Updating cape").await
}

/// Fetches a validated Mojang texture PNG as a data URL for local previews.
pub async fn fetch_texture_data_url(texture_url: &str) -> Result<String, Error> {
    let url = validated_skin_url(texture_url)?;
    let client = client()?;
    let response = client
        .get(&url)
        .timeout(Duration::from_secs(10))
        .send()
        .await
        .map_err(|err| Error::Http(err.to_string()))?;
    let status = response.status();
    if !status.is_success() {
        return Err(Error::Skin(format!("texture HTTP {status}")));
    }
    let max_bytes = u64::try_from(MAX_SKIN_BYTES).unwrap_or(u64::MAX);
    if response
        .content_length()
        .is_some_and(|length| length > max_bytes)
    {
        return Err(Error::Skin("texture image is too large".to_owned()));
    }
    let bytes = response
        .bytes()
        .await
        .map_err(|err| Error::Http(err.to_string()))?;
    if bytes.len() > MAX_SKIN_BYTES {
        return Err(Error::Skin("texture image is too large".to_owned()));
    }
    if !bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        return Err(Error::Skin("texture is not a PNG image".to_owned()));
    }
    Ok(skin_data_url(&bytes))
}

fn composite_over(dst: [u8; 4], src: [u8; 4]) -> [u8; 4] {
    let sa = u32::from(src[3]);
    if sa == 0 {
        return dst;
    }
    if sa == 255 {
        return src;
    }
    let da = u32::from(dst[3]);
    let out_a = sa + (da * (255 - sa) + 127) / 255;
    if out_a == 0 {
        return [0, 0, 0, 0];
    }
    let denom = 255 * out_a;
    let channel = |src_channel: u8, dst_channel: u8| -> u8 {
        let numerator =
            u32::from(src_channel) * sa * 255 + u32::from(dst_channel) * da * (255 - sa);
        u8::try_from((numerator + denom / 2) / denom).unwrap_or(u8::MAX)
    };
    [
        channel(src[0], dst[0]),
        channel(src[1], dst[1]),
        channel(src[2], dst[2]),
        u8::try_from(out_a).unwrap_or(u8::MAX),
    ]
}

fn read_rgba_pixel(
    buffer: &[u8],
    line_size: usize,
    color: png::ColorType,
    x: usize,
    y: usize,
) -> Result<[u8; 4], Error> {
    let channels = match color {
        png::ColorType::Grayscale => 1,
        png::ColorType::GrayscaleAlpha => 2,
        png::ColorType::Rgb => 3,
        png::ColorType::Rgba => 4,
        png::ColorType::Indexed => {
            return Err(Error::Skin("unsupported PNG color type".to_owned()));
        }
    };
    let offset = y
        .checked_mul(line_size)
        .and_then(|row| row.checked_add(x.checked_mul(channels)?))
        .ok_or_else(|| Error::Skin("skin pixel out of range".to_owned()))?;
    let pixel = buffer
        .get(offset..offset + channels)
        .ok_or_else(|| Error::Skin("skin pixel out of range".to_owned()))?;
    match color {
        png::ColorType::Grayscale => Ok([pixel[0], pixel[0], pixel[0], 255]),
        png::ColorType::GrayscaleAlpha => Ok([pixel[0], pixel[0], pixel[0], pixel[1]]),
        png::ColorType::Rgb => Ok([pixel[0], pixel[1], pixel[2], 255]),
        png::ColorType::Rgba => Ok([pixel[0], pixel[1], pixel[2], pixel[3]]),
        png::ColorType::Indexed => Err(Error::Skin("unsupported PNG color type".to_owned())),
    }
}

fn crop_skin_face(png_bytes: &[u8]) -> Result<Vec<u8>, Error> {
    let mut decoder = png::Decoder::new(Cursor::new(png_bytes));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder
        .read_info()
        .map_err(|err| Error::Skin(format!("invalid skin PNG: {err}")))?;
    let buffer_size = reader
        .output_buffer_size()
        .ok_or_else(|| Error::Skin("skin image is too large".to_owned()))?;
    let mut buffer = vec![0u8; buffer_size];
    let frame = reader
        .next_frame(&mut buffer)
        .map_err(|err| Error::Skin(format!("could not decode skin PNG: {err}")))?;
    if frame.width < 64 || frame.height < 32 {
        return Err(Error::Skin("skin image is smaller than 64x32".to_owned()));
    }

    let mut pixels = Vec::with_capacity(8 * 8 * 4);
    for y in 0..8 {
        for x in 0..8 {
            let face = read_rgba_pixel(&buffer, frame.line_size, frame.color_type, 8 + x, 8 + y)?;
            let hat = read_rgba_pixel(&buffer, frame.line_size, frame.color_type, 40 + x, 8 + y)?;
            pixels.extend_from_slice(&composite_over(face, hat));
        }
    }

    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, 8, 8);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder
            .write_header()
            .map_err(|err| Error::Skin(format!("encode face PNG: {err}")))?;
        writer
            .write_image_data(&pixels)
            .map_err(|err| Error::Skin(format!("encode face PNG: {err}")))?;
        writer
            .finish()
            .map_err(|err| Error::Skin(format!("encode face PNG: {err}")))?;
    }
    Ok(out)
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

    fn encode_rgba_png(width: u32, height: u32, pixels: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut out, width, height);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder
                .write_header()
                .unwrap_or_else(|err| panic!("write header: {err}"));
            writer
                .write_image_data(pixels)
                .unwrap_or_else(|err| panic!("write pixels: {err}"));
            writer
                .finish()
                .unwrap_or_else(|err| panic!("finish PNG: {err}"));
        }
        out
    }

    fn decode_rgba_png(png_bytes: &[u8]) -> (u32, u32, Vec<u8>) {
        let mut decoder = png::Decoder::new(Cursor::new(png_bytes));
        decoder.set_transformations(png::Transformations::normalize_to_color8());
        let mut reader = decoder
            .read_info()
            .unwrap_or_else(|err| panic!("read info: {err}"));
        let size = reader
            .output_buffer_size()
            .unwrap_or_else(|| panic!("no output buffer size"));
        let mut buf = vec![0u8; size];
        let info = reader
            .next_frame(&mut buf)
            .unwrap_or_else(|err| panic!("decode frame: {err}"));
        assert_eq!(info.color_type, png::ColorType::Rgba);
        (info.width, info.height, buf[..info.buffer_size()].to_vec())
    }

    fn put_pixel(pixels: &mut [u8], width: usize, x: usize, y: usize, color: [u8; 4]) {
        let offset = (y * width + x) * 4;
        pixels[offset..offset + 4].copy_from_slice(&color);
    }

    fn pixel_at(pixels: &[u8], width: usize, x: usize, y: usize) -> [u8; 4] {
        let offset = (y * width + x) * 4;
        [
            pixels[offset],
            pixels[offset + 1],
            pixels[offset + 2],
            pixels[offset + 3],
        ]
    }

    #[test]
    fn client_id_is_configured() {
        assert_eq!(CLIENT_ID.len(), 36);
        assert_eq!(keyring_entry("abc"), "msa:abc");
    }

    #[test]
    fn crop_skin_face_composites_hat_over_face() {
        // 64x32 is the legacy skin layout; 64x64 uses the same upper-left layout.
        let mut skin = vec![0u8; 64 * 32 * 4];
        for y in 8..16 {
            for x in 8..16 {
                put_pixel(&mut skin, 64, x, y, [200, 50, 40, 255]);
            }
        }
        // Opaque hat pixel, then a semi-transparent hat pixel two columns over.
        put_pixel(&mut skin, 64, 40, 8, [10, 20, 30, 255]);
        put_pixel(&mut skin, 64, 42, 8, [0, 0, 255, 128]);
        let png = encode_rgba_png(64, 32, &skin);

        let face_png = crop_skin_face(&png).unwrap_or_else(|err| panic!("crop skin: {err}"));
        let (width, height, pixels) = decode_rgba_png(&face_png);
        assert_eq!((width, height), (8, 8));
        assert_eq!(pixel_at(&pixels, 8, 0, 0), [10, 20, 30, 255]);
        assert_eq!(pixel_at(&pixels, 8, 1, 0), [200, 50, 40, 255]);
        assert_eq!(pixel_at(&pixels, 8, 2, 0), [100, 25, 148, 255]);
        assert!(skin_data_url(&face_png).starts_with("data:image/png;base64,"));
    }

    #[test]
    fn crop_skin_face_rejects_too_small_images() {
        let small = encode_rgba_png(32, 32, &vec![255u8; 32 * 32 * 4]);
        assert!(matches!(crop_skin_face(&small), Err(Error::Skin(_))));
    }

    #[test]
    fn skin_profile_payload_accepts_mojang_textures_host() {
        let payload =
            r#"{"textures":{"SKIN":{"url":"http://textures.minecraft.net/texture/abc"}}}"#;
        let profile = SessionProfile {
            properties: vec![ProfileProperty {
                name: "textures".to_owned(),
                value: STANDARD.encode(payload),
            }],
        };
        let url = skin_url_from_profile(&profile).unwrap_or_else(|err| panic!("parse: {err}"));
        assert_eq!(
            url.as_deref(),
            Some("https://textures.minecraft.net/texture/abc")
        );
        assert!(validated_skin_url("https://example.com/texture/abc").is_err());
        assert!(normalize_account_id("not-a-uuid").is_err());
    }

    #[test]
    fn validates_skin_uploads_and_multipart_body() {
        let png = encode_rgba_png(64, 64, &vec![0u8; 64 * 64 * 4]);
        assert!(validate_skin_png(&png).is_ok());
        assert_eq!(validate_variant("CLASSIC").unwrap_or("?"), "classic");
        assert_eq!(validate_variant("Slim").unwrap_or("?"), "slim");
        assert!(validate_variant("wide").is_err());

        let small = encode_rgba_png(32, 32, &vec![0u8; 32 * 32 * 4]);
        assert!(validate_skin_png(&small).is_err());
        assert!(validate_skin_png(b"not a png").is_err());
        assert!(validate_skin_png(&vec![0u8; MAX_SKIN_UPLOAD_BYTES + 1]).is_err());

        let (content_type, body) = multipart_skin_body(&png, "slim");
        let boundary = content_type
            .strip_prefix("multipart/form-data; boundary=")
            .unwrap_or_else(|| panic!("unexpected content type: {content_type}"));
        let text = String::from_utf8_lossy(&body);
        assert!(text.contains("name=\"variant\"\r\n\r\nslim\r\n"));
        assert!(text.contains("name=\"file\"; filename=\"skin.png\""));
        assert!(text.contains(&format!("--{boundary}--\r\n")));
        assert!(body.windows(png.len()).any(|window| window == png));

        let preview =
            skin_face_data_url_from_png(&png).unwrap_or_else(|err| panic!("face preview: {err}"));
        assert!(preview.starts_with("data:image/png;base64,"));
    }

    #[test]
    fn extracts_mojang_error_messages_and_validates_capes() {
        assert_eq!(
            mojang_error_detail(r#"{"errorMessage":"Invalid skin file"}"#),
            "Invalid skin file"
        );
        assert_eq!(
            mojang_error_detail(r#"{"error":"NOT_FOUND","message":"Cape not owned"}"#),
            "NOT_FOUND"
        );
        assert_eq!(mojang_error_detail("plain failure"), "plain failure");
        assert_eq!(mojang_error_detail(""), "no details returned");
        assert!(validate_cape_id("migrator-2021").is_ok());
        assert!(validate_cape_id("").is_err());
        assert!(validate_cape_id("../cape").is_err());
    }
}
