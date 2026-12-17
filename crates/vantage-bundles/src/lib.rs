#![allow(clippy::missing_errors_doc, clippy::must_use_candidate)]

use serde::{Deserialize, Serialize};
use sha1::{Digest as _, Sha1};
use thiserror::Error;
use vantage_core::{LoaderKind, RendererPreference, UiError};

/// Version of the `.vantage` manifest format.
pub const BUNDLE_SCHEMA: u32 = 1;

/// Hard cap on a bundle payload; HUD layouts are small and mods are metadata only.
pub const MAX_BUNDLE_BYTES: usize = 512 * 1024;

#[derive(Debug, Error)]
pub enum Error {
    #[error("bundle schema {0} is not supported")]
    UnsupportedSchema(u32),
    #[error("bundle is too large")]
    TooLarge,
    #[error("invalid bundle field: {0}")]
    Invalid(String),
    #[error("bundle JSON error: {0}")]
    Json(#[from] serde_json::Error),
}

impl From<Error> for UiError {
    fn from(err: Error) -> Self {
        Self {
            code: "BUNDLE_ERROR".to_owned(),
            message: vantage_core::redact(&err.to_string()),
            remediation: Some(
                "Export a fresh .vantage bundle from Vantage and try again.".to_owned(),
            ),
        }
    }
}

/// Alphabet for share codes: no `I`, `O`, `0` or `1` so codes are unambiguous when read aloud.
pub const SHARE_CODE_ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

/// Prefix printed on every Vantage share code.
pub const SHARE_CODE_PREFIX: &str = "VNT-";

/// One managed mod reference. JARs are never embedded in a bundle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BundleMod {
    pub slug: String,
    pub version: String,
    pub filename: String,
    pub sha1: String,
}

/// Portable Vantage profile bundle. Contains no copyrighted files.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Bundle {
    pub schema: u32,
    pub name: String,
    pub mc_version: String,
    pub loader: LoaderKind,
    pub renderer: RendererPreference,
    pub ram_gb: u32,
    pub hud_preset: String,
    #[serde(default)]
    pub hud: Option<serde_json::Value>,
    /// Preset name used by the managed-mod manifest (`performance`, `argentum`, ...).
    #[serde(default)]
    pub preset: Option<String>,
    #[serde(default)]
    pub mods: Vec<BundleMod>,
}

/// Normalises user input (`vnt 84k2`, `VNT84K2`) into canonical `VNT-84K2` form.
#[must_use]
pub fn normalize_share_code(input: &str) -> String {
    let upper = input.trim().to_ascii_uppercase();
    let without_prefix = upper.strip_prefix("VNT").unwrap_or(&upper);
    let body: String = without_prefix
        .chars()
        .filter(|c| c.is_ascii() && SHARE_CODE_ALPHABET.contains(&(*c as u8)))
        .collect();
    if body.len() >= 4 {
        format!("{SHARE_CODE_PREFIX}{}", &body[..4])
    } else {
        format!("{SHARE_CODE_PREFIX}{body}")
    }
}

/// Validates a Vantage share code of the form `VNT-XXXX`.
#[must_use]
pub fn is_valid_share_code(input: &str) -> bool {
    let canonical = normalize_share_code(input);
    let body = canonical
        .strip_prefix(SHARE_CODE_PREFIX)
        .unwrap_or_default();
    body.len() == 4 && body.bytes().all(|b| SHARE_CODE_ALPHABET.contains(&b))
}

/// Stable 4-character identifier derived from the bundle payload.
#[must_use]
pub fn code_for(payload: &str) -> String {
    let mut hasher = Sha1::new();
    hasher.update(payload.as_bytes());
    let digest = hasher.finalize();
    let body: String = digest
        .iter()
        .take(4)
        .map(|byte| char::from(SHARE_CODE_ALPHABET[usize::from(byte & 0x1f)]))
        .collect();
    format!("{SHARE_CODE_PREFIX}{body}")
}

/// Serialises and validates a bundle, returning its share code and JSON.
pub fn export(bundle: &Bundle) -> Result<(String, String), Error> {
    validate(bundle)?;
    let json = serde_json::to_string_pretty(bundle)?;
    if json.len() > MAX_BUNDLE_BYTES {
        return Err(Error::TooLarge);
    }
    let code = code_for(&json);
    Ok((code, json))
}

/// Parses and validates a `.vantage` manifest.
pub fn import(json: &str) -> Result<Bundle, Error> {
    if json.len() > MAX_BUNDLE_BYTES {
        return Err(Error::TooLarge);
    }
    let bundle: Bundle = serde_json::from_str(json)?;
    validate(&bundle)?;
    Ok(bundle)
}

