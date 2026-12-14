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

/// Scrubs user home directory paths and usernames before logs or errors leave the host.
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
    sanitized
}
