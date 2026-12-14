// @generated sha256:64bb82b71bd5c79a81a3cf8c531e9e8c9c2995ecbd0006e99e26969f8d4d1032
// Source: shared/design-tokens/design-tokens.json (Vantage Client — Obsidian Optics v1.0.0) — DO NOT EDIT MANUALLY

#![allow(dead_code, clippy::all, clippy::pedantic)]

/// Normalized linear-range RGBA color `[r, g, b, a]` in `0.0..=1.0`.
pub type Rgba = [f32; 4];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TypeScaleToken {
    pub font: &'static str,
    pub size_px: f32,
    pub line_height_px: f32,
    pub weight: u16,
    pub tracking_em: f32,
}

pub mod colors {
    use super::Rgba;

    pub const ACCENT_PRIMARY: Rgba = [0.2980_f32, 0.5529_f32, 1.0000_f32, 1.0000_f32];
    pub const ACCENT_PRIMARY_EDGE: Rgba = [0.2980_f32, 0.5529_f32, 1.0000_f32, 0.3400_f32];
    pub const ACCENT_PRIMARY_HOVER: Rgba = [0.3922_f32, 0.6196_f32, 1.0000_f32, 1.0000_f32];
    pub const ACCENT_PRIMARY_PRESS: Rgba = [0.2314_f32, 0.4824_f32, 0.9098_f32, 1.0000_f32];
    pub const ACCENT_PRIMARY_SOFT: Rgba = [0.2980_f32, 0.5529_f32, 1.0000_f32, 0.1400_f32];
    pub const ACCENT_SECONDARY: Rgba = [0.1765_f32, 0.8314_f32, 0.7490_f32, 1.0000_f32];
    pub const ACCENT_SECONDARY_SOFT: Rgba = [0.1765_f32, 0.8314_f32, 0.7490_f32, 0.1200_f32];
    pub const BG_BACKDROP_DIM_INGAME: Rgba = [0.0000_f32, 0.0000_f32, 0.0000_f32, 0.3500_f32];
    pub const BG_CANVAS: Rgba = [0.0392_f32, 0.0471_f32, 0.0627_f32, 1.0000_f32];
    pub const BG_GLASS_INGAME: Rgba = [0.0392_f32, 0.0471_f32, 0.0667_f32, 0.8400_f32];
    pub const BG_GLASS_LAUNCHER: Rgba = [0.0510_f32, 0.0627_f32, 0.0863_f32, 0.7800_f32];
    pub const BG_HUD_WIDGET: Rgba = [0.0392_f32, 0.0471_f32, 0.0627_f32, 0.5600_f32];
    pub const BG_INSET: Rgba = [0.0314_f32, 0.0392_f32, 0.0549_f32, 1.0000_f32];
    pub const BG_RAIL: Rgba = [0.0510_f32, 0.0627_f32, 0.0863_f32, 1.0000_f32];
    pub const BG_SURFACE: Rgba = [0.0706_f32, 0.0863_f32, 0.1216_f32, 1.0000_f32];
    pub const BG_SURFACE_ACTIVE: Rgba = [0.1333_f32, 0.1608_f32, 0.2275_f32, 1.0000_f32];
    pub const BG_SURFACE_ELEVATED: Rgba = [0.0902_f32, 0.1098_f32, 0.1569_f32, 1.0000_f32];
    pub const BG_SURFACE_HOVER: Rgba = [0.1098_f32, 0.1333_f32, 0.1882_f32, 1.0000_f32];
    pub const BORDER_DEFAULT: Rgba = [1.0000_f32, 1.0000_f32, 1.0000_f32, 0.1000_f32];
    pub const BORDER_FOCUS: Rgba = [0.2980_f32, 0.5529_f32, 1.0000_f32, 0.6500_f32];
    pub const BORDER_STRONG: Rgba = [1.0000_f32, 1.0000_f32, 1.0000_f32, 0.1800_f32];
    pub const BORDER_SUBTLE: Rgba = [1.0000_f32, 1.0000_f32, 1.0000_f32, 0.0600_f32];
    pub const STATUS_ACTIVE_BG: Rgba = [0.2980_f32, 0.5529_f32, 1.0000_f32, 0.1400_f32];
    pub const STATUS_ACTIVE_BORDER: Rgba = [0.2980_f32, 0.5529_f32, 1.0000_f32, 0.3200_f32];
    pub const STATUS_ACTIVE_FG: Rgba = [0.4980_f32, 0.6902_f32, 1.0000_f32, 1.0000_f32];
    pub const STATUS_ERROR_BG: Rgba = [0.9373_f32, 0.2667_f32, 0.2667_f32, 0.1200_f32];
    pub const STATUS_ERROR_BORDER: Rgba = [0.9373_f32, 0.2667_f32, 0.2667_f32, 0.3000_f32];
    pub const STATUS_ERROR_FG: Rgba = [0.9725_f32, 0.4431_f32, 0.4431_f32, 1.0000_f32];
    pub const STATUS_READY_BG: Rgba = [0.1333_f32, 0.7725_f32, 0.3686_f32, 0.1200_f32];
    pub const STATUS_READY_BORDER: Rgba = [0.1333_f32, 0.7725_f32, 0.3686_f32, 0.2800_f32];
    pub const STATUS_READY_FG: Rgba = [0.2902_f32, 0.8706_f32, 0.5020_f32, 1.0000_f32];
    pub const STATUS_WARN_BG: Rgba = [0.9608_f32, 0.6196_f32, 0.0431_f32, 0.1200_f32];
    pub const STATUS_WARN_BORDER: Rgba = [0.9608_f32, 0.6196_f32, 0.0431_f32, 0.2800_f32];
    pub const STATUS_WARN_FG: Rgba = [0.9843_f32, 0.7490_f32, 0.1412_f32, 1.0000_f32];
    pub const TAG_LEGACY_BG: Rgba = [0.6549_f32, 0.5451_f32, 0.9804_f32, 0.1200_f32];
    pub const TAG_LEGACY_BORDER: Rgba = [0.6549_f32, 0.5451_f32, 0.9804_f32, 0.2800_f32];
    pub const TAG_LEGACY_FG: Rgba = [0.7686_f32, 0.7098_f32, 0.9922_f32, 1.0000_f32];
    pub const TEXT_DISABLED: Rgba = [0.2510_f32, 0.2863_f32, 0.3608_f32, 1.0000_f32];
    pub const TEXT_PRIMARY: Rgba = [0.9490_f32, 0.9608_f32, 0.9804_f32, 1.0000_f32];
    pub const TEXT_SECONDARY: Rgba = [0.6039_f32, 0.6431_f32, 0.7216_f32, 1.0000_f32];
    pub const TEXT_TERTIARY: Rgba = [0.3922_f32, 0.4392_f32, 0.5294_f32, 1.0000_f32];
}

