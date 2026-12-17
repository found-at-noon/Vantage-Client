// Hand-written JNI/OpenGL FFI is confined to `vantage-hud-core` (AGENTS.md §1);
// every unsafe block inside carries its own SAFETY comment.
#![allow(unsafe_code)]
#![allow(clippy::large_types_passed_by_value)]

use std::sync::{Mutex, Once};
use std::time::Instant;

use jni::JNIEnv;
use jni::objects::{JByteArray, JClass, JString};
use jni::sys::{jboolean, jfloat, jint};
use thiserror::Error;
use vantage_core::Anchor9;
use vantage_ipc::HudIpcMessage;

mod input;
mod ipc;
mod overlay;
mod render;

#[path = "tokens.generated.rs"]
pub mod tokens;

use input::InputState;
use overlay::OverlayRenderer;
use render::{
    BENCHMARK_GRAPH_SAMPLES, BenchmarkOverlay, GameState, HudFrame, HudLayout, Renderer, WidgetDto,
};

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
    layout: HudLayout,
    input: InputState,
    game: GameState,
    benchmark: BenchmarkOverlay,
    benchmark_last_sample: Option<Instant>,
    renderer: Option<Renderer>,
    renderer_attempted: bool,
    overlay: Option<OverlayRenderer>,
    overlay_attempted: bool,
}

static IPC_START: Once = Once::new();
static HUD: Mutex<HudState> = Mutex::new(HudState {
    layout: HudLayout {
        widgets: Vec::new(),
    },
    input: InputState {
        mask: 0,
        clicks: std::collections::VecDeque::new(),
    },
    game: GameState {
        valid: false,
        x: 0,
        y: 0,
        z: 0,
        armor: 0,
        durability: 0,
        reach: 0.0,
    },
    benchmark: BenchmarkOverlay {
        active: false,
        recording: false,
        remaining: 0.0,
        samples: [0.0; BENCHMARK_GRAPH_SAMPLES],
        sample_count: 0,
        avg_fps: 0.0,
        one_percent_low: 0.0,
        peak_fps: 0.0,
        p95_ms: 0.0,
        p99_ms: 0.0,
        slow_frame_pct: 0.0,
        stats_valid: false,
    },
    benchmark_last_sample: None,
    renderer: None,
    renderer_attempted: false,
    overlay: None,
    overlay_attempted: false,
});

/// Parses the launcher's HUD layout JSON into widget configs. Missing FPS keeps
/// the historical default so older layouts still render something.
#[must_use]
pub fn parse_layout(bytes: &[u8]) -> Option<HudLayout> {
    let widgets: Vec<WidgetDto> = serde_json::from_slice(bytes).ok()?;
    Some(HudLayout::from_dtos(widgets))
}

