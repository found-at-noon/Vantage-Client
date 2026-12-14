use thiserror::Error;
use vantage_core::{LoaderKind, McEra, UiError};

#[derive(Debug, Error)]
pub enum Error {
    #[error("loader {loader:?} is incompatible with era {era:?}")]
    IncompatibleLoader { loader: LoaderKind, era: McEra },
    #[error(transparent)]
    Version(#[from] vantage_versions::Error),
    #[error(transparent)]
    Java(#[from] vantage_java::Error),
    #[error(transparent)]
    Download(#[from] vantage_downloader::Error),
}

/// Computes the required Java major version for a given Minecraft version string.
#[must_use]
pub fn preflight_java_major(mc_version: &str) -> u8 {
    let era = vantage_versions::classify_era(mc_version);
    vantage_java::required_java_major(era)
}

impl From<Error> for UiError {
    fn from(err: Error) -> Self {
        Self {
            code: "LOADER_PREFLIGHT_ERROR".to_owned(),
            message: vantage_core::redact(&err.to_string()),
            remediation: None,
        }
    }
}
