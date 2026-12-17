#![allow(clippy::missing_errors_doc, clippy::must_use_candidate)]

use std::path::{Path, PathBuf};

use reqwest::Client;
use serde::de::DeserializeOwned;
use sha1::{Digest, Sha1};
use sha2::Sha256;
use thiserror::Error;
use vantage_core::UiError;

/// Content-addressed object cache, relative to the Vantage data directory.
pub const CACHE_DIR: &str = "cache/objects";

const USER_AGENT: &str = "VantageClient/0.1 (https://github.com/found-at-noon/vantage-client)";
const ATTEMPTS: usize = 3;

#[derive(Debug, Error)]
pub enum Error {
    #[error("checksum mismatch for artifact {artifact} (expected {expected}, got {actual})")]
    ChecksumMismatch {
        artifact: String,
        expected: String,
        actual: String,
    },
    #[error("HTTP failure for {url}: {source}")]
    Http {
        url: String,
        #[source]
        source: reqwest::Error,
    },
    #[error("download I/O failure for {path}: {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("unexpected HTTP status {status} for {url}")]
    Status { url: String, status: u16 },
}

impl From<Error> for UiError {
    fn from(err: Error) -> Self {
        Self {
            code: "DOWNLOAD_ERROR".to_owned(),
            message: vantage_core::redact(&err.to_string()),
            remediation: Some("Check your connection and retry the download.".to_owned()),
        }
    }
}

#[derive(Clone)]
pub struct Downloader {
    client: Client,
    objects: PathBuf,
}

impl Downloader {
    /// `objects` is the content cache directory; creates it on first use.
    pub fn new(objects: PathBuf) -> Result<Self, Error> {
        let client = Client::builder()
            .user_agent(USER_AGENT)
            .build()
            .map_err(|source| Error::Http {
                url: "client-bootstrap".to_owned(),
                source,
            })?;
        Ok(Self { client, objects })
    }

    pub async fn json<T: DeserializeOwned>(&self, url: &str) -> Result<T, Error> {
        let bytes = self.bytes(url).await?;
        serde_json::from_slice(&bytes).map_err(|_| Error::Status {
            url: url.to_owned(),
            status: 0,
        })
    }

    pub async fn bytes(&self, url: &str) -> Result<Vec<u8>, Error> {
        let mut last: Option<Error> = None;
        for _ in 0..ATTEMPTS {
            match self.client.get(url).send().await {
                Ok(response) => {
                    let status = response.status();
                    if !status.is_success() {
                        last = Some(Error::Status {
                            url: url.to_owned(),
                            status: status.as_u16(),
                        });
                        continue;
                    }
                    return response
                        .bytes()
                        .await
                        .map(|b| b.to_vec())
                        .map_err(|source| Error::Http {
                            url: url.to_owned(),
                            source,
                        });
                }
                Err(source) => {
                    last = Some(Error::Http {
                        url: url.to_owned(),
                        source,
                    });
                }
            }
        }
        Err(last.unwrap_or_else(|| Error::Status {
            url: url.to_owned(),
            status: 0,
        }))
    }

    /// Downloads `url` to `dest`, verifying its SHA-1. Existing files are reused
    /// only after re-verifying their checksum.
    pub async fn fetch_sha1(&self, url: &str, sha1: &str, dest: &Path) -> Result<u64, Error> {
        if let Some(len) = verified_existing(dest, || file_sha1_hex(dest), sha1) {
            return Ok(len);
        }
        let bytes = self.bytes(url).await?;
        let actual = sha1_hex(&bytes);
        if !actual.eq_ignore_ascii_case(sha1) {
            return Err(Error::ChecksumMismatch {
                artifact: dest.display().to_string(),
                expected: sha1.to_owned(),
                actual,
            });
        }
        write_file(dest, &bytes)?;
        Ok(u64::try_from(bytes.len()).unwrap_or(u64::MAX))
    }

    /// Downloads `url` to `dest`, verifying its SHA-256 (Adoptium packages).
    /// Existing files are reused only after re-verifying their checksum.
    pub async fn fetch_sha256(&self, url: &str, sha256: &str, dest: &Path) -> Result<u64, Error> {
        if let Some(len) = verified_existing(dest, || file_sha256_hex(dest), sha256) {
            return Ok(len);
        }
        let bytes = self.bytes(url).await?;
        let mut hasher = Sha256::new();
        hasher.update(&bytes);
        let actual = hex::encode(hasher.finalize());
        if !actual.eq_ignore_ascii_case(sha256) {
            return Err(Error::ChecksumMismatch {
                artifact: dest.display().to_string(),
                expected: sha256.to_owned(),
                actual,
            });
        }
        write_file(dest, &bytes)?;
        Ok(u64::try_from(bytes.len()).unwrap_or(u64::MAX))
    }