/// Validates values that cross the bundle boundary.
pub fn validate(bundle: &Bundle) -> Result<(), Error> {
    if bundle.schema != BUNDLE_SCHEMA {
        return Err(Error::UnsupportedSchema(bundle.schema));
    }
    if !valid_name(&bundle.name) {
        return Err(Error::Invalid("name".to_owned()));
    }
    if !valid_token(&bundle.mc_version, 32) {
        return Err(Error::Invalid("mcVersion".to_owned()));
    }
    if !(1..=64).contains(&bundle.ram_gb) {
        return Err(Error::Invalid("ramGb".to_owned()));
    }
    if !valid_name(&bundle.hud_preset) {
        return Err(Error::Invalid("hudPreset".to_owned()));
    }
    if let Some(preset) = &bundle.preset
        && !valid_token(preset, 32)
    {
        return Err(Error::Invalid("preset".to_owned()));
    }
    if let Some(hud) = &bundle.hud {
        validate_hud(hud)?;
    }
    if bundle.mods.len() > 256 {
        return Err(Error::Invalid("mods".to_owned()));
    }
    let mut filenames = std::collections::BTreeSet::new();
    for item in &bundle.mods {
        if !valid_token(&item.slug, 64) {
            return Err(Error::Invalid(format!("mods.{}.slug", item.slug)));
        }
        if !valid_name(&item.version) {
            return Err(Error::Invalid(format!("mods.{}.version", item.slug)));
        }
        if !valid_jar_name(&item.filename) {
            return Err(Error::Invalid(format!("mods.{}.filename", item.slug)));
        }
        if !is_sha1(&item.sha1) {
            return Err(Error::Invalid(format!("mods.{}.sha1", item.slug)));
        }
        if !filenames.insert(item.filename.as_str()) {
            return Err(Error::Invalid("duplicate mod filename".to_owned()));
        }
    }
    Ok(())
}

const HUD_ANCHORS: &[&str] = &[
    "top_left",
    "top_center",
    "top_right",
    "middle_left",
    "center",
    "middle_right",
    "bottom_left",
    "bottom_center",
    "bottom_right",
];

fn validate_hud(hud: &serde_json::Value) -> Result<(), Error> {
    let Some(items) = hud.as_array() else {
        return Err(Error::Invalid("hud".to_owned()));
    };
    if items.len() > 32 {
        return Err(Error::Invalid("hud".to_owned()));
    }
    let mut ids = std::collections::BTreeSet::new();
    for item in items {
        let Some(object) = item.as_object() else {
            return Err(Error::Invalid("hud entry".to_owned()));
        };
        let Some(id) = object.get("id").and_then(serde_json::Value::as_str) else {
            return Err(Error::Invalid("hud.id".to_owned()));
        };
        if !valid_token(id, 32) || !ids.insert(id) {
            return Err(Error::Invalid(format!("hud.{id}.id")));
        }
        for key in ["label", "category"] {
            if let Some(value) = object.get(key) {
                let Some(text) = value.as_str() else {
                    return Err(Error::Invalid(format!("hud.{id}.{key}")));
                };
                if !valid_name(text) {
                    return Err(Error::Invalid(format!("hud.{id}.{key}")));
                }
            }
        }
        if let Some(enabled) = object.get("enabled")
            && !enabled.is_boolean()
        {
            return Err(Error::Invalid(format!("hud.{id}.enabled")));
        }
        if let Some(anchor) = object.get("anchor") {
            let Some(anchor) = anchor.as_str() else {
                return Err(Error::Invalid(format!("hud.{id}.anchor")));
            };
            if !HUD_ANCHORS.contains(&anchor) {
                return Err(Error::Invalid(format!("hud.{id}.anchor")));
            }
        }
        if let Some(x) = object.get("x") {
            let Some(value) = x.as_f64() else {
                return Err(Error::Invalid(format!("hud.{id}.x")));
            };
            if !value.is_finite() || !(0.0..=4096.0).contains(&value) {
                return Err(Error::Invalid(format!("hud.{id}.x")));
            }
        }
        if let Some(y) = object.get("y") {
            let Some(value) = y.as_f64() else {
                return Err(Error::Invalid(format!("hud.{id}.y")));
            };
            if !value.is_finite() || !(0.0..=4096.0).contains(&value) {
                return Err(Error::Invalid(format!("hud.{id}.y")));
            }
        }
        if let Some(scale) = object.get("scale") {
            let Some(value) = scale.as_f64() else {
                return Err(Error::Invalid(format!("hud.{id}.scale")));
            };
            if !value.is_finite() || !(0.25..=4.0).contains(&value) {
                return Err(Error::Invalid(format!("hud.{id}.scale")));
            }
        }
        if let Some(opacity) = object.get("opacity") {
            let Some(value) = opacity.as_f64() else {
                return Err(Error::Invalid(format!("hud.{id}.opacity")));
            };
            if !value.is_finite() || !(0.0..=1.0).contains(&value) {
                return Err(Error::Invalid(format!("hud.{id}.opacity")));
            }
        }
    }
    Ok(())
}

