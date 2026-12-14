use thiserror::Error;
use vantage_core::UiError;

#[derive(Debug, Error)]
pub enum Error {
    #[error("failed to read crash report: {0}")]
    Io(#[from] std::io::Error),
}

impl From<Error> for UiError {
    fn from(err: Error) -> Self {
        Self {
            code: "DIAGNOSTICS_ERROR".to_owned(),
            message: vantage_core::redact(&err.to_string()),
            remediation: None,
        }
    }
}

/// Severity of a recognised failure signature.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Warning,
    Error,
    Fatal,
}

impl Severity {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Warning => "warning",
            Self::Error => "error",
            Self::Fatal => "fatal",
        }
    }
}

/// A structured, plain-English Crash Doctor signature.
#[derive(Debug, Clone, Copy)]
pub struct CrashSignature {
    pub id: &'static str,
    pub title: &'static str,
    /// Lower-case needles matched against the redacted log stream.
    pub needles: &'static [&'static str],
    pub severity: Severity,
    pub root_cause: &'static str,
    pub fix_label: &'static str,
    pub fix_detail: &'static str,
}

/// The shipped Crash Doctor ruleset. Adding a signature here automatically
/// surfaces it in the launcher Console and in-game Crash Doctor card.
#[must_use]
pub const fn common_signatures() -> &'static [CrashSignature] {
    &[
        CrashSignature {
            id: "oom-heap",
            title: "Java heap exhausted",
            needles: &["java.lang.outofmemoryerror", "java heap space"],
            severity: Severity::Fatal,
            root_cause: "The game ran out of allocated memory. This is the #1 cause of crashes on modded 1.12.2 and 1.19+ packs.",
            fix_label: "Raise allocated RAM to 6 GB",
            fix_detail: "Settings → Java & Memory → RAM. Keep at least 2 GB free for the OS.",
        },
        CrashSignature {
            id: "class-version",
            title: "Wrong Java version",
            needles: &[
                "unsupportedclassversionerror",
                "has been compiled by a more recent version of the java runtime",
            ],
            severity: Severity::Fatal,
            root_cause: "The selected JRE is older than the Minecraft version requires (for example Java 8 launching 1.21).",
            fix_label: "Switch to the auto-provisioned Temurin JRE",
            fix_detail: "Vantage isolates Java 8, 17 and 21 per era. Preflight will pin the correct one.",
        },
        CrashSignature {
            id: "missing-dependency",
            title: "Missing mod dependency",
            needles: &[
                "missingdependencyexception",
                "requires",
                "mod resolution encountered an incompatible mod set",
            ],
            severity: Severity::Error,
            root_cause: "A mod needs another mod (or a newer version of it) that is not installed.",
            fix_label: "Install the missing dependency",
            fix_detail: "Crash Doctor reads the exact dependency coordinates and offers a one-click Modrinth install.",
        },
        CrashSignature {
            id: "mixin-conflict",
            title: "Mixin conflict",
            needles: &[
                "mixinapplyerror",
                "mixin apply failed",
                "org.spongepowered.asm.mixin",
            ],
            severity: Severity::Error,
            root_cause: "Two mods patch the same game class. Usually an OptiFine + Sodium/Iris mix, or two performance mods.",
            fix_label: "Disable the conflicting mod",
            fix_detail: "Vantage highlights the two mods named in the stack trace and can disable either one instantly.",
        },
        CrashSignature {
            id: "opengl-unsupported",
            title: "OpenGL not accelerated",
            needles: &[
                "pixel format not accelerated",
                "failed to create window",
                "glfw error 65542",
            ],
            severity: Severity::Fatal,
            root_cause: "The GPU driver did not provide a hardware OpenGL context. Common on fresh Windows installs using the Microsoft Basic Display Adapter.",
            fix_label: "Open GPU driver guidance",
            fix_detail: "Install the vendor driver (NVIDIA/AMD/Intel) — not the Windows generic one — then relaunch.",
        },
        CrashSignature {
            id: "outdated-loader",
            title: "Loader / game mismatch",
            needles: &[
                "incompatible mod set",
                "requires minecraft version",
                "loader version",
            ],
            severity: Severity::Error,
            root_cause: "The mod loader build does not support this Minecraft version.",
            fix_label: "Update the loader",
            fix_detail: "Preflight upgrades Fabric/NeoForge to the newest build that supports the selected game version.",
        },
    ]
}

/// Finds the first signature whose needles appear in `log`.
#[must_use]
pub fn detect(log: &str) -> Option<&'static CrashSignature> {
    let haystack = log.to_ascii_lowercase();
    common_signatures()
        .iter()
        .find(|sig| sig.needles.iter().any(|needle| haystack.contains(needle)))
}
