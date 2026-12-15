//! Registers Vantage's managed Java executable for the Windows high-performance GPU.
//!
//! Modern laptops with hybrid graphics default `java.exe` to the integrated GPU.
//! Writing `GpuPreference=2;` under the per-user DirectX `UserGpuPreferences`
//! key asks Windows to run that exact Java runtime on the discrete GPU. The
//! existing value is merged so unrelated Windows graphics settings survive.

pub fn ensure_high_performance(java: &std::path::Path) {
    #[cfg(windows)]
    imp::ensure_high_performance(java);
    #[cfg(not(windows))]
    let _ = java;
}

/// Extracts the `REG_SZ` value for `value_name` from `reg query` output.
pub(crate) fn parse_reg_value(output: &str, value_name: &str) -> Option<String> {
    for line in output.lines() {
        let line = line.trim_end_matches('\r');
        let Some((before, after)) = line.split_once("REG_SZ") else {
            continue;
        };
        if before.trim().eq_ignore_ascii_case(value_name.trim()) {
            return Some(after.trim().to_owned());
        }
    }
    None
}

/// True when a `DirectX\UserGpuPreferences` value already selects GPU 2.
pub(crate) fn has_high_performance(existing: &str) -> bool {
    existing
        .split(';')
        .any(|part| part.trim().eq_ignore_ascii_case("GpuPreference=2"))
}

/// Merges `GpuPreference=2;` into an existing multi-value preference string.
pub(crate) fn with_high_performance(existing: Option<&str>) -> String {
    let mut parts: Vec<&str> = existing
        .unwrap_or_default()
        .split(';')
        .map(str::trim)
        .filter(|part| !part.is_empty() && !part.to_ascii_lowercase().starts_with("gpupreference="))
        .collect();
    parts.push("GpuPreference=2");
    format!("{};", parts.join(";"))
}

#[cfg(windows)]
mod imp {
    use std::os::windows::process::CommandExt;
    use std::path::{Path, PathBuf};
    use std::process::Command;

    const KEY: &str = r"HKCU\Software\Microsoft\DirectX\UserGpuPreferences";
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    pub(super) fn ensure_high_performance(java: &Path) {
        let display = normalize_exe_path(java);
        if !Path::new(&display).is_file() {
            return;
        }
        let existing = hidden("reg.exe")
            .args(["query", KEY, "/v", &display])
            .output()
            .ok()
            .filter(|output| output.status.success())
            .and_then(|output| {
                let text = String::from_utf8_lossy(&output.stdout);
                super::parse_reg_value(&text, &display)
            });
        if existing.as_deref().is_some_and(super::has_high_performance) {
            return;
        }
        let value = super::with_high_performance(existing.as_deref());
        let _ = hidden("reg.exe")
            .args([
                "add", KEY, "/v", &display, "/t", "REG_SZ", "/d", &value, "/f",
            ])
            .output();
    }

    fn normalize_exe_path(java: &Path) -> String {
        let path: PathBuf = if java.is_absolute() {
            java.to_path_buf()
        } else {
            std::path::absolute(java).unwrap_or_else(|_| java.to_path_buf())
        };
        let text = path.to_string_lossy();
        if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
            format!(r"\\{rest}")
        } else if let Some(rest) = text.strip_prefix(r"\\?\") {
            rest.to_owned()
        } else {
            text.into_owned()
        }
    }

    fn hidden(program: &str) -> Command {
        let mut command = Command::new(program);
        command.creation_flags(CREATE_NO_WINDOW);
        command
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merges_without_dropping_other_preferences() {
        assert_eq!(with_high_performance(None), "GpuPreference=2;");
        assert_eq!(
            with_high_performance(Some("AutoHDREnable=1;GpuPreference=1;")),
            "AutoHDREnable=1;GpuPreference=2;"
        );
        assert!(has_high_performance("GpuPreference=2;"));
        assert!(!has_high_performance("AutoHDREnable=1;"));
    }

    #[test]
    fn parses_reg_query_line() {
        let output = "\r\nHKEY_CURRENT_USER\\Software\\Microsoft\\DirectX\\UserGpuPreferences\r\n    C:\\Users\\me\\java\\bin\\java.exe    REG_SZ    AutoHDREnable=1;GpuPreference=2;\r\n";
        assert_eq!(
            parse_reg_value(output, r"C:\Users\me\java\bin\java.exe").as_deref(),
            Some("AutoHDREnable=1;GpuPreference=2;")
        );
        assert_eq!(parse_reg_value(output, r"C:\other\java.exe"), None);
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "writes and removes a temporary HKCU UserGpuPreferences value"]
    fn registers_temp_exe_in_user_gpu_preferences() {
        use std::process::Command;

        const KEY: &str = r"HKCU\Software\Microsoft\DirectX\UserGpuPreferences";
        let dir = std::env::temp_dir().join(format!(
            "vantage-gpu-pref-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos())
        ));
        std::fs::create_dir_all(&dir).unwrap_or_else(|err| panic!("mkdir: {err}"));
        let exe = dir.join("VantageGpuPrefTest.exe");
        std::fs::write(&exe, b"test").unwrap_or_else(|err| panic!("write: {err}"));
        ensure_high_performance(&exe);
        let display = exe.to_string_lossy().into_owned();
        let output = Command::new("reg.exe")
            .args(["query", KEY, "/v", &display])
            .output()
            .unwrap_or_else(|err| panic!("reg query: {err}"));
        let text = String::from_utf8_lossy(&output.stdout);
        assert_eq!(
            parse_reg_value(&text, &display).as_deref(),
            Some("GpuPreference=2;")
        );
        let _ = Command::new("reg.exe")
            .args(["delete", KEY, "/v", &display, "/f"])
            .output();
        let _ = std::fs::remove_dir_all(&dir);
    }
}
