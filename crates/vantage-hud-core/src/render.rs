//! Minimal OpenGL overlay renderer for the in-game HUD.
//!
//! All FFI in this module is hand-written for `vantage-hud-core` (the one
//! crate allowed to hold JNI/OpenGL `unsafe` blocks, see AGENTS.md §1).
#![allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_possible_wrap,
    clippy::too_many_lines,
    clippy::borrow_as_ptr,
    clippy::unnecessary_wraps
)]

use std::ffi::{CStr, CString, c_void};

use serde::Deserialize;

use crate::tokens::colors;

const GL_VERSION: u32 = 0x1F02;
const GL_CONTEXT_PROFILE_MASK: u32 = 0x9126;
const GL_CONTEXT_CORE_PROFILE_BIT: i32 = 0x0001;
const GL_VIEWPORT: u32 = 0x0BA2;
const GL_BLEND: u32 = 0x0BE2;
const GL_DEPTH_TEST: u32 = 0x0B71;
const GL_CULL_FACE: u32 = 0x0B44;
const GL_SCISSOR_TEST: u32 = 0x0C11;
const GL_SRC_ALPHA: u32 = 0x0302;
const GL_ONE_MINUS_SRC_ALPHA: u32 = 0x0303;
const GL_PROJECTION: u32 = 0x1701;
const GL_MODELVIEW: u32 = 0x1700;
const GL_QUADS: u32 = 0x0007;
const GL_TRIANGLES: u32 = 0x0004;
const GL_ENABLE_BIT: u32 = 0x2000;
const GL_COLOR_BUFFER_BIT: u32 = 0x4000;
const GL_CURRENT_BIT: u32 = 0x0001;
const GL_ARRAY_BUFFER: u32 = 0x8892;
const GL_ARRAY_BUFFER_BINDING: u32 = 0x8894;
const GL_BLEND_SRC_RGB: u32 = 0x80C9;
const GL_BLEND_DST_RGB: u32 = 0x80C8;
const GL_BLEND_SRC_ALPHA: u32 = 0x80CB;
const GL_BLEND_DST_ALPHA: u32 = 0x80CA;
const GL_DYNAMIC_DRAW: u32 = 0x88E8;
const GL_FLOAT: u32 = 0x1406;
const GL_VERTEX_SHADER: u32 = 0x8B31;
const GL_FRAGMENT_SHADER: u32 = 0x8B30;
const GL_COMPILE_STATUS: u32 = 0x8B81;
const GL_LINK_STATUS: u32 = 0x8B82;
const GL_CURRENT_PROGRAM: u32 = 0x8B8D;
const GL_VERTEX_ARRAY_BINDING: u32 = 0x85B5;

#[derive(Debug, Clone, Deserialize)]
pub struct WidgetDto {
    pub id: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_anchor")]
    pub anchor: String,
    #[serde(default)]
    pub x: f32,
    #[serde(default)]
    pub y: f32,
    #[serde(default = "default_scale")]
    pub scale: f32,
    #[serde(default = "default_opacity")]
    pub opacity: f32,
}

fn default_true() -> bool {
    true
}
fn default_anchor() -> String {
    "top_left".to_owned()
}
fn default_scale() -> f32 {
    1.0
}
fn default_opacity() -> f32 {
    0.62
}

#[derive(Debug, Clone, PartialEq)]
pub struct WidgetConfig {
    pub id: String,
    pub enabled: bool,
    pub anchor: String,
    pub x: f32,
    pub y: f32,
    pub scale: f32,
    pub opacity: f32,
}

impl WidgetConfig {
    fn from_dto(dto: WidgetDto) -> Self {
        Self {
            id: dto.id,
            enabled: dto.enabled,
            anchor: dto.anchor,
            x: dto.x,
            y: dto.y,
            scale: dto.scale.clamp(0.5, 3.0),
            opacity: dto.opacity.clamp(0.0, 1.0),
        }
    }

