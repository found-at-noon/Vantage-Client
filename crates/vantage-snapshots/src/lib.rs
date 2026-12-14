use thiserror::Error;
use vantage_core::UiError;

/// Default number of automatic Time-Machine snapshots retained per profile.
pub const DEFAULT_RETENTION: u32 = 20;

#[derive(Debug, Error)]
pub enum Error {
    #[error("snapshot not found: {id}")]
    NotFound { id: String },
    #[error("snapshot storage I/O error: {0}")]
    Io(#[from] std::io::Error),
}

impl From<Error> for UiError {
    fn from(err: Error) -> Self {
        Self {
            code: "SNAPSHOT_ERROR".to_owned(),
            message: vantage_core::redact(&err.to_string()),
            remediation: None,
        }
    }
}

/// Human label for a snapshot reason, used by the History timeline.
#[must_use]
pub const fn reason_label(reason: &str) -> &str {
    match reason.as_bytes() {
        b"mod-update" => "Before mod update",
        b"loader-change" => "Before loader change",
        b"hud-edit" => "Before HUD edit",
        b"bundle-import" => "Before bundle import",
        _ => "Manual snapshot",
    }
}
