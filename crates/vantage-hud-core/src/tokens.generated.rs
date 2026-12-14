// @generated sha256:0fc9ec15e7f936e36a5910873975071ee70ca88b4c729824c95d7e9183ff1b4f
// Source: shared/design-tokens/design-tokens.json (Vantage Client — Cinematic Surface schema v2 / v2.0.0) — DO NOT EDIT MANUALLY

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

    pub const ACCENT_DEFAULT: Rgba = [0.1804_f32, 0.3373_f32, 1.0000_f32, 1.0000_f32];
    pub const ACCENT_EDGE: Rgba = [0.1804_f32, 0.3373_f32, 1.0000_f32, 0.4800_f32];
    pub const ACCENT_FG: Rgba = [0.4863_f32, 0.5961_f32, 1.0000_f32, 1.0000_f32];
    pub const ACCENT_GUIDE: Rgba = [0.1765_f32, 0.8314_f32, 0.7490_f32, 1.0000_f32];
    pub const ACCENT_GUIDE_SOFT: Rgba = [0.1765_f32, 0.8314_f32, 0.7490_f32, 0.1400_f32];
    pub const ACCENT_HOVER: Rgba = [0.2549_f32, 0.4000_f32, 1.0000_f32, 1.0000_f32];
    pub const ACCENT_PRESS: Rgba = [0.1373_f32, 0.2784_f32, 0.9020_f32, 1.0000_f32];
    pub const ACCENT_SOFT: Rgba = [0.1804_f32, 0.3373_f32, 1.0000_f32, 0.1600_f32];
    pub const BORDER_CONTROL: Rgba = [1.0000_f32, 1.0000_f32, 1.0000_f32, 0.3400_f32];
    pub const BORDER_FOCUS: Rgba = [0.4863_f32, 0.5961_f32, 1.0000_f32, 1.0000_f32];
    pub const BORDER_HAIRLINE: Rgba = [1.0000_f32, 1.0000_f32, 1.0000_f32, 0.0700_f32];
    pub const BORDER_STRONG: Rgba = [1.0000_f32, 1.0000_f32, 1.0000_f32, 0.4400_f32];
    pub const BORDER_SUBTLE: Rgba = [1.0000_f32, 1.0000_f32, 1.0000_f32, 0.1200_f32];
    pub const PROVIDER_CURSEFORGE: Rgba = [0.9451_f32, 0.3922_f32, 0.2118_f32, 1.0000_f32];
    pub const PROVIDER_CURSEFORGE_SOFT: Rgba = [0.9451_f32, 0.3922_f32, 0.2118_f32, 0.1400_f32];
    pub const PROVIDER_MODRINTH: Rgba = [0.0000_f32, 0.6863_f32, 0.3608_f32, 1.0000_f32];
    pub const PROVIDER_MODRINTH_SOFT: Rgba = [0.0000_f32, 0.6863_f32, 0.3608_f32, 0.1400_f32];
    pub const STATE_ERROR_BG: Rgba = [0.9725_f32, 0.4431_f32, 0.4431_f32, 0.1400_f32];
    pub const STATE_ERROR_EDGE: Rgba = [0.9725_f32, 0.4431_f32, 0.4431_f32, 0.3800_f32];
    pub const STATE_ERROR_FG: Rgba = [0.9725_f32, 0.4431_f32, 0.4431_f32, 1.0000_f32];
    pub const STATE_LEGACY_BG: Rgba = [0.6549_f32, 0.5451_f32, 0.9804_f32, 0.1400_f32];
    pub const STATE_LEGACY_EDGE: Rgba = [0.6549_f32, 0.5451_f32, 0.9804_f32, 0.3600_f32];
    pub const STATE_LEGACY_FG: Rgba = [0.6549_f32, 0.5451_f32, 0.9804_f32, 1.0000_f32];
    pub const STATE_READY_BG: Rgba = [0.2039_f32, 0.8275_f32, 0.6000_f32, 0.1400_f32];
    pub const STATE_READY_EDGE: Rgba = [0.2039_f32, 0.8275_f32, 0.6000_f32, 0.3600_f32];
    pub const STATE_READY_FG: Rgba = [0.2039_f32, 0.8275_f32, 0.6000_f32, 1.0000_f32];
    pub const STATE_WARN_BG: Rgba = [0.9843_f32, 0.7490_f32, 0.1412_f32, 0.1400_f32];
    pub const STATE_WARN_EDGE: Rgba = [0.9843_f32, 0.7490_f32, 0.1412_f32, 0.3600_f32];
    pub const STATE_WARN_FG: Rgba = [0.9843_f32, 0.7490_f32, 0.1412_f32, 1.0000_f32];
    pub const SURFACE_ACTIVE: Rgba = [0.1333_f32, 0.1529_f32, 0.1961_f32, 1.0000_f32];
    pub const SURFACE_BACKDROP_DIM: Rgba = [0.0000_f32, 0.0000_f32, 0.0000_f32, 0.4500_f32];
    pub const SURFACE_BASE: Rgba = [0.0627_f32, 0.0745_f32, 0.0941_f32, 1.0000_f32];
    pub const SURFACE_CANVAS: Rgba = [0.0431_f32, 0.0510_f32, 0.0627_f32, 1.0000_f32];
    pub const SURFACE_CARD: Rgba = [0.0784_f32, 0.0902_f32, 0.1137_f32, 1.0000_f32];
    pub const SURFACE_CLOSE_HOVER: Rgba = [0.7686_f32, 0.1686_f32, 0.1098_f32, 1.0000_f32];
    pub const SURFACE_HEADER: Rgba = [0.0431_f32, 0.0510_f32, 0.0627_f32, 0.8200_f32];
    pub const SURFACE_HUD_WIDGET: Rgba = [0.0431_f32, 0.0510_f32, 0.0627_f32, 0.6200_f32];
    pub const SURFACE_INSET: Rgba = [0.0314_f32, 0.0392_f32, 0.0510_f32, 1.0000_f32];
    pub const SURFACE_OVERLAY: Rgba = [0.0431_f32, 0.0510_f32, 0.0627_f32, 0.8600_f32];
    pub const SURFACE_RAISED: Rgba = [0.1020_f32, 0.1176_f32, 0.1490_f32, 1.0000_f32];
    pub const TEXT_DISABLED: Rgba = [0.3333_f32, 0.3647_f32, 0.4392_f32, 1.0000_f32];
    pub const TEXT_MUTED: Rgba = [0.5020_f32, 0.5373_f32, 0.6157_f32, 1.0000_f32];
    pub const TEXT_ON_ACCENT: Rgba = [1.0000_f32, 1.0000_f32, 1.0000_f32, 1.0000_f32];
    pub const TEXT_PRIMARY: Rgba = [0.9569_f32, 0.9647_f32, 0.9804_f32, 1.0000_f32];
    pub const TEXT_SECONDARY: Rgba = [0.6510_f32, 0.6824_f32, 0.7490_f32, 1.0000_f32];
}

