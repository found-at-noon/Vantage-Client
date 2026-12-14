use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use anyhow::{Context, Result, bail};
use serde::Deserialize;
use sha2::{Digest, Sha256};

const TOKENS_JSON_REL: &str = "shared/design-tokens/design-tokens.json";
const CSS_OUT_REL: &str = "apps/desktop/src/styles/tokens.generated.css";
const RUST_OUT_REL: &str = "crates/vantage-hud-core/src/tokens.generated.rs";

#[derive(Deserialize)]
struct DesignTokens {
    meta: Meta,
    surface: BTreeMap<String, String>,
    text: BTreeMap<String, String>,
    accent: BTreeMap<String, String>,
    border: BTreeMap<String, String>,
    state: BTreeMap<String, String>,
    provider: BTreeMap<String, String>,
    hero: HeroTokens,
    elevation: BTreeMap<String, String>,
    typography: Typography,
    spacing_px: BTreeMap<String, f32>,
    layout_px: BTreeMap<String, f32>,
    radius_px: BTreeMap<String, f32>,
    motion: Motion,
}

#[derive(Deserialize)]
struct Meta {
    name: String,
    schema: u32,
    version: String,
}

#[derive(Deserialize)]
struct HeroTokens {
    #[serde(rename = "scrim-top")]
    scrim_top: String,
    #[serde(rename = "scrim-bottom")]
    scrim_bottom: String,
    #[serde(rename = "scrim-left")]
    scrim_left: String,
    #[serde(rename = "card-scrim")]
    card_scrim: String,
    #[serde(rename = "mesh-legacy")]
    mesh_legacy: String,
    #[serde(rename = "mesh-modern")]
    mesh_modern: String,
    #[serde(rename = "mesh-classic")]
    mesh_classic: String,
    #[serde(rename = "blur-static-px")]
    blur_static_px: f32,
}

#[derive(Deserialize)]
struct Typography {
    fonts: BTreeMap<String, String>,
    scale: BTreeMap<String, TypeStyle>,
    wordmark: Wordmark,
}

#[derive(Deserialize)]
struct TypeStyle {
    font: String,
    size_px: f32,
    line_height_px: f32,
    weight: u16,
    tracking_em: f32,
}

#[derive(Deserialize)]
struct Wordmark {
    size_px: f32,
    weight: u16,
    tracking_em: f32,
}

#[derive(Deserialize)]
struct Motion {
    easing: String,
    #[serde(rename = "fast-ms")]
    fast_ms: u32,
    #[serde(rename = "nav-ms")]
    nav_ms: u32,
    #[serde(rename = "modal-ms")]
    modal_ms: u32,
}

pub fn run(root: &Path, check_only: bool) -> Result<()> {
    let source_path = root.join(TOKENS_JSON_REL);
    let raw = fs::read_to_string(&source_path)
        .with_context(|| format!("failed to read {}", source_path.display()))?;
    let normalized = raw.replace("\r\n", "\n");
    let digest = sha256_hex(&normalized);

    let tokens: DesignTokens = serde_json::from_str(&normalized)
        .with_context(|| format!("failed to parse {}", source_path.display()))?;

    let css = generate_css(&tokens, &digest);
    let rust = generate_rust(&tokens, &digest)?;

    let css_path = root.join(CSS_OUT_REL);
    let rust_path = root.join(RUST_OUT_REL);

    if check_only {
        verify_file(&css_path, &css)?;
        verify_file(&rust_path, &rust)?;
        println!("tokens --check: up to date (sha256:{digest})");
    } else {
        write_file(&css_path, &css)?;
        write_file(&rust_path, &rust)?;
        println!("tokens: generated {CSS_OUT_REL} and {RUST_OUT_REL} (sha256:{digest})");
    }

    Ok(())
}

fn sha256_hex(content: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(content.as_bytes());
    hex::encode(hasher.finalize())
}

