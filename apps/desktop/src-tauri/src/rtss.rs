//! Pre-`WebView2` guard for `RivaTuner Statistics Server` (RTSS).
//!
//! Known RTSS versions inject `RTSSHooks64.dll` into `msedgewebview2.exe` and
//! crash the `WebView2` browser process on startup, leaving Vantage's window
//! black. Detect that conflict before Tauri creates the window and offer to add
//! the `WebView2` exclusion RTSS already ships for browsers such as Edge.

#[cfg(not(windows))]
pub fn guard_before_webview() -> bool {
    true
}

#[cfg(windows)]
pub fn guard_before_webview() -> bool {
    imp::guard_before_webview()
}

#[cfg(windows)]
mod imp {
    use std::path::{Path, PathBuf};
    use std::process::Command;

    use rfd::{MessageButtons, MessageDialog, MessageDialogResult, MessageLevel};

    const RTSS_EXE: &str = "RTSS.exe";
    const RTSS_HOOKS_LOADER: &str = "RTSSHooksLoader64.exe";
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const REGISTRY_KEYS: [&str; 2] = [
        r"HKLM\SOFTWARE\WOW6432Node\Unwinder\RTSS",
        r"HKLM\SOFTWARE\Unwinder\RTSS",
    ];
    const WEBVIEW2_PROFILE: &str = "msedgewebview2.exe.cfg";

    pub(super) fn guard_before_webview() -> bool {
        if !rtss_running() {
            return true;
        }
        let Some(install_dir) = find_rtss_dir() else {
            return show_unlocatable_warning();
        };
        if exclusion_installed(&install_dir) {
            return true;
        }

        let choice = MessageDialog::new()
            .set_level(MessageLevel::Warning)
            .set_title("Vantage Client — RTSS conflict")
            .set_description(
                "RivaTuner Statistics Server (RTSS) is running. Its hook can crash \
                 Vantage's WebView2 window and leave the launcher black.\n\n\
                 Yes — add an RTSS exclusion for WebView2 (Windows will ask for \
                 administrator permission) and continue. Your in-game FPS overlay \
                 still works.\n\
                 No — continue anyway (the window may stay black).\n\
                 Cancel — exit so you can close RTSS manually.",
            )
            .set_buttons(MessageButtons::YesNoCancel)
            .show();

        match choice {
            MessageDialogResult::Yes => {
                if add_exclusion(&install_dir) && exclusion_installed(&install_dir) {
                    true
                } else {
                    show_fix_failed();
                    false
                }
            }
            MessageDialogResult::No => true,
            _ => false,
        }
    }

    fn show_unlocatable_warning() -> bool {
        MessageDialog::new()
            .set_level(MessageLevel::Warning)
            .set_title("Vantage Client — RTSS conflict")
            .set_description(
                "RivaTuner Statistics Server (RTSS) is running, but Vantage could not \
                 locate its installation folder to add the WebView2 exclusion.\n\n\
                 Close RTSS and reopen Vantage, or click OK to continue anyway.",
            )
            .set_buttons(MessageButtons::OkCancel)
            .show()
            == MessageDialogResult::Ok
    }

    fn show_fix_failed() {
        let _ = MessageDialog::new()
            .set_level(MessageLevel::Error)
            .set_title("Vantage Client — RTSS exclusion failed")
            .set_description(
                "Vantage could not update RTSS settings (administrator permission may \
                 have been denied).\n\nClose RTSS and reopen Vantage, or run Vantage as \
                 administrator once.",
            )
            .set_buttons(MessageButtons::Ok)
            .show();
    }

    fn hidden_command(program: &str) -> Command {
        use std::os::windows::process::CommandExt;

        let mut command = Command::new(program);
        command.creation_flags(CREATE_NO_WINDOW);
        command
    }

