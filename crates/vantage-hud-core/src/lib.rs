use thiserror::Error;
use vantage_core::Anchor9;
use vantage_ipc::HudIpcMessage;

#[path = "tokens.generated.rs"]
pub mod tokens;

#[derive(Debug, Error)]
pub enum Error {
    #[error("OpenGL context is not active")]
    NoGlContext,
    #[error(transparent)]
    Ipc(#[from] vantage_ipc::Error),
}

/// Snaps a screen coordinate to the canonical 8px Magnetic HUD Canvas grid.
#[must_use]
pub fn snap_to_grid(coord_px: f32) -> f32 {
    let step = tokens::layout::HUD_SNAP_GRID;
    (coord_px / step).round() * step
}

/// Builds a typed IPC anchor update message for live Desktop ↔ In-Game sync.
#[must_use]
pub fn make_anchor_update(widget_id: impl Into<String>, anchor: Anchor9) -> HudIpcMessage {
    HudIpcMessage::UpdateWidgetAnchor {
        widget_id: widget_id.into(),
        anchor,
    }
}