fn write_file(path: &Path, content: &str) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .with_context(|| format!("failed to create directory {}", parent.display()))?;
    }
    fs::write(path, content).with_context(|| format!("failed to write {}", path.display()))
}

fn verify_file(path: &Path, expected: &str) -> Result<()> {
    let actual = fs::read_to_string(path).with_context(|| {
        format!(
            "missing generated file {} — run 'cargo xtask tokens'",
            path.display()
        )
    })?;
    if actual.replace("\r\n", "\n") != expected {
        bail!(
            "stale generated file {} — run 'cargo xtask tokens'",
            path.display()
        );
    }
    Ok(())
}

fn color_groups(tokens: &DesignTokens) -> [(&'static str, &BTreeMap<String, String>); 6] {
    [
        ("accent", &tokens.accent),
        ("border", &tokens.border),
        ("provider", &tokens.provider),
        ("state", &tokens.state),
        ("surface", &tokens.surface),
        ("text", &tokens.text),
    ]
}

fn generate_css(tokens: &DesignTokens, digest: &str) -> String {
    let mut out = String::with_capacity(5120);
    let _ = writeln!(out, "/* @generated sha256:{digest} */");
    let _ = writeln!(
        out,
        "/* Source: {TOKENS_JSON_REL} ({} schema v{} / v{}) — DO NOT EDIT MANUALLY */",
        tokens.meta.name, tokens.meta.schema, tokens.meta.version
    );
    out.push('\n');

    out.push_str("@theme {\n");
    for (group, entries) in color_groups(tokens) {
        for (name, value) in entries {
            let _ = writeln!(out, "  --color-{group}-{name}: {value};");
        }
    }
    for (name, family) in &tokens.typography.fonts {
        let _ = writeln!(out, "  --font-{name}: {family};");
    }
    for (name, px) in &tokens.radius_px {
        let _ = writeln!(out, "  --radius-{name}: {}px;", format_px(*px));
    }
    out.push_str("}\n\n");

    out.push_str(":root {\n");
    for (group, entries) in color_groups(tokens) {
        for (name, value) in entries {
            let _ = writeln!(out, "  --{group}-{name}: {value};");
        }
    }
    let _ = writeln!(out, "  --hero-scrim-top: {};", tokens.hero.scrim_top);
    let _ = writeln!(out, "  --hero-scrim-bottom: {};", tokens.hero.scrim_bottom);
    let _ = writeln!(out, "  --hero-scrim-left: {};", tokens.hero.scrim_left);
    let _ = writeln!(out, "  --hero-card-scrim: {};", tokens.hero.card_scrim);
    let _ = writeln!(out, "  --hero-mesh-legacy: {};", tokens.hero.mesh_legacy);
    let _ = writeln!(out, "  --hero-mesh-modern: {};", tokens.hero.mesh_modern);
    let _ = writeln!(out, "  --hero-mesh-classic: {};", tokens.hero.mesh_classic);
    let _ = writeln!(
        out,
        "  --hero-blur-static: blur({}px);",
        format_px(tokens.hero.blur_static_px)
    );
    for (name, shadow) in &tokens.elevation {
        let _ = writeln!(out, "  --elevation-{name}: {shadow};");
    }
    for (name, family) in &tokens.typography.fonts {
        let _ = writeln!(out, "  --font-family-{name}: {family};");
    }
    for (name, style) in &tokens.typography.scale {
        let _ = writeln!(out, "  --type-{name}-size: {}px;", format_px(style.size_px));
        let _ = writeln!(
            out,
            "  --type-{name}-lh: {}px;",
            format_px(style.line_height_px)
        );
        let _ = writeln!(out, "  --type-{name}-weight: {};", style.weight);
        let _ = writeln!(
            out,
            "  --type-{name}-track: {}em;",
            format_px(style.tracking_em)
        );
    }
    let _ = writeln!(
        out,
        "  --type-wordmark-size: {}px;",
        format_px(tokens.typography.wordmark.size_px)
    );
    let _ = writeln!(
        out,
        "  --type-wordmark-weight: {};",
        tokens.typography.wordmark.weight
    );
    let _ = writeln!(
        out,
        "  --type-wordmark-track: {}em;",
        format_px(tokens.typography.wordmark.tracking_em)
    );
    for (step, px) in &tokens.spacing_px {
        let _ = writeln!(out, "  --space-{step}: {}px;", format_px(*px));
    }
    for (name, px) in &tokens.layout_px {
        let _ = writeln!(out, "  --layout-{name}: {}px;", format_px(*px));
    }
    for (name, px) in &tokens.radius_px {
        let _ = writeln!(out, "  --radius-{name}: {}px;", format_px(*px));
    }
    let _ = writeln!(out, "  --ease-vantage: {};", tokens.motion.easing);
    let _ = writeln!(out, "  --duration-fast: {}ms;", tokens.motion.fast_ms);
    let _ = writeln!(out, "  --duration-nav: {}ms;", tokens.motion.nav_ms);
    let _ = writeln!(out, "  --duration-modal: {}ms;", tokens.motion.modal_ms);
    out.push_str("}\n");

    out
}

fn generate_rust(tokens: &DesignTokens, digest: &str) -> Result<String> {
    let mut out = String::with_capacity(6144);
    let _ = writeln!(out, "// @generated sha256:{digest}");
    let _ = writeln!(
        out,
        "// Source: {TOKENS_JSON_REL} ({} schema v{} / v{}) — DO NOT EDIT MANUALLY",
        tokens.meta.name, tokens.meta.schema, tokens.meta.version
    );
    out.push('\n');
    out.push_str("#![allow(dead_code, clippy::all, clippy::pedantic)]\n\n");
    out.push_str("/// Normalized linear-range RGBA color `[r, g, b, a]` in `0.0..=1.0`.\n");
    out.push_str("pub type Rgba = [f32; 4];\n\n");
    out.push_str("#[derive(Debug, Clone, Copy, PartialEq)]\n");
    out.push_str("pub struct TypeScaleToken {\n");
    out.push_str("    pub font: &'static str,\n");
    out.push_str("    pub size_px: f32,\n");
    out.push_str("    pub line_height_px: f32,\n");
    out.push_str("    pub weight: u16,\n");
    out.push_str("    pub tracking_em: f32,\n");
    out.push_str("}\n\n");

    out.push_str("pub mod colors {\n");
    out.push_str("    use super::Rgba;\n\n");
    for (group, entries) in color_groups(tokens) {
        for (name, value) in entries {
            let ident = to_const_ident(&format!("{group}_{name}"));
            let [r, g, b, a] = parse_color_rgba(value)
                .with_context(|| format!("invalid color token {group}.{name} = '{value}'"))?;
            let line = format!(
                "    pub const {ident}: Rgba = [{r:.4}_f32, {g:.4}_f32, {b:.4}_f32, {a:.4}_f32];"
            );
            if line.len() > 100 {
                let _ = writeln!(out, "    pub const {ident}: Rgba =");
                let _ = writeln!(
                    out,
                    "        [{r:.4}_f32, {g:.4}_f32, {b:.4}_f32, {a:.4}_f32];"
                );
            } else {
                let _ = writeln!(out, "{line}");
            }
        }
    }
    out.push_str("}\n\n");

    out.push_str("pub mod effects {\n");
    let _ = writeln!(
        out,
        "    pub const BLUR_STATIC_PX: f32 = {:.2}_f32;",
        tokens.hero.blur_static_px
    );
    out.push_str("}\n\n");

    out.push_str("pub mod typography {\n");
    out.push_str("    use super::TypeScaleToken;\n\n");
    for (name, style) in &tokens.typography.scale {
        let ident = to_const_ident(name);
        let _ = writeln!(
            out,
            "    pub const {ident}: TypeScaleToken = TypeScaleToken {{"
        );
        let _ = writeln!(out, "        font: {:?},", style.font);
        let _ = writeln!(out, "        size_px: {:.2}_f32,", style.size_px);
        let _ = writeln!(
            out,
            "        line_height_px: {:.2}_f32,",
            style.line_height_px
        );
        let _ = writeln!(out, "        weight: {},", style.weight);
        let _ = writeln!(out, "        tracking_em: {:.4}_f32,", style.tracking_em);
        out.push_str("    };\n");
    }
    out.push_str("}\n\n");

    out.push_str("pub mod spacing {\n");
    write_px_module(&mut out, &tokens.spacing_px, "SPACE_");
    out.push_str("}\n\n");

    out.push_str("pub mod layout {\n");
    write_px_module(&mut out, &tokens.layout_px, "");
    out.push_str("}\n\n");

    out.push_str("pub mod radii {\n");
    write_px_module(&mut out, &tokens.radius_px, "");
    out.push_str("}\n\n");

    out.push_str("pub mod motion {\n");
    let _ = writeln!(
        out,
        "    pub const DURATION_FAST_MS: u32 = {};",
        tokens.motion.fast_ms
    );
    let _ = writeln!(
        out,
        "    pub const DURATION_NAV_MS: u32 = {};",
        tokens.motion.nav_ms
    );
    let _ = writeln!(
        out,
        "    pub const DURATION_MODAL_MS: u32 = {};",
        tokens.motion.modal_ms
    );
    out.push_str("}\n");

    Ok(out)
}

fn write_px_module(out: &mut String, entries: &BTreeMap<String, f32>, prefix: &str) {
    for (name, px) in entries {
        let ident = format!("{prefix}{}", to_const_ident(name));
        let _ = writeln!(out, "    pub const {ident}: f32 = {px:.2}_f32;");
    }
}

fn format_px(val: f32) -> String {
    if (val.fract()).abs() < f32::EPSILON {
        format!("{val:.0}")
    } else {
        let s = format!("{val:.4}");
        s.trim_end_matches('0').trim_end_matches('.').to_owned()
    }
}

fn to_const_ident(input: &str) -> String {
    input
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_uppercase()
            } else {
                '_'
            }
        })
        .collect()
}