pub mod effects {
    pub const BLUR_INGAME_PX: f32 = 20.00_f32;
}

pub mod typography {
    use super::TypeScaleToken;

    pub const BODY: TypeScaleToken = TypeScaleToken {
        font: "sans",
        size_px: 13.00_f32,
        line_height_px: 20.00_f32,
        weight: 400,
        tracking_em: 0.0000_f32,
    };
    pub const CAPTION: TypeScaleToken = TypeScaleToken {
        font: "sans",
        size_px: 12.00_f32,
        line_height_px: 16.00_f32,
        weight: 400,
        tracking_em: 0.0000_f32,
    };
    pub const CONTROL: TypeScaleToken = TypeScaleToken {
        font: "sans",
        size_px: 13.00_f32,
        line_height_px: 16.00_f32,
        weight: 500,
        tracking_em: -0.0050_f32,
    };
    pub const HERO: TypeScaleToken = TypeScaleToken {
        font: "sans",
        size_px: 28.00_f32,
        line_height_px: 34.00_f32,
        weight: 600,
        tracking_em: -0.0250_f32,
    };
    pub const MICRO: TypeScaleToken = TypeScaleToken {
        font: "sans",
        size_px: 11.00_f32,
        line_height_px: 14.00_f32,
        weight: 600,
        tracking_em: 0.0500_f32,
    };
    pub const MONO: TypeScaleToken = TypeScaleToken {
        font: "mono",
        size_px: 12.00_f32,
        line_height_px: 18.00_f32,
        weight: 400,
        tracking_em: 0.0000_f32,
    };
    pub const SECTION: TypeScaleToken = TypeScaleToken {
        font: "sans",
        size_px: 14.00_f32,
        line_height_px: 20.00_f32,
        weight: 600,
        tracking_em: -0.0100_f32,
    };
    pub const TITLE: TypeScaleToken = TypeScaleToken {
        font: "sans",
        size_px: 20.00_f32,
        line_height_px: 28.00_f32,
        weight: 600,
        tracking_em: -0.0200_f32,
    };
}

pub mod spacing {
    pub const SPACE_1: f32 = 4.00_f32;
    pub const SPACE_12: f32 = 48.00_f32;
    pub const SPACE_2: f32 = 8.00_f32;
    pub const SPACE_3: f32 = 12.00_f32;
    pub const SPACE_4: f32 = 16.00_f32;
    pub const SPACE_5: f32 = 20.00_f32;
    pub const SPACE_6: f32 = 24.00_f32;
    pub const SPACE_8: f32 = 32.00_f32;
}

pub mod layout {
    pub const HERO_HEIGHT: f32 = 280.00_f32;
    pub const HUD_INSPECTOR_WIDTH: f32 = 340.00_f32;
    pub const HUD_SAFE_MARGIN: f32 = 12.00_f32;
    pub const HUD_SNAP_GRID: f32 = 8.00_f32;
    pub const INGAME_MODAL_HEIGHT: f32 = 560.00_f32;
    pub const INGAME_MODAL_WIDTH: f32 = 860.00_f32;
    pub const RAIL_WIDTH: f32 = 68.00_f32;
    pub const SETTINGS_MAX_WIDTH: f32 = 680.00_f32;
    pub const SETTINGS_SUBNAV_WIDTH: f32 = 200.00_f32;
    pub const TOPBAR_HEIGHT: f32 = 44.00_f32;
    pub const VERSION_INSPECTOR_WIDTH: f32 = 360.00_f32;
    pub const WINDOW_DEFAULT_HEIGHT: f32 = 740.00_f32;
    pub const WINDOW_DEFAULT_WIDTH: f32 = 1200.00_f32;
    pub const WINDOW_MIN_HEIGHT: f32 = 640.00_f32;
    pub const WINDOW_MIN_WIDTH: f32 = 1024.00_f32;
}

pub mod radii {
    pub const BADGE: f32 = 6.00_f32;
    pub const CARD: f32 = 12.00_f32;
    pub const CONTROL: f32 = 8.00_f32;
    pub const HUD_WIDGET: f32 = 6.00_f32;
    pub const MODAL: f32 = 16.00_f32;
    pub const PILL: f32 = 9999.00_f32;
    pub const WINDOW: f32 = 12.00_f32;
}

pub mod motion {
    pub const DURATION_FAST_MS: u32 = 120;
    pub const DURATION_NORMAL_MS: u32 = 180;
    pub const DURATION_MODAL_MS: u32 = 200;
}
