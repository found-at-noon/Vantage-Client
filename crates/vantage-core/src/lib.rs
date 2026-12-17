use serde::{Deserialize, Serialize};

/// Stable, redacted error payload returned across the Tauri IPC boundary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub struct UiError {
    pub code: String,
    pub message: String,
    pub remediation: Option<String>,
}

/// Minecraft release era used by Preflight Guard and Version filtering.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum McEra {
    /// 1.7.10 – 1.12.2 (Java 8, OpenGL 2.1 fallback)
    LegacyPvp,
    /// 1.13 – 1.19.4 (Java 17)
    Classic,
    /// 1.20+ (Java 21+)
    Modern,
    /// Development snapshots
    Snapshot,
}

/// Supported mod loader ecosystems.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum LoaderKind {
    VantageCore,
    Fabric,
    Ornithe,
    NeoForge,
    Forge,
    Quilt,
    Vanilla,
}

/// Renderer preference stored per profile. `Auto` prefers `VulkanMod` when the
/// game version and loader support it, otherwise OpenGL.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum RendererPreference {
    #[default]
    Auto,
    Vulkan,
    Opengl,
}

impl RendererPreference {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Vulkan => "vulkan",
            Self::Opengl => "opengl",
        }
    }
}

/// 9-point responsive screen anchoring for resolution-independent HUD widgets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[cfg_attr(feature = "specta", derive(specta::Type))]
pub enum Anchor9 {
    TopLeft,
    TopCenter,
    TopRight,
    MiddleLeft,
    Center,
    MiddleRight,
    BottomLeft,
    BottomCenter,
    BottomRight,
}

impl Anchor9 {
    /// Returns the horizontal and vertical axis weights (`0.0` = min, `1.0` = max).
    #[must_use]
    pub const fn weights(self) -> (f32, f32) {
        match self {
            Self::TopLeft => (0.0, 0.0),
            Self::TopCenter => (0.5, 0.0),
            Self::TopRight => (1.0, 0.0),
            Self::MiddleLeft => (0.0, 0.5),
            Self::Center => (0.5, 0.5),
            Self::MiddleRight => (1.0, 0.5),
            Self::BottomLeft => (0.0, 1.0),
            Self::BottomCenter => (0.5, 1.0),
            Self::BottomRight => (1.0, 1.0),
        }
    }
}

/// Scrubs user home directory paths, usernames, and credential-like tokens
/// before logs or errors leave the host.
#[must_use]
pub fn redact(input: &str) -> String {
    let mut sanitized = input.to_owned();
    for env_key in ["USERPROFILE", "HOME", "USERNAME", "USER"] {
        if let Ok(secret) = std::env::var(env_key)
            && !secret.is_empty()
            && secret.len() >= 3
        {
            sanitized = sanitized.replace(&secret, "<REDACTED>");
        }
    }
    scrub_tokens(&sanitized)
}

const SECRET_KEYS: &[&str] = &[
    "access_token",
    "accesstoken",
    "refresh_token",
    "refreshtoken",
    "identitytoken",
    "identity_token",
    "authorization",
    "client_secret",
    "clientsecret",
    "password",
    "passwd",
];

fn starts_with_ascii_ci(haystack: &str, needle: &str) -> bool {
    haystack.len() >= needle.len()
        && haystack.as_bytes()[..needle.len()].eq_ignore_ascii_case(needle.as_bytes())
}

fn secret_delimiter(byte: u8) -> bool {
    byte.is_ascii_whitespace()
        || matches!(
            byte,
            b')' | b']' | b'}' | b',' | b'"' | b'\'' | b'<' | b'>' | b'&' | b';'
        )
        || !byte.is_ascii()
}

fn identifier_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

