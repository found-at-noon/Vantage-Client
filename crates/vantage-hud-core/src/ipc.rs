//! Authenticated local transport for live HUD Studio → in-game layout sync.
//! Uses a Windows named pipe (or Unix domain socket) bound to a per-launch
//! nonce; every connection must start with a matching `Hello` message.

use std::io::{Read, Write};

use vantage_ipc::{HudIpcMessage, HudIpcReply, PROTOCOL_VERSION};

use crate::apply_layout_bytes;

pub fn start(nonce: String) {
    #[cfg(windows)]
    windows::start(nonce);
    #[cfg(unix)]
    unix::start(nonce);
    #[cfg(not(any(windows, unix)))]
    let _ = nonce;
}

fn handle_connection<T: Read + Write>(stream: &mut T, expected_nonce: &str) {
    let mut authenticated = false;
    while let Ok(Some(line)) = read_line(stream) {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Ok(message) = serde_json::from_str::<HudIpcMessage>(trimmed) else {
            break;
        };
        if !authenticated {
            match message {
                HudIpcMessage::Hello { nonce, protocol } => {
                    if nonce == expected_nonce && protocol == PROTOCOL_VERSION {
                        authenticated = true;
                        continue;
                    }
                    break;
                }
                _ => break,
            }
        }
        match message {
            HudIpcMessage::SetLayout { layout_json } => {
                let accepted = if let Ok(mut state) = crate::HUD.lock() {
                    apply_layout_bytes(&mut state, layout_json.as_bytes())
                        .map_or(0, |count| u32::try_from(count).unwrap_or(u32::MAX))
                } else {
                    0
                };
                let ok = accepted > 0;
                let reply = HudIpcReply {
                    ok,
                    accepted_widgets: accepted,
                    error: (!ok).then(|| "invalid HUD layout".to_owned()),
                };
                let Ok(mut encoded) = serde_json::to_string(&reply) else {
                    break;
                };
                encoded.push('\n');
                if stream.write_all(encoded.as_bytes()).is_err() || stream.flush().is_err() {
                    break;
                }
                if !ok {
                    break;
                }
            }
            _ => break,
        }
    }
}

fn read_line<T: Read>(stream: &mut T) -> std::io::Result<Option<String>> {
    let mut buffer = Vec::new();
    loop {
        let mut byte = [0_u8; 1];
        match stream.read(&mut byte) {
            Ok(0) => {
                if buffer.is_empty() {
                    return Ok(None);
                }
                return Ok(Some(String::from_utf8_lossy(&buffer).into_owned()));
            }
            Ok(_) => {
                if byte[0] == b'\n' {
                    let line = String::from_utf8_lossy(&buffer)
                        .trim_end_matches('\r')
                        .to_owned();
                    return Ok(Some(line));
                }
                if buffer.len() >= 1_048_576 {
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::InvalidData,
                        "HUD IPC line too long",
                    ));
                }
                buffer.push(byte[0]);
            }
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => {}
            Err(error) => return Err(error),
        }
    }
}

#[cfg(windows)]
mod windows {
    use std::ffi::c_void;
    use std::fs::File;
    use std::os::windows::io::{FromRawHandle, RawHandle};
    use std::ptr;
    use std::thread;
    use std::time::Duration;

    use vantage_ipc::endpoint_name;

    use super::handle_connection;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateNamedPipeW(
            name: *const u16,
            open_mode: u32,
            pipe_mode: u32,
            max_instances: u32,
            out_buffer_size: u32,
            in_buffer_size: u32,
            default_timeout: u32,
            security_attributes: *mut c_void,
        ) -> *mut c_void;
        fn ConnectNamedPipe(handle: *mut c_void, overlapped: *mut c_void) -> i32;
        fn GetLastError() -> u32;
    }

    const PIPE_ACCESS_DUPLEX: u32 = 0x0000_0003;
    const PIPE_TYPE_BYTE: u32 = 0x0000_0000;
    const PIPE_READMODE_BYTE: u32 = 0x0000_0000;
    const PIPE_WAIT: u32 = 0x0000_0000;
    const PIPE_UNLIMITED_INSTANCES: u32 = 255;
    const ERROR_PIPE_CONNECTED: u32 = 535;

    pub fn start(nonce: String) {
        thread::spawn(move || {
            let mut path = format!(r"\\.\pipe\{}", endpoint_name(&nonce))
                .encode_utf16()
                .collect::<Vec<_>>();
            path.push(0);
            loop {
                // SAFETY: path is a valid NUL-terminated UTF-16 string and all
                // other arguments are plain constants/null security attributes.
                let handle = unsafe {
                    CreateNamedPipeW(
                        path.as_ptr(),
                        PIPE_ACCESS_DUPLEX,
                        PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT,
                        PIPE_UNLIMITED_INSTANCES,
                        4096,
                        4096,
                        0,
                        ptr::null_mut(),
                    )
                };
                if handle.is_null() || handle as isize == -1 {
                    thread::sleep(Duration::from_millis(100));
                    continue;
                }
                // SAFETY: handle came from CreateNamedPipeW above.
                let connected = unsafe { ConnectNamedPipe(handle, ptr::null_mut()) } != 0
                    // SAFETY: GetLastError has no arguments.
                    || unsafe { GetLastError() } == ERROR_PIPE_CONNECTED;
                // SAFETY: we own the pipe handle and transfer it to File so it
                // is closed when this iteration ends.
                let mut file = unsafe { File::from_raw_handle(handle as RawHandle) };
                if connected {
                    handle_connection(&mut file, &nonce);
                }
            }
        });
    }
}

#[cfg(unix)]
mod unix {
    use std::os::unix::net::UnixListener;
    use std::thread;

    use vantage_ipc::endpoint_name;

    use super::handle_connection;

    pub fn start(nonce: String) {
        thread::spawn(move || {
            let path = std::env::temp_dir().join(endpoint_name(&nonce));
            let _ = std::fs::remove_file(&path);
            let Ok(listener) = UnixListener::bind(&path) else {
                return;
            };
            for stream in listener.incoming().flatten() {
                let mut stream = stream;
                handle_connection(&mut stream, &nonce);
            }
        });
    }
}
