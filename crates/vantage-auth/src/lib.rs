use thiserror::Error;
use vantage_core::UiError;

/// OS keyring service name. All Microsoft/Xbox/Minecraft tokens live here —
/// never in plaintext files.
pub const KEYRING_SERVICE: &str = "dev.vantage.client";

#[derive(Debug, Error)]
pub enum Error {
    #[error("authentication flow was cancelled by user")]
    Cancelled,
    #[error("OS keyring error: {0}")]
    Keyring(String),
}

impl From<Error> for UiError {
    fn from(err: Error) -> Self {
        Self {
            code: "AUTH_ERROR".to_owned(),
            message: vantage_core::redact(&err.to_string()),
            remediation: Some("Try signing in with Microsoft again.".to_owned()),
        }
    }
}

/// Keyring entry name for a Minecraft account UUID.
#[must_use]
pub fn keyring_entry(account_uuid: &str) -> String {
    format!("msa:{account_uuid}")
}