fn parse_color_rgba(input: &str) -> Result<[f32; 4]> {
    let trimmed = input.trim();
    if let Some(hex_str) = trimmed.strip_prefix('#') {
        match hex_str.len() {
            6 => {
                let r = u8::from_str_radix(&hex_str[0..2], 16)?;
                let g = u8::from_str_radix(&hex_str[2..4], 16)?;
                let b = u8::from_str_radix(&hex_str[4..6], 16)?;
                return Ok([
                    f32::from(r) / 255.0,
                    f32::from(g) / 255.0,
                    f32::from(b) / 255.0,
                    1.0,
                ]);
            }
            8 => {
                let r = u8::from_str_radix(&hex_str[0..2], 16)?;
                let g = u8::from_str_radix(&hex_str[2..4], 16)?;
                let b = u8::from_str_radix(&hex_str[4..6], 16)?;
                let a = u8::from_str_radix(&hex_str[6..8], 16)?;
                return Ok([
                    f32::from(r) / 255.0,
                    f32::from(g) / 255.0,
                    f32::from(b) / 255.0,
                    f32::from(a) / 255.0,
                ]);
            }
            _ => bail!("expected #RRGGBB or #RRGGBBAA"),
        }
    }

    if let Some(inner) = trimmed
        .strip_prefix("rgba(")
        .and_then(|s| s.strip_suffix(')'))
    {
        let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
        if parts.len() != 4 {
            bail!("expected 4 comma-separated components in rgba()");
        }
        let r: f32 = parts[0].parse()?;
        let g: f32 = parts[1].parse()?;
        let b: f32 = parts[2].parse()?;
        let a: f32 = parts[3].parse()?;
        return Ok([r / 255.0, g / 255.0, b / 255.0, a]);
    }

    bail!("unsupported color format: {trimmed}")
}