pub mod effects {
    pub const BLUR_STATIC_PX: f32 = 14.00_f32;
}

pub mod typography {
    use super::TypeScaleToken;

    pub const BODY: TypeScaleToken = TypeScaleToken {
        font: "sans",
        size_px: 14.00_f32,
        line_height_px: 20.00_f32,
        weight: 400,
        tracking_em: 0.0000_f32,
    };
    pub const CAPTION: TypeScaleToken = TypeScaleToken {
        font: "sans",
        size_px: 12.00_f32,
        line_height_px: 16.00_f32,
        weight: 500,
        tracking_em: 0.0100_f32,
    };
    pub const DISPLAY: TypeScaleToken = TypeScaleToken {
        font: "sans",
        size_px: 48.00_f32,
        line_height_px: 52.00_f32,
        weight: 600,
        tracking_em: -0.0350_f32,
    };
    pub const DISPLAY_COMPACT: TypeScaleToken = TypeScaleToken {
        font: "sans",
        size_px: 40.00_f32,
        line_height_px: 44.00_f32,
        weight: 600,
        tracking_em: -0.0350_f32,
    };
    pub const HEADING: TypeScaleToken = TypeScaleToken {
        font: "sans",
        size_px: 28.00_f32,
        line_height_px: 34.00_f32,
        weight: 600,
        tracking_em: -0.0250_f32,
    };
    pub const MONO: TypeScaleToken = TypeScaleToken {
        font: "mono",
        size_px: 12.00_f32,
        line_height_px: 18.00_f32,
        weight: 400,
        tracking_em: 0.0000_f32,
    };
    pub const STAT: TypeScaleToken = TypeScaleToken {
        font: "mono",
        size_px: 28.00_f32,
        line_height_px: 32.00_f32,
        weight: 500,
        tracking_em: -0.0200_f32,
    };
    pub const TITLE: TypeScaleToken = TypeScaleToken {
        font: "sans",
        size_px: 16.00_f32,
        line_height_px: 22.00_f32,
        weight: 600,
        tracking_em: -0.0150_f32,
    };
}