fn valid_name(value: &str) -> bool {
    let trimmed = value.trim();
    !trimmed.is_empty() && trimmed.len() <= 80 && !trimmed.chars().any(char::is_control)
}

fn valid_token(value: &str, max: usize) -> bool {
    !value.is_empty()
        && value.len() <= max
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
}

fn valid_jar_name(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 128
        && value.to_ascii_lowercase().ends_with(".jar")
        && !value.contains(['/', '\\', ':'])
        && !value.starts_with('.')
}

fn is_sha1(value: &str) -> bool {
    value.len() == 40 && value.bytes().all(|b| b.is_ascii_hexdigit())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bundle() -> Bundle {
        Bundle {
            schema: BUNDLE_SCHEMA,
            name: "Hypixel 1.8.9 · Argentum".to_owned(),
            mc_version: "1.8.9".to_owned(),
            loader: LoaderKind::Ornithe,
            renderer: RendererPreference::Opengl,
            ram_gb: 3,
            hud_preset: "Minimal PvP".to_owned(),
            hud: Some(serde_json::json!([{ "id": "fps" }])),
            preset: Some("argentum".to_owned()),
            mods: vec![BundleMod {
                slug: "argentum".to_owned(),
                version: "1.2.0".to_owned(),
                filename: "argentum-1.2.0.jar".to_owned(),
                sha1: "8a2d0f315cac1daca0beaa7e5507f0f11c846ff0".to_owned(),
            }],
        }
    }

    #[test]
    fn round_trips_and_derives_a_code() {
        let original = bundle();
        let (code, json) = export(&original).unwrap_or_else(|err| panic!("export: {err}"));
        assert!(is_valid_share_code(&code));
        assert_eq!(code, code_for(&json));
        let decoded = import(&json).unwrap_or_else(|err| panic!("import: {err}"));
        assert_eq!(decoded, original);
    }

    #[test]
    fn rejects_path_traversal_and_bad_hashes() {
        let mut bad = bundle();
        bad.mods[0].filename = "../evil.jar".to_owned();
        assert!(import(&serde_json::to_string(&bad).unwrap_or_default()).is_err());

        let mut bad = bundle();
        bad.mods[0].sha1 = "nope".to_owned();
        assert!(import(&serde_json::to_string(&bad).unwrap_or_default()).is_err());
    }

    #[test]
    fn rejects_malformed_hud_layouts() {
        let mut bad = bundle();
        bad.hud = Some(serde_json::json!({ "id": "fps" }));
        assert!(validate(&bad).is_err());

        let mut bad = bundle();
        bad.hud = Some(serde_json::json!([{ "id": "fps" }, { "id": "fps" }]));
        assert!(validate(&bad).is_err());

        let mut bad = bundle();
        bad.hud = Some(serde_json::json!([{ "id": "fps", "anchor": "nowhere" }]));
        assert!(validate(&bad).is_err());

        let mut bad = bundle();
        bad.hud = Some(serde_json::json!([{ "id": "fps", "opacity": 4.0 }]));
        assert!(validate(&bad).is_err());

        let mut good = bundle();
        good.hud = Some(serde_json::json!([{
            "id": "fps",
            "label": "FPS Counter",
            "category": "Performance",
            "enabled": true,
            "anchor": "top_left",
            "x": 12.0,
            "y": 12.0,
            "scale": 1.0,
            "opacity": 0.6
        }]));
        assert!(validate(&good).is_ok());
    }

    #[test]
    fn rejects_unsupported_schema() {
        let mut bad = bundle();
        bad.schema = 99;
        assert!(matches!(validate(&bad), Err(Error::UnsupportedSchema(99))));
    }

    #[test]
    fn normalizes_existing_codes() {
        assert_eq!(normalize_share_code("vnt 84k2"), "VNT-84K2");
        assert!(is_valid_share_code("VNT-84K2"));
        assert!(!is_valid_share_code("VNT-0O1I"));
    }
}
