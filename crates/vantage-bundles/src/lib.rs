use thiserror::Error;
use vantage_core::UiError;

#[derive(Debug, Error)]
pub enum Error {
    #[error("invalid Vantage share code: {0}")]
    InvalidShareCode(String),
    #[error(transparent)]
    Loader(#[from] vantage_loaders::Error),
    #[error(transparent)]
    Snapshot(#[from] vantage_snapshots::Error),
    #[error(transparent)]
    Download(#[from] vantage_downloader::Error),
}

impl From<Error> for UiError {
    fn from(err: Error) -> Self {
        Self {
            code: "BUNDLE_ERROR".to_owned(),
            message: vantage_core::redact(&err.to_string()),
            remediation: Some("Verify the 6-character code or .vantage manifest file.".to_owned()),
        }
    }
}

/// Alphabet for share codes: no `I`, `O`, `0` or `1` so codes are unambiguous when read aloud.
pub const SHARE_CODE_ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";

/// Prefix printed on every Vantage share code.
pub const SHARE_CODE_PREFIX: &str = "VNT-";

/// Normalises user input (`vnt 84k2`, `VNT84K2`) into canonical `VNT-84K2` form.
#[must_use]
pub fn normalize_share_code(input: &str) -> String {
    let upper = input.trim().to_ascii_uppercase();
    let without_prefix = upper.strip_prefix("VNT").unwrap_or(&upper);
    let body: String = without_prefix
        .chars()
        .filter(|c| SHARE_CODE_ALPHABET.contains(&(*c as u8)))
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