pub mod spacing {
    pub const SPACE_1: f32 = 4.00_f32;
    pub const SPACE_10: f32 = 40.00_f32;
    pub const SPACE_12: f32 = 48.00_f32;
    pub const SPACE_2: f32 = 8.00_f32;
    pub const SPACE_3: f32 = 12.00_f32;
    pub const SPACE_4: f32 = 16.00_f32;
    pub const SPACE_5: f32 = 20.00_f32;
    pub const SPACE_6: f32 = 24.00_f32;
    pub const SPACE_8: f32 = 32.00_f32;
}

pub mod layout {
    pub const CONTENT_MAX_WIDTH: f32 = 1240.00_f32;
    pub const HEADER_HEIGHT: f32 = 56.00_f32;
    pub const HERO_HEIGHT: f32 = 336.00_f32;
    pub const HERO_HEIGHT_COMPACT: f32 = 272.00_f32;
    pub const HUD_SAFE_MARGIN: f32 = 12.00_f32;
    pub const HUD_SNAP_GRID: f32 = 8.00_f32;
    pub const INGAME_MODAL_HEIGHT: f32 = 560.00_f32;
    pub const INGAME_MODAL_WIDTH: f32 = 880.00_f32;
    pub const INSPECTOR_WIDTH: f32 = 360.00_f32;
    pub const INSPECTOR_WIDTH_COMPACT: f32 = 316.00_f32;
    pub const SCROLLBAR_INSET: f32 = 3.00_f32;
    pub const SCROLLBAR_WIDTH: f32 = 10.00_f32;
    pub const SETTINGS_FORM_MAX_WIDTH: f32 = 720.00_f32;
    pub const SETTINGS_NAV_WIDTH: f32 = 208.00_f32;
    pub const WINDOW_DEFAULT_HEIGHT: f32 = 827.00_f32;
    pub const WINDOW_DEFAULT_WIDTH: f32 = 1200.00_f32;
    pub const WINDOW_MIN_HEIGHT: f32 = 640.00_f32;
    pub const WINDOW_MIN_WIDTH: f32 = 1024.00_f32;
}

pub mod radii {
    pub const AVATAR: f32 = 6.00_f32;
    pub const BADGE: f32 = 6.00_f32;
    pub const CARD: f32 = 14.00_f32;
    pub const CONTROL: f32 = 9.00_f32;
    pub const HUD_WIDGET: f32 = 6.00_f32;
    pub const MODAL: f32 = 16.00_f32;
    pub const PILL: f32 = 9999.00_f32;
    pub const WINDOW: f32 = 12.00_f32;
}

pub mod motion {
    pub const DURATION_FAST_MS: u32 = 110;
    pub const DURATION_NAV_MS: u32 = 160;
    pub const DURATION_MODAL_MS: u32 = 180;
}
