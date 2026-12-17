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

/// What Crash Doctor can actually do about a signature.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FixKind {
    /// Raise the profile's allocated Java heap.
    RaiseRam,
    /// Move a user-chosen mod to `mods-disabled`.
    DisableMod,
    /// Download missing required dependencies from Modrinth.
    ResolveDeps,
    /// Switch a Vulkan-capable profile to the Vulkan renderer.
    UseVulkan,
    /// No safe automatic mutation exists; show guidance only.
    Guidance,
}

impl FixKind {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::RaiseRam => "raise_ram",
            Self::DisableMod => "disable_mod",
            Self::ResolveDeps => "resolve_deps",
            Self::UseVulkan => "use_vulkan",
            Self::Guidance => "guidance",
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
    pub fix_kind: FixKind,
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
            fix_kind: FixKind::RaiseRam,
            fix_label: "Raise allocated RAM",
            fix_detail: "Vantage raises this profile's heap and saves a Time-Machine snapshot first. Keep at least 2 GB free for the OS.",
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
            fix_kind: FixKind::Guidance,
            fix_label: "Verify the provisioned Java runtime",
            fix_detail: "Vantage already pins Temurin per era. Settings → Java & Memory can re-verify the runtime; if this repeats, reinstall the detected JRE.",
        },
        CrashSignature {
            id: "missing-dependency",
            title: "Missing mod dependency",
            needles: &[
                "missingdependencyexception",
                "modresolutionexception",
                "missing or unsupported mandatory dependencies",
                "mod loading has failed",
                "requires",
                "mod resolution encountered an incompatible mod set",
            ],
            severity: Severity::Error,
            root_cause: "A mod needs another mod (or a newer compatible version) that is missing from the instance.",
            fix_kind: FixKind::ResolveDeps,
            fix_label: "Resolve missing mods",
            fix_detail: "Vantage saves a Time-Machine snapshot, then downloads missing required dependencies from Modrinth for this Minecraft version and loader, verifies their SHA-1 hashes, and replaces incompatible user-installed dependency jars (moving the old jar to mods-disabled). Managed preset jars are never replaced.",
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
            fix_kind: FixKind::DisableMod,
            fix_label: "Disable a mod",
            fix_detail: "Pick the mod named in the stack trace. Vantage moves it to mods-disabled and saves a Time-Machine snapshot first; re-enable it by moving the file back.",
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
            fix_kind: FixKind::UseVulkan,
            fix_label: "Try Vulkan renderer",
            fix_detail: "Vantage saves a Time-Machine snapshot and switches this profile to Vulkan. VulkanMod downloads on the next launch for Fabric/Quilt 1.18.2+ profiles when a Vulkan loader exists; if Vulkan is unavailable, install the vendor GPU driver (NVIDIA/AMD/Intel) instead.",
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
            fix_kind: FixKind::Guidance,
            fix_label: "Check the loader build",
            fix_detail: "Vantage resolves the newest loader build that supports the selected game version on the next launch. If this repeats, update or remove the mod that pins an older loader.",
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_signature_declares_a_repair_kind() {
        for sig in common_signatures() {
            assert!(
                matches!(
                    sig.fix_kind,
                    FixKind::RaiseRam
                        | FixKind::DisableMod
                        | FixKind::ResolveDeps
                        | FixKind::UseVulkan
                        | FixKind::Guidance
                ),
                "{} has no fix kind",
                sig.id
            );
        }
    }

    #[test]
    fn repairs_only_apply_where_they_are_safe() {
        let oom = detect("java.lang.OutOfMemoryError: Java heap space");
        assert_eq!(oom.map(|sig| sig.fix_kind), Some(FixKind::RaiseRam));
        let mixin = detect("MixinApplyError: mixin apply failed");
        assert_eq!(mixin.map(|sig| sig.fix_kind), Some(FixKind::DisableMod));
        let missing = detect("MissingDependencyException: cloth-config");
        assert_eq!(missing.map(|sig| sig.fix_kind), Some(FixKind::ResolveDeps));
        let driver = detect("GLFW error 65542: pixel format not accelerated");
        assert_eq!(driver.map(|sig| sig.fix_kind), Some(FixKind::UseVulkan));
        let java = detect("UnsupportedClassVersionError: compiled by a more recent version");
        assert_eq!(java.map(|sig| sig.fix_kind), Some(FixKind::Guidance));
    }
}