    fn rtss_running() -> bool {
        let Ok(output) = hidden_command("tasklist.exe")
            .args(["/FO", "CSV", "/NH"])
            .output()
        else {
            return false;
        };
        if !output.status.success() {
            return false;
        }
        let listing = String::from_utf8_lossy(&output.stdout);
        process_list_contains_rtss(&listing)
    }

    fn process_list_contains_rtss(listing: &str) -> bool {
        listing.lines().any(|line| {
            let image = line
                .split(',')
                .next()
                .unwrap_or_default()
                .trim()
                .trim_matches('"');
            image.eq_ignore_ascii_case(RTSS_EXE) || image.eq_ignore_ascii_case(RTSS_HOOKS_LOADER)
        })
    }

    fn find_rtss_dir() -> Option<PathBuf> {
        for key in REGISTRY_KEYS {
            let Ok(output) = hidden_command("reg.exe")
                .args(["query", key, "/v", "InstallDir"])
                .output()
            else {
                continue;
            };
            if !output.status.success() {
                continue;
            }
            let text = String::from_utf8_lossy(&output.stdout);
            if let Some(dir) = parse_reg_install_dir(&text) {
                let path = PathBuf::from(dir);
                if path.is_dir() {
                    return Some(path);
                }
            }
        }

        let mut candidates = Vec::new();
        for var in ["ProgramFiles(x86)", "ProgramFiles", "ProgramW6432"] {
            if let Some(root) = std::env::var_os(var) {
                candidates.push(PathBuf::from(root).join("RivaTuner Statistics Server"));
            }
        }
        candidates.push(PathBuf::from(
            r"C:\Program Files (x86)\RivaTuner Statistics Server",
        ));
        candidates
            .into_iter()
            .find(|dir| dir.join(RTSS_EXE).is_file() || dir.join("Profiles").is_dir())
    }

    fn parse_reg_install_dir(output: &str) -> Option<String> {
        for line in output.lines() {
            let mut parts = line.split_whitespace();
            let Some(name) = parts.next() else {
                continue;
            };
            if !name.eq_ignore_ascii_case("InstallDir") {
                continue;
            }
            let Some(kind) = parts.next() else {
                continue;
            };
            if !kind.eq_ignore_ascii_case("REG_SZ") && !kind.eq_ignore_ascii_case("REG_EXPAND_SZ") {
                continue;
            }
            let path = parts.collect::<Vec<_>>().join(" ");
            if !path.is_empty() {
                return Some(path);
            }
        }
        None
    }

    fn exclusion_installed(install_dir: &Path) -> bool {
        let profile = install_dir.join("Profiles").join(WEBVIEW2_PROFILE);
        std::fs::read_to_string(profile).is_ok_and(|contents| profile_disables_hooking(&contents))
    }

    fn profile_disables_hooking(contents: &str) -> bool {
        contents.lines().any(|line| {
            let Some((key, value)) = line.split_once('=') else {
                return false;
            };
            key.trim().eq_ignore_ascii_case("EnableHooking")
                && value.split(';').next().unwrap_or_default().trim() == "0"
        })
    }

    fn add_exclusion(install_dir: &Path) -> bool {
        let script = build_elevated_script(install_dir);
        let script_path =
            std::env::temp_dir().join(format!("vantage-rtss-exclusion-{}.ps1", std::process::id()));
        if std::fs::write(&script_path, script).is_err() {
            return false;
        }
        let Some(script_path_str) = script_path.to_str() else {
            let _ = std::fs::remove_file(&script_path);
            return false;
        };

        let escaped_path = escape_power_shell_literal(script_path_str);
        let wrapper = format!(
            "$ErrorActionPreference = 'Stop'; try {{ $p = Start-Process -FilePath \
             'powershell.exe' -Verb RunAs -PassThru -ArgumentList \
             @('-NoProfile','-ExecutionPolicy','Bypass','-WindowStyle','Hidden','-File','{escaped_path}'); \
             $p.WaitForExit(); exit $p.ExitCode }} catch {{ exit 1 }}"
        );
        let status = hidden_command("powershell.exe")
            .args([
                "-NoProfile",
                "-ExecutionPolicy",
                "Bypass",
                "-WindowStyle",
                "Hidden",
                "-Command",
                &wrapper,
            ])
            .status();
        let _ = std::fs::remove_file(&script_path);
        status.is_ok_and(|status| status.success())
    }

