// Hand-written JNI/OpenGL FFI is confined to `vantage-hud-core` (AGENTS.md §1);
// every unsafe block inside carries its own SAFETY comment.
#![allow(unsafe_code)]

use std::sync::Mutex;

use jni::JNIEnv;
use jni::objects::{JByteArray, JClass};
use jni::sys::{jboolean, jfloat};
use thiserror::Error;
use vantage_core::Anchor9;
use vantage_ipc::HudIpcMessage;

mod overlay;
mod render;

#[path = "tokens.generated.rs"]
pub mod tokens;

use overlay::OverlayRenderer;
use render::{FpsWidget, Renderer, WidgetDto};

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

struct HudState {
    widget: Option<FpsWidget>,
    renderer: Option<Renderer>,
    renderer_attempted: bool,
    overlay: Option<OverlayRenderer>,
    overlay_attempted: bool,
    configured: bool,
}

static HUD: Mutex<HudState> = Mutex::new(HudState {
    widget: None,
    renderer: None,
    renderer_attempted: false,
    overlay: None,
    overlay_attempted: false,
    configured: false,
});

/// Parses the launcher's HUD layout JSON into the in-game FPS widget config.
pub fn parse_layout(bytes: &[u8]) -> Option<FpsWidget> {
    let widgets: Vec<WidgetDto> = serde_json::from_slice(bytes).ok()?;
    let fps = widgets.into_iter().find(|widget| widget.id == "fps");
    Some(fps.map_or_else(FpsWidget::default, FpsWidget::from_dto))
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_vantage_agent_HudBridge_nativeConfigure(
    env: JNIEnv,
    _class: JClass,
    layout: JByteArray,
) {
    let Ok(bytes) = env.convert_byte_array(&layout) else {
        return;
    };
    let Some(widget) = parse_layout(&bytes) else {
        return;
    };
    if std::env::var_os("VANTAGE_HUD_DEBUG").is_some() {
        eprintln!(
            "[Vantage HUD] layout: fps enabled={} anchor={} at ({}, {}) scale={}",
            widget.enabled, widget.anchor, widget.x, widget.y, widget.scale
        );
    }
    if let Ok(mut state) = HUD.lock() {
        state.widget = Some(widget);
        state.configured = true;
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_vantage_agent_HudBridge_nativeFrame(
    _env: JNIEnv,
    _class: JClass,
    fps: jfloat,
    visible: jboolean,
) {
    if visible == 0 {
        return;
    }
    let Ok(mut state) = HUD.lock() else {
        return;
    };
    if !state.renderer_attempted {
        state.renderer_attempted = true;
        state.renderer = Renderer::init();
        if state.renderer.is_none() && std::env::var_os("VANTAGE_HUD_DEBUG").is_some() {
            eprintln!("[Vantage HUD] renderer init failed");
        }
    }
    let Some(renderer) = state.renderer.as_ref() else {
        return;
    };
    let widget = state.widget.clone().unwrap_or_default();
    renderer.draw(&widget, fps);
}

/// Draws the HUD through a click-through `Win32` layered window. Used when the
/// game presents with Vulkan (`VulkanMod` / Polydium), where no OpenGL context
/// exists for the in-game renderer.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_vantage_agent_HudBridge_nativeFrameOverlay(
    _env: JNIEnv,
    _class: JClass,
    fps: jfloat,
    visible: jboolean,
) {
    let Ok(mut state) = HUD.lock() else {
        return;
    };
    if visible == 0 {
        if let Some(overlay) = state.overlay.as_mut() {
            overlay.hide();
        }
        return;
    }
    if !state.overlay_attempted {
        state.overlay_attempted = true;
        state.overlay = OverlayRenderer::new();
        if std::env::var_os("VANTAGE_HUD_DEBUG").is_some() {
            if state.overlay.is_some() {
                eprintln!("[Vantage HUD] overlay renderer initialized");
            } else {
                eprintln!("[Vantage HUD] overlay renderer init failed");
            }
        }
    }
    let widget = state.widget.clone().unwrap_or_default();
    let Some(overlay) = state.overlay.as_mut() else {
        return;
    };
    overlay.draw(&widget, fps);
}

/// Polls Right Shift natively for Vulkan present hooks, which have no portable
/// LWJGL window handle parameter to pass to the keyboard helper.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_vantage_agent_HudBridge_nativeRightShiftDown(
    _env: JNIEnv,
    _class: JClass,
) -> jboolean {
    u8::from(overlay::right_shift_down())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_fps_widget_from_layout() {
        let layout = br#"[
            {"id":"cps","enabled":true,"anchor":"top_right","x":12,"y":12,"scale":1,"opacity":0.5},
            {"id":"fps","enabled":false,"anchor":"bottom_right","x":8,"y":10,"scale":1.5,"opacity":0.7}
        ]"#;
        let widget = parse_layout(layout).unwrap_or_else(|| panic!("fps widget"));
        assert!(!widget.enabled);
        assert_eq!(widget.anchor, "bottom_right");
        assert!((widget.scale - 1.5).abs() < f32::EPSILON);
        assert!((widget.opacity - 0.7).abs() < f32::EPSILON);
    }

    #[test]
    fn defaults_when_layout_is_missing_fps() {
        let widget = parse_layout(b"[]").unwrap_or_else(|| panic!("default widget"));
        assert!(widget.enabled);
        assert_eq!(widget.anchor, "top_left");
    }
}
