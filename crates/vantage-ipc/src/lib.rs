use serde::{Deserialize, Serialize};
use thiserror::Error;
use vantage_core::Anchor9;

#[derive(Debug, Error)]
pub enum Error {
    #[error("IPC authentication nonce rejected")]
    Unauthorized,
    #[error("IPC transport error: {0}")]
    Io(#[from] std::io::Error),
}

/// Bumped whenever the Launcher ↔ In-Game wire schema changes.
pub const PROTOCOL_VERSION: u16 = 1;

/// Local endpoint name shared by the launcher and `vantage-hud-core`.
///
/// Resolves to a Windows named pipe or a Unix domain socket in the runtime dir.
#[must_use]
pub fn endpoint_name(nonce: &str) -> String {
    format!("vantage-hud-{nonce}")
}

/// Wire message exchanged between Desktop HUD Studio and `vantage-hud-core`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum HudIpcMessage {
    Hello { nonce: String, protocol: u16 },
    UpdateWidgetAnchor { widget_id: String, anchor: Anchor9 },
    UpdateWidgetOffset { widget_id: String, x: i32, y: i32 },
    SetWidgetEnabled { widget_id: String, enabled: bool },
    SwitchPreset { preset_name: String },
}