    /// Copies a verified artifact into the object cache and returns its path.
    pub fn cache_path(&self, sha1: &str) -> PathBuf {
        let shard = sha1.get(0..2).unwrap_or("00");
        self.objects.join(shard).join(sha1)
    }
}

fn verified_existing(
    dest: &Path,
    hash: impl FnOnce() -> std::io::Result<String>,
    expected: &str,
) -> Option<u64> {
    let meta = std::fs::metadata(dest).ok()?;
    if meta.len() == 0 {
        return None;
    }
    let actual = hash().ok()?;
    actual.eq_ignore_ascii_case(expected).then_some(meta.len())
}

fn file_sha1_hex(path: &Path) -> std::io::Result<String> {
    let mut hasher = Sha1::new();
    hash_file(path, &mut hasher)?;
    Ok(hex::encode(hasher.finalize()))
}

fn file_sha256_hex(path: &Path) -> std::io::Result<String> {
    let mut hasher = Sha256::new();
    hash_file(path, &mut hasher)?;
    Ok(hex::encode(hasher.finalize()))
}

fn hash_file<D: Digest>(path: &Path, hasher: &mut D) -> std::io::Result<()> {
    use std::io::Read as _;
    let mut file = std::fs::File::open(path)?;
    let mut buffer = vec![0_u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(())
}

fn write_file(dest: &Path, bytes: &[u8]) -> Result<(), Error> {
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|source| Error::Io {
            path: parent.display().to_string(),
            source,
        })?;
    }
    let temp = dest.with_file_name(format!(
        "{}.vantage-tmp-{}",
        dest.file_name()
            .map_or_else(|| "artifact".into(), |name| name.to_string_lossy()),
        std::process::id()
    ));
    std::fs::write(&temp, bytes).map_err(|source| Error::Io {
        path: temp.display().to_string(),
        source,
    })?;
    if dest.exists() {
        let _ = std::fs::remove_file(dest);
    }
    std::fs::rename(&temp, dest).map_err(|source| {
        let _ = std::fs::remove_file(&temp);
        Error::Io {
            path: dest.display().to_string(),
            source,
        }
    })
}

#[must_use]
pub fn sha1_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha1::new();
    hasher.update(bytes);
    hex::encode(hasher.finalize())
}

/// Renders a byte count using binary units, e.g. `248.4 MB`.
#[must_use]
pub fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut unit = 0;
    let mut divisor = 1_u64;
    while unit < UNITS.len() - 1 && bytes / divisor >= 1024 {
        divisor = divisor.saturating_mul(1024);
        unit += 1;
    }
    if unit == 0 {
        return format!("{bytes} {}", UNITS[unit]);
    }
    let whole = bytes / divisor;
    let tenths = (bytes % divisor).saturating_mul(10) / divisor;
    format!("{whole}.{tenths} {}", UNITS[unit])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_bytes() {
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(1024), "1.0 KB");
        assert_eq!(format_bytes(1024 * 1024 * 3 / 2), "1.5 MB");
    }

    #[test]
    fn hashes_known_value() {
        assert_eq!(sha1_hex(b"abc"), "a9993e364706816aba3e25717850c26c9cd0d89d");
    }

    #[test]
    fn existing_artifacts_are_reverified_before_reuse() {
        let root =
            std::env::temp_dir().join(format!("vantage-downloader-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::create_dir_all(&root);
        let file = root.join("artifact.bin");
        std::fs::write(&file, b"abc").unwrap_or_else(|err| panic!("write: {err}"));
        let expected = sha1_hex(b"abc");
        assert_eq!(
            verified_existing(&file, || file_sha1_hex(&file), &expected),
            Some(3)
        );
        assert_eq!(
            verified_existing(
                &file,
                || file_sha1_hex(&file),
                "0000000000000000000000000000000000000000"
            ),
            None
        );
        write_file(&file, b"replacement").unwrap_or_else(|err| panic!("write_file: {err}"));
        assert_eq!(std::fs::read(&file).unwrap_or_default(), b"replacement");
        assert!(
            !root
                .join(format!("artifact.bin.vantage-tmp-{}", std::process::id()))
                .exists()
        );
        let _ = std::fs::remove_dir_all(&root);
    }
}
