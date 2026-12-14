use std::fs;
use std::path::Path;
use std::process;

use sha2::{Digest, Sha256};

fn main() {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let tokens_json = manifest_dir.join("../../shared/design-tokens/design-tokens.json");
    let generated_rs = manifest_dir.join("src/tokens.generated.rs");

    println!("cargo:rerun-if-changed={}", tokens_json.display());
    println!("cargo:rerun-if-changed={}", generated_rs.display());

    let Ok(raw_json) = fs::read_to_string(&tokens_json) else {
        eprintln!(
            "vantage-hud-core: missing {} — verify repository layout.",
            tokens_json.display()
        );
        process::exit(1);
    };

    let normalized = raw_json.replace("\r\n", "\n");
    let mut hasher = Sha256::new();
    hasher.update(normalized.as_bytes());
    let expected_header = format!("// @generated sha256:{}", hex::encode(hasher.finalize()));

    let Ok(generated) = fs::read_to_string(&generated_rs) else {
        eprintln!(
            "vantage-hud-core: missing {} — run 'cargo xtask tokens' before building.",
            generated_rs.display()
        );
        process::exit(1);
    };

    let actual_header = generated.lines().next().unwrap_or_default().trim();
    if actual_header != expected_header {
        eprintln!(
            "vantage-hud-core: {} is stale (expected '{expected_header}', found '{actual_header}') — run 'cargo xtask tokens'.",
            generated_rs.display()
        );
        process::exit(1);
    }
}