    fn default_fps() -> Self {
        Self {
            id: "fps".to_owned(),
            enabled: true,
            anchor: "top_left".to_owned(),
            x: 12.0,
            y: 12.0,
            scale: 1.0,
            opacity: 0.62,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HudLayout {
    pub widgets: Vec<WidgetConfig>,
}

impl Default for HudLayout {
    fn default() -> Self {
        Self {
            widgets: vec![WidgetConfig::default_fps()],
        }
    }
}

impl HudLayout {
    #[must_use]
    pub fn from_dtos(dtos: Vec<WidgetDto>) -> Self {
        let mut widgets: Vec<WidgetConfig> = dtos.into_iter().map(WidgetConfig::from_dto).collect();
        if !widgets.iter().any(|widget| widget.id == "fps") {
            widgets.push(WidgetConfig::default_fps());
        }
        Self { widgets }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct GameState {
    pub valid: bool,
    pub x: i32,
    pub y: i32,
    pub z: i32,
    pub armor: i32,
    pub durability: i32,
    pub reach: f32,
}

pub const BENCHMARK_GRAPH_SAMPLES: usize = 180;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BenchmarkOverlay {
    pub active: bool,
    pub recording: bool,
    pub remaining: f32,
    pub samples: [f32; BENCHMARK_GRAPH_SAMPLES],
    pub sample_count: usize,
    pub avg_fps: f32,
    pub one_percent_low: f32,
    pub peak_fps: f32,
    pub p95_ms: f32,
    pub p99_ms: f32,
    pub slow_frame_pct: f32,
    pub stats_valid: bool,
}

impl Default for BenchmarkOverlay {
    fn default() -> Self {
        Self {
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
        }
    }
}

impl BenchmarkOverlay {
    pub fn push_sample(&mut self, fps: f32) {
        if !fps.is_finite() || fps <= 0.0 {
            return;
        }
        if self.sample_count < BENCHMARK_GRAPH_SAMPLES {
            self.samples[self.sample_count] = fps;
            self.sample_count += 1;
        } else {
            self.samples.copy_within(1.., 0);
            self.samples[BENCHMARK_GRAPH_SAMPLES - 1] = fps;
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HudFrame {
    pub fps: f32,
    pub cps: u32,
    pub input_mask: u8,
    pub game: GameState,
    pub benchmark: BenchmarkOverlay,
}

impl Default for HudFrame {
    fn default() -> Self {
        Self {
            fps: 0.0,
            cps: 0,
            input_mask: 0,
            game: GameState::default(),
            benchmark: BenchmarkOverlay::default(),
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Rect {
    pub(crate) x: f32,
    pub(crate) y: f32,
    pub(crate) w: f32,
    pub(crate) h: f32,
    pub(crate) color: [f32; 4],
}

fn push_rect(rects: &mut Vec<Rect>, x: f32, y: f32, w: f32, h: f32, color: [f32; 4]) {
    if color[3] > 0.0 && w > 0.0 && h > 0.0 {
        rects.push(Rect { x, y, w, h, color });
    }
}

fn glyph(ch: char) -> [u8; 7] {
    match ch.to_ascii_uppercase() {
        'A' => [0x0E, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'B' => [0x1E, 0x11, 0x11, 0x1E, 0x11, 0x11, 0x1E],
        'C' => [0x0E, 0x11, 0x10, 0x10, 0x10, 0x11, 0x0E],
        'D' => [0x1E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x1E],
        'E' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x1F],
        'F' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x10],
        'G' => [0x0E, 0x11, 0x10, 0x17, 0x11, 0x11, 0x0E],
        'H' => [0x11, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'I' => [0x0E, 0x04, 0x04, 0x04, 0x04, 0x04, 0x0E],
        'J' => [0x01, 0x01, 0x01, 0x01, 0x11, 0x11, 0x0E],
        'K' => [0x11, 0x12, 0x14, 0x18, 0x14, 0x12, 0x11],
        'L' => [0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x1F],
        'M' => [0x11, 0x1B, 0x15, 0x15, 0x11, 0x11, 0x11],
        'N' => [0x11, 0x19, 0x15, 0x13, 0x11, 0x11, 0x11],
        'O' => [0x0E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'P' => [0x1E, 0x11, 0x11, 0x1E, 0x10, 0x10, 0x10],
        'Q' => [0x0E, 0x11, 0x11, 0x11, 0x15, 0x12, 0x0D],
        'R' => [0x1E, 0x11, 0x11, 0x1E, 0x14, 0x12, 0x11],
        'S' => [0x0F, 0x10, 0x10, 0x0E, 0x01, 0x01, 0x1E],
        'T' => [0x1F, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
        'U' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'V' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x0A, 0x04],
        'W' => [0x11, 0x11, 0x11, 0x15, 0x15, 0x0A, 0x0A],
        'X' => [0x11, 0x11, 0x0A, 0x04, 0x0A, 0x11, 0x11],
        'Y' => [0x11, 0x11, 0x0A, 0x04, 0x04, 0x04, 0x04],
        'Z' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x10, 0x1F],
        '/' => [0x01, 0x02, 0x02, 0x04, 0x08, 0x08, 0x10],
        '0' => [0x0E, 0x11, 0x13, 0x15, 0x19, 0x11, 0x0E],
        '1' => [0x04, 0x0C, 0x04, 0x04, 0x04, 0x04, 0x0E],
        '2' => [0x0E, 0x11, 0x01, 0x02, 0x04, 0x08, 0x1F],
        '3' => [0x1F, 0x02, 0x04, 0x02, 0x01, 0x11, 0x0E],
        '4' => [0x02, 0x06, 0x0A, 0x12, 0x1F, 0x02, 0x02],
        '5' => [0x1F, 0x10, 0x1E, 0x01, 0x01, 0x11, 0x0E],
        '6' => [0x06, 0x08, 0x10, 0x1E, 0x11, 0x11, 0x0E],
        '7' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x08, 0x08],
        '8' => [0x0E, 0x11, 0x11, 0x0E, 0x11, 0x11, 0x0E],
        '9' => [0x0E, 0x11, 0x11, 0x0F, 0x01, 0x02, 0x0C],
        '<' => [0x02, 0x04, 0x08, 0x10, 0x08, 0x04, 0x02],
        '-' => [0x00, 0x00, 0x00, 0x1F, 0x00, 0x00, 0x00],
        '%' => [0x18, 0x19, 0x02, 0x04, 0x08, 0x13, 0x03],
        '.' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x0C, 0x0C],
        ':' => [0x00, 0x0C, 0x0C, 0x00, 0x0C, 0x0C, 0x00],
        _ => [0; 7],
    }
}

fn text_width(text: &str, pixel: f32) -> f32 {
    let chars = text.chars().count() as f32;
    if chars == 0.0 {
        0.0
    } else {
        (chars * 6.0 - 1.0) * pixel
    }
}

fn push_text(rects: &mut Vec<Rect>, x: f32, y: f32, text: &str, pixel: f32, color: [f32; 4]) {
    for (index, ch) in text.chars().enumerate() {
        if ch == ' ' {
            continue;
        }
        let bits = glyph(ch);
        let base_x = x + index as f32 * 6.0 * pixel;
        for (row, value) in bits.iter().enumerate() {
            for col in 0..5 {
                if value & (1 << (4 - col)) != 0 {
                    push_rect(
                        rects,
                        base_x + col as f32 * pixel,
                        y + row as f32 * pixel,
                        pixel,
                        pixel,
                        color,
                    );
                }
            }
        }
    }
}

fn anchor_origin(anchor: &str, x: f32, y: f32, w: f32, h: f32, vw: f32, vh: f32) -> (f32, f32) {
    let horizontal = if anchor.starts_with("top")
        || anchor.starts_with("middle")
        || anchor.starts_with("bottom")
    {
        if anchor.ends_with("left") {
            0
        } else if anchor.ends_with("right") {
            2
        } else {
            1
        }
    } else {
        0
    };
    let vertical = if anchor.starts_with("top") {
        0
    } else if anchor.starts_with("bottom") {
        2
    } else {
        1
    };
    let left = match horizontal {
        0 => x,
        2 => vw - x - w,
        _ => vw / 2.0 + x - w / 2.0,
    };
    let top = match vertical {
        0 => y,
        2 => vh - y - h,
        _ => vh / 2.0 + y - h / 2.0,
    };
    (left, top)
}

fn with_alpha(color: [f32; 4], alpha: f32) -> [f32; 4] {
    [color[0], color[1], color[2], color[3] * alpha]
}

fn push_rounded_rect(
    rects: &mut Vec<Rect>,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    radius: f32,
    color: [f32; 4],
) {
    if color[3] <= 0.0 || w <= 0.0 || h <= 0.0 {
        return;
    }
    let max_radius = (w.min(h) / 2.0).floor();
    let radius = radius.round().clamp(0.0, max_radius) as i32;
    if radius <= 0 {
        push_rect(rects, x, y, w, h, color);
        return;
    }
    let radius_f = radius as f32;
    for row in 0..radius {
        let dy = radius_f - row as f32 - 0.5;
        let inset = (radius_f - (radius_f * radius_f - dy * dy).max(0.0).sqrt()).round();
        let strip_w = (w - inset * 2.0).max(0.0);
        let top_y = y + row as f32;
        push_rect(rects, x + inset, top_y, strip_w, 1.0, color);
        let bottom_y = y + h - 1.0 - row as f32;
        if bottom_y - top_y >= 0.5 {
            push_rect(rects, x + inset, bottom_y, strip_w, 1.0, color);
        }
    }
    if h > (radius * 2) as f32 {
        push_rect(rects, x, y + radius_f, w, h - (radius * 2) as f32, color);
    }
}

fn push_panel(
    rects: &mut Vec<Rect>,
    widget: &WidgetConfig,
    panel_w: f32,
    panel_h: f32,
    width: f32,
    height: f32,
) -> (f32, f32, f32) {
    let scale = widget.scale.clamp(0.5, 3.0);
    let pad = (8.0 * scale).round();
    let radius = (6.0 * scale).round().max(0.0);
    let (left, top) = anchor_origin(
        &widget.anchor,
        widget.x,
        widget.y,
        panel_w,
        panel_h,
        width,
        height,
    );
    let alpha = widget.opacity;
    push_rounded_rect(
        rects,
        left,
        top,
        panel_w,
        panel_h,
        radius,
        colors::BORDER_SUBTLE,
    );
    push_rounded_rect(
        rects,
        left + 1.0,
        top + 1.0,
        panel_w - 2.0,
        panel_h - 2.0,
        (radius - 1.0).max(0.0),
        with_alpha(colors::SURFACE_HUD_WIDGET, alpha),
    );
    (left, top, pad)
}

fn draw_stat_panel(
    rects: &mut Vec<Rect>,
    widget: &WidgetConfig,
    label: &str,
    value: &str,
    width: f32,
    height: f32,
) {
    let scale = widget.scale.clamp(0.5, 3.0);
    let label_pixel = (1.5 * scale).round().max(1.0);
    let value_pixel = (2.5 * scale).round().max(2.0);
    let pad = (8.0 * scale).round();
    let gap = (5.0 * scale).round();
    let label_h = 7.0 * label_pixel;
    let value_h = 7.0 * value_pixel;
    let reserved_w = text_width("0000 FPS", value_pixel);
    let content_w = text_width(label, label_pixel)
        .max(text_width(value, value_pixel))
        .max(reserved_w);
    let panel_w = pad * 2.0 + content_w;
    let panel_h = pad * 2.0 + label_h + gap + value_h;
    let (left, top, pad) = push_panel(rects, widget, panel_w, panel_h, width, height);
    let alpha = widget.opacity;
    push_text(
        rects,
        left + pad,
        top + pad,
        label,
        label_pixel,
        with_alpha(colors::TEXT_SECONDARY, alpha),
    );
    push_text(
        rects,
        left + pad,
        top + pad + label_h + gap,
        value,
        value_pixel,
        with_alpha(colors::TEXT_PRIMARY, alpha),
    );
}

fn draw_keystrokes(
    rects: &mut Vec<Rect>,
    widget: &WidgetConfig,
    input_mask: u8,
    width: f32,
    height: f32,
) {
    let scale = widget.scale.clamp(0.5, 3.0);
    let pad = (8.0 * scale).round();
    let key = (18.0 * scale).round().max(12.0);
    let gap = (3.0 * scale).round().max(1.0);
    let key_radius = (3.0 * scale).round().max(1.0);
    let pixel = (2.0 * scale).round().max(1.0);
    let panel_w = pad * 2.0 + key * 3.0 + gap * 2.0;
    let panel_h = pad * 2.0 + key * 2.0 + gap;
    let (left, top, pad) = push_panel(rects, widget, panel_w, panel_h, width, height);
    let alpha = widget.opacity;
    let entries = [
        ('W', 1, 0, 0_u8),
        ('A', 0, 1, 1),
        ('S', 1, 1, 2),
        ('D', 2, 1, 3),
    ];
    for (label, col, row, bit) in entries {
        let pressed = input_mask & (1_u8 << bit) != 0;
        let key_left = left + pad + (col as f32) * (key + gap);
        let key_top = top + pad + (row as f32) * (key + gap);
        let border = if pressed {
            with_alpha(colors::ACCENT_HOVER, alpha)
        } else {
            colors::BORDER_SUBTLE
        };
        let background = if pressed {
            with_alpha(colors::ACCENT_DEFAULT, alpha)
        } else {
            with_alpha(colors::SURFACE_ACTIVE, alpha * 0.9)
        };
        push_rounded_rect(rects, key_left, key_top, key, key, key_radius, border);
        push_rounded_rect(
            rects,
            key_left + 1.0,
            key_top + 1.0,
            key - 2.0,
            key - 2.0,
            (key_radius - 1.0).max(0.0),
            background,
        );
        let text_color = if pressed {
            colors::TEXT_ON_ACCENT
        } else {
            colors::TEXT_PRIMARY
        };
        let glyph_w = 5.0 * pixel;
        let glyph_h = 7.0 * pixel;
        let mut text = String::new();
        text.push(label);
        push_text(
            rects,
            key_left + (key - glyph_w) / 2.0,
            key_top + (key - glyph_h) / 2.0,
            &text,
            pixel,
            with_alpha(text_color, alpha),
        );
    }
}

fn format_clock(seconds: f32) -> String {
    let total = seconds.max(0.0).ceil() as u32;
    format!("{:02}:{:02}", total / 60, total % 60)
}

fn draw_benchmark_overlay(rects: &mut Vec<Rect>, frame: HudFrame, width: f32, height: f32) {
    if height < 200.0 || width < 320.0 {
        return;
    }
    let benchmark = frame.benchmark;
    let panel_w = (width - 32.0).clamp(240.0, 520.0);
    let wide = panel_w >= 460.0;
    let panel_h = if wide { 160.0 } else { 176.0 };
    let left = ((width - panel_w) / 2.0).round();
    let top = 16.0;
    let pad = 14.0;
    let inner_w = panel_w - pad * 2.0;
    push_rounded_rect(
        rects,
        left,
        top,
        panel_w,
        panel_h,
        8.0,
        colors::BORDER_SUBTLE,
    );
    push_rounded_rect(
        rects,
        left + 1.0,
        top + 1.0,
        panel_w - 2.0,
        panel_h - 2.0,
        7.0,
        colors::SURFACE_OVERLAY,
    );
    push_text(
        rects,
        left + pad,
        top + 12.0,
        "BENCHMARK",
        1.5,
        colors::TEXT_SECONDARY,
    );
    let timer_label = format!(
        "{} {}",
        if benchmark.recording { "REC" } else { "WARMUP" },
        format_clock(benchmark.remaining)
    );
    let timer_pixel = 2.0;
    let timer_x = left + panel_w - pad - text_width(&timer_label, timer_pixel);
    let timer_color = if benchmark.recording {
        colors::ACCENT_FG
    } else {
        colors::STATE_WARN_FG
    };
    push_text(
        rects,
        timer_x,
        top + 10.0,
        &timer_label,
        timer_pixel,
        timer_color,
    );
    let fps_label = format!("{} FPS", frame.fps.max(0.0).round() as i32);
    let fps_y = top + 32.0;
    push_text(
        rects,
        left + pad,
        fps_y,
        &fps_label,
        2.5,
        colors::TEXT_PRIMARY,
    );

    // Legend for the session-overlay lines on the FPS graph.
    let legend_pixel = 1.0;
    let legend_avg = "AVG";
    let legend_low = "1% LOW";
    let marker = 4.0;
    let marker_gap = 4.0;
    let legend_gap = 10.0;
    let legend_w = marker * 2.0
        + marker_gap * 2.0
        + text_width(legend_avg, legend_pixel)
        + text_width(legend_low, legend_pixel)
        + legend_gap;
    let legend_x = left + panel_w - pad - legend_w;
    let legend_y = top + 40.0;
    if benchmark.stats_valid && legend_x > left + pad + text_width(&fps_label, 2.5) + 12.0 {
        let mut cursor = legend_x;
        push_rect(
            rects,
            cursor,
            legend_y + 1.5,
            marker,
            marker,
            colors::ACCENT_GUIDE,
        );
        cursor += marker + marker_gap;
        push_text(
            rects,
            cursor,
            legend_y,
            legend_avg,
            legend_pixel,
            colors::ACCENT_GUIDE,
        );
        cursor += text_width(legend_avg, legend_pixel) + legend_gap;
        push_rect(
            rects,
            cursor,
            legend_y + 1.5,
            marker,
            marker,
            colors::STATE_WARN_FG,
        );
        cursor += marker + marker_gap;
        push_text(
            rects,
            cursor,
            legend_y,
            legend_low,
            legend_pixel,
            colors::STATE_WARN_FG,
        );
    }

    let graph_x = left + pad;
    let graph_y = top + 58.0;
    let graph_w = inner_w;
    let graph_h = 50.0;
    push_rounded_rect(
        rects,
        graph_x,
        graph_y,
        graph_w,
        graph_h,
        4.0,
        with_alpha(colors::SURFACE_INSET, 0.85),
    );
    push_rect(
        rects,
        graph_x,
        graph_y + graph_h / 2.0,
        graph_w,
        1.0,
        colors::BORDER_HAIRLINE,
    );
    push_rect(
        rects,
        graph_x,
        graph_y + graph_h - 1.0,
        graph_w,
        1.0,
        colors::BORDER_HAIRLINE,
    );

    let mut max_fps = 60.0_f32;
    for sample in benchmark.samples.iter().take(benchmark.sample_count) {
        max_fps = max_fps.max(*sample);
    }
    if benchmark.stats_valid {
        max_fps = max_fps
            .max(benchmark.avg_fps)
            .max(benchmark.one_percent_low)
            .max(benchmark.peak_fps);
    }
    let scale_max = (max_fps * 1.1).max(1.0);
    let inner_h = graph_h - 2.0;
    let bar_w = (graph_w / BENCHMARK_GRAPH_SAMPLES as f32).max(1.0);
    for (index, sample) in benchmark
        .samples
        .iter()
        .take(benchmark.sample_count)
        .enumerate()
    {
        let height = (sample / scale_max * inner_h).clamp(1.0, inner_h);
        let x = graph_x + (index as f32 / (BENCHMARK_GRAPH_SAMPLES - 1) as f32) * (graph_w - bar_w);
        push_rect(
            rects,
            x,
            graph_y + graph_h - 1.0 - height,
            bar_w,
            height,
            with_alpha(colors::ACCENT_DEFAULT, 0.9),
        );
    }
    if benchmark.stats_valid {
        let baseline = graph_y + graph_h - 1.0;
        let avg_y = (baseline - (benchmark.avg_fps / scale_max * inner_h)).clamp(graph_y, baseline);
        let low_y =
            (baseline - (benchmark.one_percent_low / scale_max * inner_h)).clamp(graph_y, baseline);
        push_rect(
            rects,
            graph_x,
            avg_y,
            graph_w,
            1.0,
            with_alpha(colors::ACCENT_GUIDE, 0.9),
        );
        push_rect(
            rects,
            graph_x,
            low_y,
            graph_w,
            1.0,
            with_alpha(colors::STATE_WARN_FG, 0.9),
        );
    }

    let stats = if benchmark.stats_valid {
        [
            format!("AVG {:.1}", benchmark.avg_fps),
            format!("1% LOW {:.1}", benchmark.one_percent_low),
            format!("PEAK {}", benchmark.peak_fps.round() as i32),
            format!("P95 {:.1}MS", benchmark.p95_ms),
            format!("P99 {:.1}MS", benchmark.p99_ms),
            format!("SLOW<30 {:.1}%", benchmark.slow_frame_pct),
        ]
    } else {
        [
            "AVG --".to_owned(),
            "1% LOW --".to_owned(),
            "PEAK --".to_owned(),
            "P95 --".to_owned(),
            "P99 --".to_owned(),
            "SLOW<30 --".to_owned(),
        ]
    };
    let columns: usize = if wide { 3 } else { 2 };
    let col_gap = 8.0;
    let col_w = (inner_w - col_gap * (columns as f32 - 1.0)) / columns as f32;
    let stats_top = graph_y + graph_h + 9.0;
    for (index, label) in stats.iter().enumerate() {
        let column = index % columns;
        let row = index / columns;
        let x = left + pad + column as f32 * (col_w + col_gap);
        let y = stats_top + row as f32 * 15.0;
        push_text(rects, x, y, label, 1.5, colors::TEXT_PRIMARY);
    }
}

pub(crate) fn build_rects(
    layout: &HudLayout,
    frame: HudFrame,
    width: f32,
    height: f32,
) -> Vec<Rect> {
    let mut rects = Vec::new();
    if frame.benchmark.active {
        draw_benchmark_overlay(&mut rects, frame, width, height);
        return rects;
    }
    for widget in &layout.widgets {
        if !widget.enabled {
            continue;
        }
        match widget.id.as_str() {
            "fps" => {
                let value = format!("{} FPS", frame.fps.max(0.0).round() as i32);
                draw_stat_panel(&mut rects, widget, "FPS", &value, width, height);
            }
            "cps" => {
                let value = format!("{} CPS", frame.cps);
                draw_stat_panel(&mut rects, widget, "CPS", &value, width, height);
            }
            "keystrokes" => draw_keystrokes(&mut rects, widget, frame.input_mask, width, height),
            "coords" if frame.game.valid => {
                let value = format!("{} / {} / {}", frame.game.x, frame.game.y, frame.game.z);
                draw_stat_panel(&mut rects, widget, "XYZ", &value, width, height);
            }
            "armor" if frame.game.valid => {
                let value = format!("{} / {}", frame.game.armor, frame.game.durability);
                draw_stat_panel(&mut rects, widget, "ARMOR", &value, width, height);
            }
            "reach" if frame.game.valid => {
                let value = format!("{:.2} M", frame.game.reach);
                draw_stat_panel(&mut rects, widget, "REACH", &value, width, height);
            }
            // Unsupported loaders never draw fabricated values.
            _ => {}
        }
    }
    rects
}

#[cfg(windows)]
mod platform {
    use std::ffi::{c_char, c_void};

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn LoadLibraryA(name: *const u8) -> *mut c_void;
        fn GetProcAddress(module: *mut c_void, name: *const c_char) -> *mut c_void;
    }

    pub fn load_library(name: &str) -> Option<usize> {
        let mut bytes = name.as_bytes().to_vec();
        bytes.push(0);
        // SAFETY: `bytes` is a NUL-terminated ASCII library name.
        let handle = unsafe { LoadLibraryA(bytes.as_ptr()) };
        (!handle.is_null()).then_some(handle as usize)
    }

    pub fn procedure(module: usize, name: &str) -> Option<usize> {
        let mut bytes = name.as_bytes().to_vec();
        bytes.push(0);
        // SAFETY: module came from LoadLibraryA and the name is NUL-terminated.
        let address = unsafe { GetProcAddress(module as *mut c_void, bytes.as_ptr().cast()) };
        (!address.is_null()).then_some(address as usize)
    }
}

#[cfg(not(windows))]
mod platform {
    pub fn load_library(_name: &str) -> Option<usize> {
        None
    }
    pub fn procedure(_module: usize, _name: &str) -> Option<usize> {
        None
    }
}

type GlGetIntegerv = unsafe extern "system" fn(u32, *mut i32);
type GlGetString = unsafe extern "system" fn(u32) -> *const u8;
type GlIsEnabled = unsafe extern "system" fn(u32) -> u8;
type GlEnable = unsafe extern "system" fn(u32);
type GlDisable = unsafe extern "system" fn(u32);
type GlBlendFunc = unsafe extern "system" fn(u32, u32);
type GlBlendFuncSeparate = unsafe extern "system" fn(u32, u32, u32, u32);
type GlMatrixMode = unsafe extern "system" fn(u32);
type GlLoadIdentity = unsafe extern "system" fn();
type GlOrtho = unsafe extern "system" fn(f64, f64, f64, f64, f64, f64);
type GlPushMatrix = unsafe extern "system" fn();
type GlPopMatrix = unsafe extern "system" fn();
type GlPushAttrib = unsafe extern "system" fn(u32);
type GlPopAttrib = unsafe extern "system" fn();
type GlBegin = unsafe extern "system" fn(u32);
type GlEnd = unsafe extern "system" fn();
type GlColor4f = unsafe extern "system" fn(f32, f32, f32, f32);
type GlVertex2f = unsafe extern "system" fn(f32, f32);
type GlCreateShader = unsafe extern "system" fn(u32) -> u32;
type GlShaderSource = unsafe extern "system" fn(u32, i32, *const *const i8, *const i32);
type GlCompileShader = unsafe extern "system" fn(u32);
type GlGetShaderiv = unsafe extern "system" fn(u32, u32, *mut i32);
type GlCreateProgram = unsafe extern "system" fn() -> u32;
type GlAttachShader = unsafe extern "system" fn(u32, u32);
type GlBindAttribLocation = unsafe extern "system" fn(u32, u32, *const i8);
type GlLinkProgram = unsafe extern "system" fn(u32);
type GlGetProgramiv = unsafe extern "system" fn(u32, u32, *mut i32);
type GlUseProgram = unsafe extern "system" fn(u32);
type GlGetUniformLocation = unsafe extern "system" fn(u32, *const i8) -> i32;
type GlUniform2f = unsafe extern "system" fn(i32, f32, f32);
type GlGenVertexArrays = unsafe extern "system" fn(i32, *mut u32);
type GlBindVertexArray = unsafe extern "system" fn(u32);
type GlGenBuffers = unsafe extern "system" fn(i32, *mut u32);
type GlBindBuffer = unsafe extern "system" fn(u32, u32);
type GlBufferData = unsafe extern "system" fn(u32, isize, *const c_void, u32);
type GlEnableVertexAttribArray = unsafe extern "system" fn(u32);
type GlVertexAttribPointer = unsafe extern "system" fn(u32, i32, u32, u8, i32, *const c_void);
type GlDrawArrays = unsafe extern "system" fn(u32, i32, i32);
type GlGetError = unsafe extern "system" fn() -> u32;

fn load<T: Copy>(module: usize, name: &str) -> Option<T> {
    let address = platform::procedure(module, name)?;
    // SAFETY: every call site instantiates `T` with the OpenGL function's
    // exact ABI signature for the symbol being loaded from opengl32.
    Some(unsafe { std::mem::transmute_copy::<usize, T>(&address) })
}

enum Backend {
    Legacy {
        matrix_mode: GlMatrixMode,
        load_identity: GlLoadIdentity,
        ortho: GlOrtho,
        push_matrix: GlPushMatrix,
        pop_matrix: GlPopMatrix,
        push_attrib: GlPushAttrib,
        pop_attrib: GlPopAttrib,
        begin: GlBegin,
        end: GlEnd,
        color4f: GlColor4f,
        vertex2f: GlVertex2f,
    },
    Core {
        use_program: GlUseProgram,
        uniform2f: GlUniform2f,
        bind_vertex_array: GlBindVertexArray,
        bind_buffer: GlBindBuffer,
        buffer_data: GlBufferData,
        enable_attrib: GlEnableVertexAttribArray,
        vertex_attrib_pointer: GlVertexAttribPointer,
        draw_arrays: GlDrawArrays,
        program: u32,
        vao: u32,
        vbo: u32,
        viewport_location: i32,
        blend_func_separate: Option<GlBlendFuncSeparate>,
    },
}

pub struct Renderer {
    get_integerv: GlGetIntegerv,
    is_enabled: GlIsEnabled,
    enable: GlEnable,
    disable: GlDisable,
    blend_func: GlBlendFunc,
    get_error: Option<GlGetError>,
    backend: Backend,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Vertex {
    x: f32,
    y: f32,
    r: f32,
    g: f32,
    b: f32,
    a: f32,
}

fn parse_version(version: &str) -> (u32, u32) {
    let mut numbers = version.split(['.', ' ']);
    let major = numbers.next().and_then(|v| v.parse().ok()).unwrap_or(1);
    let minor = numbers
        .next()
        .and_then(|v| v.split(|c: char| !c.is_ascii_digit()).next())
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    (major, minor)
}

fn should_use_core(major: u32, minor: u32, profile_mask: i32) -> bool {
    // Legacy LWJGL 2 / compatibility contexts can report OpenGL 4.x with a
    // profile mask of 0. Only use the VAO/shader backend on a context that
    // explicitly declares the core profile; NVIDIA's compatibility driver can
    // fault when that path is used from legacy LWJGL contexts.
    let core_profile = profile_mask & GL_CONTEXT_CORE_PROFILE_BIT != 0;
    (major > 3 || (major == 3 && minor >= 2)) && core_profile
}

impl Renderer {
    pub fn init() -> Option<Self> {
        if !cfg!(windows) {
            return None;
        }
        let module = platform::load_library("opengl32.dll")
            .or_else(|| platform::load_library("opengl32"))?;
        let get_integerv: GlGetIntegerv = load(module, "glGetIntegerv")?;
        let get_string: GlGetString = load(module, "glGetString")?;
        let is_enabled: GlIsEnabled = load(module, "glIsEnabled")?;
        let enable: GlEnable = load(module, "glEnable")?;
        let disable: GlDisable = load(module, "glDisable")?;
        let blend_func: GlBlendFunc = load(module, "glBlendFunc")?;
        let get_error: Option<GlGetError> = load(module, "glGetError");

        // SAFETY: querying the active context's version string; null means no context.
        let version_ptr = unsafe { get_string(GL_VERSION) };
        if version_ptr.is_null() {
            return None;
        }
        // SAFETY: GL_VERSION returns a NUL-terminated UTF-8/ASCII string.
        let version = unsafe { CStr::from_ptr(version_ptr.cast()) }
            .to_string_lossy()
            .into_owned();
        let (major, minor) = parse_version(&version);
        let mut profile_mask = 0i32;
        // SAFETY: valid active context; GL_CONTEXT_PROFILE_MASK writes one int.
        unsafe { get_integerv(GL_CONTEXT_PROFILE_MASK, &mut profile_mask) };
        if std::env::var_os("VANTAGE_HUD_DEBUG").is_some() {
            eprintln!(
                "[Vantage HUD] OpenGL version: {version} (profile mask 0x{profile_mask:04x})"
            );
        }

        // Compatibility contexts (used by 1.8.9 legacy LWJGL and Pylon/Ornithe)
        // expose fixed-function calls, so prefer the attribute-preserving legacy
        // path. Modern core contexts must use the shader path.
        let use_core = should_use_core(major, minor, profile_mask);
        if std::env::var_os("VANTAGE_HUD_FORCE_LEGACY").is_none() && use_core {
            if let Some(backend) = Self::init_core(module) {
                if std::env::var_os("VANTAGE_HUD_DEBUG").is_some() {
                    eprintln!("[Vantage HUD] using OpenGL core backend");
                }
                return Some(Self {
                    get_integerv,
                    is_enabled,
                    enable,
                    disable,
                    blend_func,
                    get_error,
                    backend,
                });
            }
            if std::env::var_os("VANTAGE_HUD_DEBUG").is_some() {
                eprintln!("[Vantage HUD] core shader backend unavailable");
            }
            return None;
        }

        let backend = Backend::Legacy {
            matrix_mode: load(module, "glMatrixMode")?,
            load_identity: load(module, "glLoadIdentity")?,
            ortho: load(module, "glOrtho")?,
            push_matrix: load(module, "glPushMatrix")?,
            pop_matrix: load(module, "glPopMatrix")?,
            push_attrib: load(module, "glPushAttrib")?,
            pop_attrib: load(module, "glPopAttrib")?,
            begin: load(module, "glBegin")?,
            end: load(module, "glEnd")?,
            color4f: load(module, "glColor4f")?,
            vertex2f: load(module, "glVertex2f")?,
        };
        if std::env::var_os("VANTAGE_HUD_DEBUG").is_some() {
            eprintln!("[Vantage HUD] using OpenGL 2.1 legacy backend");
        }
        Some(Self {
            get_integerv,
            is_enabled,
            enable,
            disable,
            blend_func,
            get_error,
            backend,
        })
    }

    fn init_core(module: usize) -> Option<Backend> {
        let wgl_get_proc_address: GlGetProcAddress = load(module, "wglGetProcAddress")?;
        let ext = |name: &str| -> Option<usize> {
            let c_name = CString::new(name).ok()?;
            // SAFETY: called on the render thread with a current GL context.
            let pointer = unsafe { wgl_get_proc_address(c_name.as_ptr()) };
            let address = pointer as usize;
            if address > 3 {
                Some(address)
            } else {
                platform::procedure(module, name)
            }
        };
        let ext_fn = |name: &str| -> Option<usize> { ext(name) };
        let create_shader: GlCreateShader = transmute_addr(ext_fn("glCreateShader")?)?;
        let shader_source: GlShaderSource = transmute_addr(ext_fn("glShaderSource")?)?;
        let compile_shader: GlCompileShader = transmute_addr(ext_fn("glCompileShader")?)?;
        let get_shader_iv: GlGetShaderiv = transmute_addr(ext_fn("glGetShaderiv")?)?;
        let create_program: GlCreateProgram = transmute_addr(ext_fn("glCreateProgram")?)?;
        let attach_shader: GlAttachShader = transmute_addr(ext_fn("glAttachShader")?)?;
        let bind_attrib_location: GlBindAttribLocation =
            transmute_addr(ext_fn("glBindAttribLocation")?)?;
        let link_program: GlLinkProgram = transmute_addr(ext_fn("glLinkProgram")?)?;
        let get_program_iv: GlGetProgramiv = transmute_addr(ext_fn("glGetProgramiv")?)?;
        let use_program: GlUseProgram = transmute_addr(ext_fn("glUseProgram")?)?;
        let get_uniform_location: GlGetUniformLocation =
            transmute_addr(ext_fn("glGetUniformLocation")?)?;
        let uniform2f: GlUniform2f = transmute_addr(ext_fn("glUniform2f")?)?;
        let gen_vertex_arrays: GlGenVertexArrays = transmute_addr(ext_fn("glGenVertexArrays")?)?;
        let bind_vertex_array: GlBindVertexArray = transmute_addr(ext_fn("glBindVertexArray")?)?;
        let gen_buffers: GlGenBuffers = transmute_addr(ext_fn("glGenBuffers")?)?;
        let bind_buffer: GlBindBuffer = transmute_addr(ext_fn("glBindBuffer")?)?;
        let buffer_data: GlBufferData = transmute_addr(ext_fn("glBufferData")?)?;
        let enable_attrib: GlEnableVertexAttribArray =
            transmute_addr(ext_fn("glEnableVertexAttribArray")?)?;
        let vertex_attrib_pointer: GlVertexAttribPointer =
            transmute_addr(ext_fn("glVertexAttribPointer")?)?;
        let draw_arrays: GlDrawArrays = transmute_addr(ext_fn("glDrawArrays")?)?;
        let blend_func_separate: Option<GlBlendFuncSeparate> =
            ext_fn("glBlendFuncSeparate").and_then(transmute_addr);

        let vertex_shader = compile_shader_program_part(
            GL_VERTEX_SHADER,
            "#version 150\nin vec2 aPos;\nin vec4 aColor;\nuniform vec2 uViewport;\nout vec4 vColor;\nvoid main(){ vec2 ndc = vec2(aPos.x / uViewport.x * 2.0 - 1.0, 1.0 - aPos.y / uViewport.y * 2.0); gl_Position = vec4(ndc, 0.0, 1.0); vColor = aColor; }\n",
            create_shader,
            shader_source,
            compile_shader,
            get_shader_iv,
        )?;
        let fragment_shader = compile_shader_program_part(
            GL_FRAGMENT_SHADER,
            "#version 150\nin vec4 vColor;\nout vec4 fragColor;\nvoid main(){ fragColor = vColor; }\n",
            create_shader,
            shader_source,
            compile_shader,
            get_shader_iv,
        )?;

        // SAFETY: all function pointers were resolved from the active context.
        let program = unsafe {
            let program = create_program();
            attach_shader(program, vertex_shader);
            attach_shader(program, fragment_shader);
            if let Ok(name) = CString::new("aPos") {
                bind_attrib_location(program, 0, name.as_ptr());
            }
            if let Ok(name) = CString::new("aColor") {
                bind_attrib_location(program, 1, name.as_ptr());
            }
            link_program(program);
            let mut linked = 0;
            get_program_iv(program, GL_LINK_STATUS, &mut linked);
            if linked == 0 {
                return None;
            }
            program
        };
        let viewport_name = CString::new("uViewport").ok()?;
        // SAFETY: `program` was linked above and the name is NUL-terminated.
        let viewport_location = unsafe { get_uniform_location(program, viewport_name.as_ptr()) };

        let mut vao = 0u32;
        let mut vbo = 0u32;
        // SAFETY: creating objects on the current context.
        unsafe {
            gen_vertex_arrays(1, &mut vao);
            bind_vertex_array(vao);
            gen_buffers(1, &mut vbo);
            bind_buffer(GL_ARRAY_BUFFER, vbo);
            enable_attrib(0);
            vertex_attrib_pointer(
                0,
                2,
                GL_FLOAT,
                0,
                std::mem::size_of::<Vertex>() as i32,
                std::ptr::null(),
            );
            enable_attrib(1);
            vertex_attrib_pointer(
                1,
                4,
                GL_FLOAT,
                0,
                std::mem::size_of::<Vertex>() as i32,
                std::ptr::null::<u8>().wrapping_add(8).cast(),
            );
            bind_vertex_array(0);
        }

        Some(Backend::Core {
            use_program,
            uniform2f,
            bind_vertex_array,
            bind_buffer,
            buffer_data,
            enable_attrib,
            vertex_attrib_pointer,
            draw_arrays,
            program,
            vao,
            vbo,
            viewport_location,
            blend_func_separate,
        })
    }
}

type GlGetProcAddress = unsafe extern "system" fn(*const i8) -> *mut c_void;

fn transmute_addr<T: Copy>(address: usize) -> Option<T> {
    // SAFETY: callers pass addresses of OpenGL extension entry points with
    // the signature of `T`.
    Some(unsafe { std::mem::transmute_copy::<usize, T>(&address) })
}

#[allow(clippy::too_many_arguments)]
fn compile_shader_program_part(
    kind: u32,
    source: &str,
    create_shader: GlCreateShader,
    shader_source: GlShaderSource,
    compile_shader: GlCompileShader,
    get_shader_iv: GlGetShaderiv,
) -> Option<u32> {
    let Ok(c_source) = CString::new(source) else {
        return None;
    };
    // SAFETY: `c_source` lives until after glShaderSource returns.
    unsafe {
        let shader = create_shader(kind);
        if shader == 0 {
            return None;
        }
        let pointer = c_source.as_ptr();
        shader_source(shader, 1, &pointer, std::ptr::null());
        compile_shader(shader);
        let mut compiled = 0;
        get_shader_iv(shader, GL_COMPILE_STATUS, &mut compiled);
        (compiled != 0).then_some(shader)
    }
}

static DRAW_LOGGED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

impl Renderer {
    /// Draws the enabled widgets using the current viewport. Must run on the
    /// render thread while the game's GL context is current.
    pub fn draw(&self, layout: &HudLayout, frame: HudFrame) {
        let mut viewport = [0i32; 4];
        // SAFETY: valid active context; glGetIntegerv writes 4 ints for GL_VIEWPORT.
        unsafe { (self.get_integerv)(GL_VIEWPORT, viewport.as_mut_ptr()) };
        let width = viewport[2] as f32;
        let height = viewport[3] as f32;
        if width <= 0.0 || height <= 0.0 {
            return;
        }
        let rects = build_rects(layout, frame, width, height);
        if rects.is_empty() {
            return;
        }
        if std::env::var_os("VANTAGE_HUD_DEBUG").is_some()
            && !DRAW_LOGGED.swap(true, std::sync::atomic::Ordering::Relaxed)
        {
            eprintln!(
                "[Vantage HUD] first draw: viewport {width}x{height}, {} rects, {:.0} fps",
                rects.len(),
                frame.fps
            );
        }
        match &self.backend {
            Backend::Legacy {
                matrix_mode,
                load_identity,
                ortho,
                push_matrix,
                pop_matrix,
                push_attrib,
                pop_attrib,
                begin,
                end,
                color4f,
                vertex2f,
            } => {
                // SAFETY: standard OpenGL 1.1 immediate-mode calls on the active context.
                unsafe {
                    (push_attrib)(GL_ENABLE_BIT | GL_COLOR_BUFFER_BIT | GL_CURRENT_BIT);
                    (matrix_mode)(GL_PROJECTION);
                    (push_matrix)();
                    (load_identity)();
                    (ortho)(0.0, f64::from(width), f64::from(height), 0.0, -1.0, 1.0);
                    (matrix_mode)(GL_MODELVIEW);
                    (push_matrix)();
                    (load_identity)();
                    (self.disable)(GL_DEPTH_TEST);
                    (self.disable)(GL_CULL_FACE);
                    (self.disable)(GL_SCISSOR_TEST);
                    (self.enable)(GL_BLEND);
                    (self.blend_func)(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
                    (begin)(GL_QUADS);
                    for rect in &rects {
                        (color4f)(rect.color[0], rect.color[1], rect.color[2], rect.color[3]);
                        (vertex2f)(rect.x, rect.y);
                        (vertex2f)(rect.x + rect.w, rect.y);
                        (vertex2f)(rect.x + rect.w, rect.y + rect.h);
                        (vertex2f)(rect.x, rect.y + rect.h);
                    }
                    (end)();
                    (pop_matrix)();
                    (matrix_mode)(GL_PROJECTION);
                    (pop_matrix)();
                    (matrix_mode)(GL_MODELVIEW);
                    (pop_attrib)();
                }
            }
            Backend::Core {
                use_program,
                uniform2f,
                bind_vertex_array,
                bind_buffer,
                buffer_data,
                enable_attrib,
                vertex_attrib_pointer,
                draw_arrays,
                program,
                vao,
                vbo,
                viewport_location,
                blend_func_separate,
            } => {
                let mut vertices = Vec::with_capacity(rects.len() * 6);
                for rect in &rects {
                    let c = rect.color;
                    let corners = [
                        (rect.x, rect.y),
                        (rect.x + rect.w, rect.y),
                        (rect.x + rect.w, rect.y + rect.h),
                        (rect.x, rect.y),
                        (rect.x + rect.w, rect.y + rect.h),
                        (rect.x, rect.y + rect.h),
                    ];
                    for (x, y) in corners {
                        vertices.push(Vertex {
                            x,
                            y,
                            r: c[0],
                            g: c[1],
                            b: c[2],
                            a: c[3],
                        });
                    }
                }
                let mut previous_program = 0i32;
                let mut previous_vao = 0i32;
                let mut previous_array_buffer = 0i32;
                let mut previous_src_rgb = 0i32;
                let mut previous_dst_rgb = 0i32;
                let mut previous_src_alpha = 0i32;
                let mut previous_dst_alpha = 0i32;
                let blend_was_enabled = unsafe { (self.is_enabled)(GL_BLEND) != 0 };
                let depth_was_enabled = unsafe { (self.is_enabled)(GL_DEPTH_TEST) != 0 };
                let cull_was_enabled = unsafe { (self.is_enabled)(GL_CULL_FACE) != 0 };
                let scissor_was_enabled = unsafe { (self.is_enabled)(GL_SCISSOR_TEST) != 0 };
                // SAFETY: all GL calls run on the render thread with a valid 3.3+ context.
                unsafe {
                    (self.get_integerv)(GL_CURRENT_PROGRAM, &mut previous_program);
                    (self.get_integerv)(GL_VERTEX_ARRAY_BINDING, &mut previous_vao);
                    (self.get_integerv)(GL_ARRAY_BUFFER_BINDING, &mut previous_array_buffer);
                    (self.get_integerv)(GL_BLEND_SRC_RGB, &mut previous_src_rgb);
                    (self.get_integerv)(GL_BLEND_DST_RGB, &mut previous_dst_rgb);
                    (self.get_integerv)(GL_BLEND_SRC_ALPHA, &mut previous_src_alpha);
                    (self.get_integerv)(GL_BLEND_DST_ALPHA, &mut previous_dst_alpha);
                    (self.disable)(GL_DEPTH_TEST);
                    (self.disable)(GL_CULL_FACE);
                    (self.disable)(GL_SCISSOR_TEST);
                    (self.enable)(GL_BLEND);
                    (self.blend_func)(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA);
                    (use_program)(*program);
                    (uniform2f)(*viewport_location, width, height);
                    (bind_vertex_array)(*vao);
                    (bind_buffer)(GL_ARRAY_BUFFER, *vbo);
                    (enable_attrib)(0);
                    (enable_attrib)(1);
                    (vertex_attrib_pointer)(
                        0,
                        2,
                        GL_FLOAT,
                        0,
                        std::mem::size_of::<Vertex>() as i32,
                        std::ptr::null(),
                    );
                    (vertex_attrib_pointer)(
                        1,
                        4,
                        GL_FLOAT,
                        0,
                        std::mem::size_of::<Vertex>() as i32,
                        std::ptr::null::<u8>().wrapping_add(8).cast(),
                    );
                    (buffer_data)(
                        GL_ARRAY_BUFFER,
                        isize::try_from(vertices.len() * std::mem::size_of::<Vertex>())
                            .unwrap_or(isize::MAX),
                        vertices.as_ptr().cast(),
                        GL_DYNAMIC_DRAW,
                    );
                    (draw_arrays)(GL_TRIANGLES, 0, i32::try_from(vertices.len()).unwrap_or(0));

                    // Restore everything the game/renderer may have cached.
                    (bind_vertex_array)(u32::try_from(previous_vao).unwrap_or(0));
                    (bind_buffer)(
                        GL_ARRAY_BUFFER,
                        u32::try_from(previous_array_buffer).unwrap_or(0),
                    );
                    (use_program)(u32::try_from(previous_program).unwrap_or(0));
                    if let Some(restore) = blend_func_separate {
                        restore(
                            u32::try_from(previous_src_rgb).unwrap_or(GL_SRC_ALPHA),
                            u32::try_from(previous_dst_rgb).unwrap_or(GL_ONE_MINUS_SRC_ALPHA),
                            u32::try_from(previous_src_alpha).unwrap_or(GL_SRC_ALPHA),
                            u32::try_from(previous_dst_alpha).unwrap_or(GL_ONE_MINUS_SRC_ALPHA),
                        );
                    } else {
                        (self.blend_func)(
                            u32::try_from(previous_src_rgb).unwrap_or(GL_SRC_ALPHA),
                            u32::try_from(previous_dst_rgb).unwrap_or(GL_ONE_MINUS_SRC_ALPHA),
                        );
                    }
                    if blend_was_enabled {
                        (self.enable)(GL_BLEND);
                    } else {
                        (self.disable)(GL_BLEND);
                    }
                    if depth_was_enabled {
                        (self.enable)(GL_DEPTH_TEST);
                    } else {
                        (self.disable)(GL_DEPTH_TEST);
                    }
                    if cull_was_enabled {
                        (self.enable)(GL_CULL_FACE);
                    } else {
                        (self.disable)(GL_CULL_FACE);
                    }
                    if scissor_was_enabled {
                        (self.enable)(GL_SCISSOR_TEST);
                    } else {
                        (self.disable)(GL_SCISSOR_TEST);
                    }
                }
            }
        }
        if let Some(get_error) = self.get_error {
            for _ in 0..8 {
                // SAFETY: draining GL errors does not require arguments.
                let error = unsafe { get_error() };
                if error == 0 {
                    break;
                }
                if std::env::var_os("VANTAGE_HUD_DEBUG").is_some() {
                    eprintln!("[Vantage HUD] GL error 0x{error:04x}");
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_parser_handles_vendor_strings() {
        assert_eq!(parse_version("4.6.0 NVIDIA 560.94"), (4, 6));
        assert_eq!(parse_version("3.3.0 - Build 31.0.101"), (3, 3));
        assert_eq!(parse_version("2.1 Mesa 24.0"), (2, 1));
    }

    #[test]
    fn builds_fps_widget_inside_viewport() {
        let layout = HudLayout::default();
        let frame = HudFrame {
            fps: 123.0,
            ..HudFrame::default()
        };
        let rects = build_rects(&layout, frame, 1920.0, 1080.0);
        assert!(rects.len() > 50);
        let panel = rects[0];
        assert!(panel.x >= 12.0 && panel.y >= 12.0);
        assert!(panel.x + panel.w < 1920.0 && panel.y + panel.h < 1080.0);

        let mut bottom = layout.clone();
        bottom.widgets[0].anchor = "bottom_right".to_owned();
        let rects = build_rects(&bottom, frame, 1920.0, 1080.0);
        let panel = rects[0];
        assert!(panel.x + panel.w <= 1908.0 + 0.01);
        assert!(panel.y + panel.h <= 1068.0 + 0.01);
    }

    #[test]
    fn draws_cps_and_keystrokes_layouts() {
        let layout = HudLayout::from_dtos(vec![
            WidgetDto {
                id: "fps".to_owned(),
                enabled: false,
                anchor: "top_left".to_owned(),
                x: 12.0,
                y: 12.0,
                scale: 1.0,
                opacity: 0.62,
            },
            WidgetDto {
                id: "cps".to_owned(),
                enabled: true,
                anchor: "middle_left".to_owned(),
                x: 12.0,
                y: 96.0,
                scale: 1.0,
                opacity: 0.62,
            },
            WidgetDto {
                id: "keystrokes".to_owned(),
                enabled: true,
                anchor: "top_right".to_owned(),
                x: 12.0,
                y: 12.0,
                scale: 1.0,
                opacity: 0.62,
            },
        ]);
        let frame = HudFrame {
            fps: 60.0,
            cps: 7,
            input_mask: 0b0000_0101,
            game: GameState::default(),
            ..HudFrame::default()
        };
        let rects = build_rects(&layout, frame, 1280.0, 720.0);
        assert!(rects.len() > 100);
        assert!(rects.iter().all(|rect| rect.x >= 0.0 && rect.y >= 0.0));
        assert!(rects.iter().all(|rect| rect.x + rect.w <= 1280.0));
        assert!(rects.iter().all(|rect| rect.y + rect.h <= 720.0));
    }

    #[test]
    fn draws_game_state_widgets_only_when_valid() {
        let layout = HudLayout::from_dtos(vec![
            WidgetDto {
                id: "coords".to_owned(),
                enabled: true,
                anchor: "bottom_center".to_owned(),
                x: 0.0,
                y: 48.0,
                scale: 1.0,
                opacity: 0.56,
            },
            WidgetDto {
                id: "armor".to_owned(),
                enabled: true,
                anchor: "bottom_right".to_owned(),
                x: 12.0,
                y: 48.0,
                scale: 1.0,
                opacity: 0.56,
            },
            WidgetDto {
                id: "reach".to_owned(),
                enabled: true,
                anchor: "middle_left".to_owned(),
                x: 12.0,
                y: 32.0,
                scale: 1.0,
                opacity: 0.56,
            },
        ]);
        let invalid = build_rects(&layout, HudFrame::default(), 1280.0, 720.0);
        // Only the implicit default FPS widget can draw while game state is unavailable.
        assert!(invalid.iter().all(|rect| rect.x < 200.0 || rect.y < 120.0));
        let valid = HudFrame {
            game: GameState {
                valid: true,
                x: 128,
                y: 71,
                z: -342,
                armor: 20,
                durability: 646,
                reach: 3.02,
            },
            ..HudFrame::default()
        };
        let rects = build_rects(&layout, valid, 1280.0, 720.0);
        assert!(rects.len() > 400);
        assert!(rects.iter().all(|rect| rect.x >= 0.0 && rect.y >= 0.0));
        assert!(rects.iter().all(|rect| rect.x + rect.w <= 1280.0));
        assert!(rects.iter().all(|rect| rect.y + rect.h <= 720.0));
    }

    #[test]
    fn core_backend_selection_respects_profile_mask() {
        assert!(should_use_core(3, 3, GL_CONTEXT_CORE_PROFILE_BIT));
        assert!(!should_use_core(4, 6, 0));
        assert!(!should_use_core(4, 6, 0x0002));
        assert!(!should_use_core(2, 1, 0));
    }

    #[test]
    fn benchmark_overlay_draws_timer_graph_and_all_stats_inside_viewport() {
        let mut frame = HudFrame {
            fps: 144.0,
            ..HudFrame::default()
        };
        frame.benchmark = BenchmarkOverlay {
            active: true,
            recording: true,
            remaining: 83.0,
            avg_fps: 136.4,
            one_percent_low: 92.1,
            peak_fps: 151.0,
            p95_ms: 9.2,
            p99_ms: 14.8,
            slow_frame_pct: 2.1,
            stats_valid: true,
            ..BenchmarkOverlay::default()
        };
        frame.benchmark.push_sample(144.0);
        frame.benchmark.push_sample(132.0);
        for (width, height) in [(1280.0, 720.0), (1024.0, 640.0), (360.0, 220.0)] {
            let rects = build_rects(&HudLayout::default(), frame, width, height);
            assert!(rects.len() > 100);
            assert!(rects.iter().all(|rect| rect.x >= 0.0 && rect.y >= 0.0));
            assert!(rects.iter().all(|rect| rect.x + rect.w <= width));
            assert!(rects.iter().all(|rect| rect.y + rect.h <= height));
        }
        let wide = build_rects(&HudLayout::default(), frame, 1280.0, 720.0);
        assert!(wide.iter().any(|rect| rect.w > 14.0 && rect.h <= 2.0));
        // Stats placeholders render during warmup without live recording data.
        frame.benchmark.recording = false;
        frame.benchmark.stats_valid = false;
        let warmup = build_rects(&HudLayout::default(), frame, 1280.0, 720.0);
        assert!(!warmup.is_empty());
        assert!(warmup.iter().all(|rect| rect.y + rect.h <= 720.0));
    }

    #[test]
    fn disabled_widget_draws_nothing() {
        let mut layout = HudLayout::default();
        layout.widgets[0].enabled = false;
        assert!(build_rects(&layout, HudFrame::default(), 1280.0, 720.0).is_empty());
    }
}
