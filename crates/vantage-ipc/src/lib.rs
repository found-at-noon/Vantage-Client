use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::io::{BufRead, BufReader, Read, Write};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use thiserror::Error;
use vantage_core::Anchor9;

#[derive(Debug, Error)]
pub enum Error {
    #[error("IPC authentication nonce rejected")]
    Unauthorized,
    #[error("IPC transport error: {0}")]
    Io(#[from] std::io::Error),
    #[error("IPC protocol error: {0}")]
    Protocol(String),
}

/// Bumped whenever the Launcher ↔ In-Game wire schema changes.
pub const PROTOCOL_VERSION: u16 = 1;

/// Local endpoint name shared by the launcher and `vantage-hud-core`.
///
/// Resolves to a Windows named pipe or a Unix domain socket in the runtime dir.
#[must_use]
pub fn endpoint_name(nonce: &str) -> String {
    format!("vantage-hud-{nonce}")
}

/// Generates an unpredictable per-launch authentication nonce without pulling
/// in a platform RNG dependency (`RandomState` is seeded from OS randomness).
#[must_use]
pub fn generate_nonce() -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_nanos());
    let mut first = RandomState::new().build_hasher();
    first.write_u128(now);
    first.write_u32(std::process::id());
    let high = first.finish();
    let mut second = RandomState::new().build_hasher();
    second.write_u64(high);
    second.write_u128(now.rotate_left(37));
    format!("{high:016x}{:016x}", second.finish())
}

/// Wire message exchanged between Desktop HUD Studio and `vantage-hud-core`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum HudIpcMessage {
    Hello { nonce: String, protocol: u16 },
    UpdateWidgetAnchor { widget_id: String, anchor: Anchor9 },
    UpdateWidgetOffset { widget_id: String, x: i32, y: i32 },
    SetWidgetEnabled { widget_id: String, enabled: bool },
    SwitchPreset { preset_name: String },
    SetLayout { layout_json: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HudIpcReply {
    pub ok: bool,
    pub accepted_widgets: u32,
    #[serde(default)]
    pub error: Option<String>,
}

/// Sends an authenticated layout replacement to the in-game named pipe (or
/// Unix socket) and waits for the server acknowledgement.
///
/// # Errors
///
/// Returns an I/O or protocol error when the in-game endpoint is unavailable
/// or rejects the handshake/layout.
pub fn send_layout(nonce: &str, layout_json: &str) -> Result<u32, Error> {
    let endpoint = endpoint_name(nonce);
    let mut stream = connect(&endpoint)?;
    let hello = serde_json::to_string(&HudIpcMessage::Hello {
        nonce: nonce.to_owned(),
        protocol: PROTOCOL_VERSION,
    })
    .map_err(|err| Error::Protocol(err.to_string()))?;
    let update = serde_json::to_string(&HudIpcMessage::SetLayout {
        layout_json: layout_json.to_owned(),
    })
    .map_err(|err| Error::Protocol(err.to_string()))?;
    stream.write_all(hello.as_bytes())?;
    stream.write_all(b"\n")?;
    stream.write_all(update.as_bytes())?;
    stream.write_all(b"\n")?;
    stream.flush()?;
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader.read_line(&mut line)?;
    if line.trim().is_empty() {
        return Err(Error::Unauthorized);
    }
    let reply: HudIpcReply =
        serde_json::from_str(line.trim()).map_err(|err| Error::Protocol(err.to_string()))?;
    if !reply.ok {
        return Err(Error::Protocol(
            reply.error.unwrap_or_else(|| "layout rejected".to_owned()),
        ));
    }
    Ok(reply.accepted_widgets)
}

#[cfg(windows)]
fn connect(endpoint: &str) -> Result<Box<dyn ReadWrite>, Error> {
    let path = format!(r"\\.\pipe\{endpoint}");
    let file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(path)?;
    Ok(Box::new(file))
}

#[cfg(unix)]
fn connect(endpoint: &str) -> Result<Box<dyn ReadWrite>, Error> {
    let path = std::env::temp_dir().join(endpoint);
    let stream = std::os::unix::net::UnixStream::connect(path)?;
    Ok(Box::new(stream))
}

#[cfg(not(any(windows, unix)))]
fn connect(_endpoint: &str) -> Result<Box<dyn ReadWrite>, Error> {
    Err(Error::Protocol(
        "HUD IPC is unsupported on this platform".to_owned(),
    ))
}

trait ReadWrite: Read + Write {}
impl<T: Read + Write> ReadWrite for T {}