fn apply_layout_bytes(state: &mut HudState, bytes: &[u8]) -> Option<usize> {
    let layout = parse_layout(bytes)?;
    let count = layout.widgets.len();
    if std::env::var_os("VANTAGE_HUD_DEBUG").is_some() {
        let enabled: Vec<&str> = layout
            .widgets
            .iter()
            .filter(|widget| widget.enabled)
            .map(|widget| widget.id.as_str())
            .collect();
        eprintln!(
            "[Vantage HUD] layout: {count} widgets, enabled=[{}]",
            enabled.join(", ")
        );
    }
    state.layout = layout;
    Some(count)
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
    if let Ok(mut state) = HUD.lock() {
        let _ = apply_layout_bytes(&mut state, &bytes);
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_vantage_agent_HudBridge_nativeStartIpc(
    mut env: JNIEnv,
    _class: JClass,
    nonce: JString,
) {
    let Ok(nonce) = env.get_string(&nonce) else {
        return;
    };
    let nonce = String::from(nonce);
    if nonce.is_empty() {
        return;
    }
    IPC_START.call_once(|| ipc::start(nonce));
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_vantage_agent_HudBridge_nativeInput(
    _env: JNIEnv,
    _class: JClass,
    key: jint,
    pressed: jboolean,
) {
    if let Ok(mut state) = HUD.lock() {
        state.input.set_key(key, pressed != 0, Instant::now());
    }
}

#[allow(clippy::cast_possible_truncation)]
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_vantage_agent_HudBridge_nativeGameState(
    _env: JNIEnv,
    _class: JClass,
    valid: jboolean,
    x: jfloat,
    y: jfloat,
    z: jfloat,
    armor: jint,
    durability: jint,
    reach: jfloat,
) {
    if let Ok(mut state) = HUD.lock() {
        state.game = if valid != 0 {
            GameState {
                valid: true,
                x: x.floor() as i32,
                y: y.floor() as i32,
                z: z.floor() as i32,
                armor,
                durability,
                reach,
            }
        } else {
            GameState::default()
        };
    }
}

fn finite_non_negative(value: f32) -> f32 {
    if value.is_finite() {
        value.max(0.0)
    } else {
        0.0
    }
}

#[allow(clippy::too_many_arguments)]
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_vantage_agent_HudBridge_nativeBenchmark(
    _env: JNIEnv,
    _class: JClass,
    active: jboolean,
    recording: jboolean,
    remaining: jfloat,
    fps: jfloat,
    avg_fps: jfloat,
    p1_low_fps: jfloat,
    peak_fps: jfloat,
    p95_ms: jfloat,
    p99_ms: jfloat,
    slow_pct: jfloat,
    stats_valid: jboolean,
) {
    let Ok(mut state) = HUD.lock() else {
        return;
    };
    if active == 0 {
        state.benchmark = BenchmarkOverlay::default();
        state.benchmark_last_sample = None;
        return;
    }
    let remaining = finite_non_negative(remaining);
    if state.benchmark.active {
        state.benchmark.active = true;
        state.benchmark.recording = recording != 0;
        state.benchmark.remaining = remaining;
    } else {
        state.benchmark = BenchmarkOverlay {
            active: true,
            recording: recording != 0,
            remaining,
            ..BenchmarkOverlay::default()
        };
        state.benchmark_last_sample = None;
    }
    let valid = stats_valid != 0;
    state.benchmark.stats_valid = valid;
    state.benchmark.avg_fps = if valid {
        finite_non_negative(avg_fps)
    } else {
        0.0
    };
    state.benchmark.one_percent_low = if valid {
        finite_non_negative(p1_low_fps)
    } else {
        0.0
    };
    state.benchmark.peak_fps = if valid {
        finite_non_negative(peak_fps)
    } else {
        0.0
    };
    state.benchmark.p95_ms = if valid {
        finite_non_negative(p95_ms)
    } else {
        0.0
    };
    state.benchmark.p99_ms = if valid {
        finite_non_negative(p99_ms)
    } else {
        0.0
    };
    state.benchmark.slow_frame_pct = if valid {
        finite_non_negative(slow_pct)
    } else {
        0.0
    };
    let now = Instant::now();
    let due = state
        .benchmark_last_sample
        .is_none_or(|last| now.duration_since(last).as_millis() >= 500);
    if due && fps.is_finite() && fps > 0.0 {
        state.benchmark.push_sample(fps);
        state.benchmark_last_sample = Some(now);
    }
}

fn current_frame(state: &mut HudState, fps: f32) -> HudFrame {
    let now = Instant::now();
    HudFrame {
        fps,
        cps: state.input.cps(now),
        input_mask: state.input.mask(),
        game: state.game,
        benchmark: state.benchmark,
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
    let frame = current_frame(&mut state, fps);
    let layout = if state.layout.widgets.is_empty() {
        HudLayout::default()
    } else {
        state.layout.clone()
    };
    let Some(renderer) = state.renderer.as_ref() else {
        return;
    };
    renderer.draw(&layout, frame);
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
    state
        .input
        .apply_mask(overlay::poll_input_mask(), Instant::now());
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
    let frame = current_frame(&mut state, fps);
    let layout = if state.layout.widgets.is_empty() {
        HudLayout::default()
    } else {
        state.layout.clone()
    };
    let Some(overlay) = state.overlay.as_mut() else {
        return;
    };
    overlay.draw(&layout, frame);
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

/// Requests a normal window close (`WM_CLOSE`) for the automated benchmark
/// auto-exit path so the game releases its OpenGL context cleanly.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_vantage_agent_HudBridge_nativeRequestClose(
    _env: JNIEnv,
    _class: JClass,
) -> jboolean {
    u8::from(overlay::request_game_close())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_widgets_from_layout() {
        let layout = br#"[
            {"id":"cps","enabled":true,"anchor":"top_right","x":12,"y":12,"scale":1,"opacity":0.5},
            {"id":"fps","enabled":false,"anchor":"bottom_right","x":8,"y":10,"scale":1.5,"opacity":0.7}
        ]"#;
        let parsed = parse_layout(layout).unwrap_or_else(|| panic!("layout"));
        assert_eq!(parsed.widgets.len(), 2);
        let fps = parsed
            .widgets
            .iter()
            .find(|widget| widget.id == "fps")
            .unwrap_or_else(|| panic!("fps widget"));
        assert!(!fps.enabled);
        assert_eq!(fps.anchor, "bottom_right");
        assert!((fps.scale - 1.5).abs() < f32::EPSILON);
        assert!((fps.opacity - 0.7).abs() < f32::EPSILON);
    }

    #[test]
    fn defaults_when_layout_is_missing_fps() {
        let parsed = parse_layout(b"[]").unwrap_or_else(|| panic!("default layout"));
        assert_eq!(parsed.widgets.len(), 1);
        assert!(parsed.widgets[0].enabled);
        assert_eq!(parsed.widgets[0].anchor, "top_left");
    }

    #[test]
    fn live_ipc_requires_nonce_and_applies_layout() {
        let nonce = vantage_ipc::generate_nonce();
        ipc::start(nonce.clone());
        let layout = r#"[
            {"id":"fps","enabled":true,"anchor":"top_left","x":12,"y":12,"scale":1,"opacity":0.6},
            {"id":"keystrokes","enabled":true,"anchor":"top_right","x":12,"y":12,"scale":1,"opacity":0.6},
            {"id":"cps","enabled":true,"anchor":"middle_left","x":12,"y":96,"scale":1,"opacity":0.6}
        ]"#;
        let mut accepted = None;
        for _ in 0..40 {
            if let Ok(count) = vantage_ipc::send_layout(&nonce, layout) {
                accepted = Some(count);
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        assert_eq!(accepted, Some(3));
        assert!(vantage_ipc::send_layout("wrong-nonce", layout).is_err());
        let state = HUD
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        assert!(
            state
                .layout
                .widgets
                .iter()
                .any(|widget| widget.id == "keystrokes" && widget.enabled)
        );
    }
}