#[allow(clippy::too_many_lines)]
fn scrub_tokens(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut output = String::with_capacity(input.len());
    let mut index = 0;
    while index < bytes.len() {
        let rest = &input[index..];
        let at_boundary = index == 0 || !identifier_byte(bytes[index - 1]);

        if at_boundary && starts_with_ascii_ci(rest, "token:") {
            output.push_str("token:<REDACTED>");
            index += "token:".len();
            while index < bytes.len() && !secret_delimiter(bytes[index]) {
                index += 1;
            }
            continue;
        }

        if at_boundary && starts_with_ascii_ci(rest, "bearer ") {
            output.push_str("Bearer <REDACTED>");
            index += "bearer ".len();
            while index < bytes.len() && !secret_delimiter(bytes[index]) {
                index += 1;
            }
            continue;
        }

        let mut matched_key = false;
        if at_boundary {
            for key in SECRET_KEYS {
                if !starts_with_ascii_ci(rest, key) {
                    continue;
                }
                let key_end = index + key.len();
                let mut cursor = key_end;
                while cursor < bytes.len() && bytes[cursor].is_ascii_whitespace() {
                    cursor += 1;
                }
                // JSON-style `"key": "value"`: consume the closing key quote.
                if cursor < bytes.len() && matches!(bytes[cursor], b'"' | b'\'') {
                    cursor += 1;
                    while cursor < bytes.len() && bytes[cursor].is_ascii_whitespace() {
                        cursor += 1;
                    }
                }
                let Some(separator) = bytes.get(cursor).copied() else {
                    continue;
                };
                if !matches!(separator, b'=' | b':') {
                    continue;
                }
                cursor += 1;
                while cursor < bytes.len()
                    && bytes[cursor].is_ascii_whitespace()
                    && bytes[cursor] != b'\n'
                    && bytes[cursor] != b'\r'
                {
                    cursor += 1;
                }
                let value_start = cursor;
                output.push_str(&input[index..value_start]);
                if value_start < bytes.len() && matches!(bytes[value_start], b'"' | b'\'') {
                    let quote = bytes[value_start];
                    let mut value_end = value_start + 1;
                    while value_end < bytes.len()
                        && bytes[value_end] != quote
                        && !matches!(bytes[value_end], b'\n' | b'\r')
                    {
                        value_end += 1;
                    }
                    output.push(quote as char);
                    output.push_str("<REDACTED>");
                    output.push(quote as char);
                    index = value_end;
                    if index < bytes.len() && bytes[index] == quote {
                        index += 1;
                    }
                } else {
                    let mut value_end = value_start;
                    while value_end < bytes.len() {
                        let byte = bytes[value_end];
                        if key.eq_ignore_ascii_case("authorization") {
                            if matches!(byte, b'\n' | b'\r' | b'"' | b'\'' | b'}' | b',') {
                                break;
                            }
                        } else if secret_delimiter(byte) {
                            break;
                        }
                        value_end += 1;
                    }
                    output.push_str("<REDACTED>");
                    index = value_end;
                }
                matched_key = true;
                break;
            }
        }
        if matched_key {
            continue;
        }

        if at_boundary && starts_with_ascii_ci(rest, "eyJ") {
            let mut end = index;
            let mut dots = 0_u8;
            while end < bytes.len() && !secret_delimiter(bytes[end]) {
                if bytes[end] == b'.' {
                    dots = dots.saturating_add(1);
                }
                end += 1;
            }
            if dots >= 2 && end.saturating_sub(index) >= 20 {
                output.push_str("<REDACTED>");
                index = end;
                continue;
            }
        }

        let Some(character) = rest.chars().next() else {
            break;
        };
        output.push(character);
        index += character.len_utf8();
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_tokens_and_authorization_values() {
        let log = "[12:00:00] (Session ID is token:SECRET123:00000000-0000-0000-0000-000000000001)\n\
                   Authorization: Bearer header.secret.value\n\
                   {\"accessToken\":\"ACCESS-SECRET\",\"name\":\"Player\"}\n\
                   refresh_token=REFRESH-SECRET&next=1\n\
                   jwt eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0In0.signaturevalue\n\
                   keeping unicode Ã© safely";
        let sanitized = redact(log);
        assert!(!sanitized.contains("SECRET123"));
        assert!(!sanitized.contains("header.secret.value"));
        assert!(!sanitized.contains("ACCESS-SECRET"));
        assert!(!sanitized.contains("REFRESH-SECRET"));
        assert!(!sanitized.contains("eyJhbGciOiJIUzI1NiJ9"));
        assert!(sanitized.contains("token:<REDACTED>"));
        assert!(sanitized.contains("Authorization: <REDACTED>"));
        assert!(sanitized.contains("\"accessToken\":\"<REDACTED>\""));
        assert!(sanitized.contains("\"name\":\"Player\""));
        assert!(sanitized.contains("unicode Ã© safely"));
        assert!(sanitized.contains("next=1"));
    }
}