    fn build_elevated_script(install_dir: &Path) -> String {
        let root = escape_power_shell_literal(&install_dir.to_string_lossy());
        format!(
            r#"$ErrorActionPreference = 'Stop'
$root = '{root}'
$templateDir = Join-Path $root 'ProfileTemplates'
$profileDir = Join-Path $root 'Profiles'
New-Item -ItemType Directory -Force -Path $templateDir | Out-Null
New-Item -ItemType Directory -Force -Path $profileDir | Out-Null
$content = "[Hooking]`r`nEnableHooking = 0`r`n"
[System.IO.File]::WriteAllText((Join-Path $templateDir 'msedgewebview2.exe.cfg'), $content, [System.Text.Encoding]::ASCII)
[System.IO.File]::WriteAllText((Join-Path $profileDir 'msedgewebview2.exe.cfg'), $content, [System.Text.Encoding]::ASCII)
$legacy = Join-Path $profileDir 'msedgewebview2.exe'
if (Test-Path -LiteralPath $legacy) {{ Remove-Item -LiteralPath $legacy -Force }}
"#
        )
    }

    fn escape_power_shell_literal(value: &str) -> String {
        value.replace('\'', "''")
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn detects_rtss_processes_from_tasklist_csv() {
            let listing = "\"rtss.exe\",\"23988\",\"Console\",\"1\",\"12,000 K\"\r\n\
                           \"RTSSHooksLoader64.exe\",\"2816\",\"Console\",\"1\",\"4,000 K\"\r\n";
            assert!(process_list_contains_rtss(listing));
            assert!(process_list_contains_rtss(
                "\"rtsshooksloader64.exe\",\"2816\",\"Console\",\"1\",\"4,000 K\""
            ));
            assert!(!process_list_contains_rtss(
                "\"minecraft.exe\",\"1234\",\"Console\",\"1\",\"1,000,000 K\""
            ));
            assert!(!process_list_contains_rtss(
                "\"rtss-data.exe\",\"1234\",\"Console\",\"1\",\"1,000 K\""
            ));
        }

        #[test]
        fn parses_rtss_install_dir_from_reg_output() {
            let output = "\r\nHKEY_LOCAL_MACHINE\\SOFTWARE\\WOW6432Node\\Unwinder\\RTSS\r\n    \
                          InstallDir    REG_SZ    C:\\Program Files (x86)\\RivaTuner Statistics Server\r\n";
            assert_eq!(
                parse_reg_install_dir(output).as_deref(),
                Some(r"C:\Program Files (x86)\RivaTuner Statistics Server")
            );
            assert_eq!(parse_reg_install_dir(""), None);
        }

        #[test]
        fn recognises_disabled_hooking_in_rtss_profiles() {
            assert!(profile_disables_hooking("[Hooking]\r\nEnableHooking=0\r\n"));
            assert!(profile_disables_hooking(
                "[Hooking]\nEnableHooking\t\t= 0\n"
            ));
            assert!(!profile_disables_hooking("[Hooking]\nEnableHooking = 1\n"));
            assert!(!profile_disables_hooking("[OSD]\nEnableOSD = 0\n"));
        }

        #[test]
        fn quotes_paths_for_the_elevated_powershell_script() {
            let script = build_elevated_script(Path::new(r"C:\RTSS's Folder"));
            assert!(script.contains(r"$root = 'C:\RTSS''s Folder'"));
            assert!(script.contains("msedgewebview2.exe.cfg"));
            assert!(script.contains("Profiles"));
        }
    }
}
