use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::Path;

#[derive(Deserialize)]
struct Manifest {
    targets: ManifestTargets,
}

#[derive(Deserialize)]
struct ManifestTargets {
    esp32: FirmwareEntry,
    esp32s3: FirmwareEntry,
}

#[derive(Deserialize)]
struct FirmwareEntry {
    file: String,
    length: usize,
    sha256: String,
}

fn verify_entry(firmware_dir: &Path, label: &str, entry: &FirmwareEntry) {
    let path = firmware_dir.join(&entry.file);
    println!("cargo:rerun-if-changed={}", path.display());
    let bytes = fs::read(&path).unwrap_or_else(|e| {
        panic!("Missing bundled {label} firmware at {}: {e}", path.display())
    });
    assert_eq!(
        bytes.len(),
        entry.length,
        "Bundled {label} firmware length mismatch: expected {}, got {}",
        entry.length,
        bytes.len()
    );
    let actual_sha256 = hex::encode(Sha256::digest(&bytes));
    assert_eq!(
        actual_sha256, entry.sha256,
        "Bundled {label} firmware SHA-256 mismatch: expected {}, got {actual_sha256}",
        entry.sha256
    );
}

fn main() {
    let firmware_dir = Path::new("../firmware");
    let manifest_path = firmware_dir.join("manifest.json");
    println!("cargo:rerun-if-changed={}", manifest_path.display());
    println!("cargo:rerun-if-changed=../public/art/app.svg");
    println!("cargo:rerun-if-changed=icons/icon.ico");
    println!("cargo:rerun-if-changed=icons/128x128.png");

    let manifest_text = fs::read_to_string(&manifest_path).unwrap_or_else(|e| {
        panic!(
            "Missing firmware manifest at {}: {e}",
            manifest_path.display()
        )
    });
    let manifest: Manifest = serde_json::from_str(&manifest_text).unwrap_or_else(|e| {
        panic!("Invalid firmware manifest at {}: {e}", manifest_path.display())
    });

    verify_entry(firmware_dir, "esp32", &manifest.targets.esp32);
    verify_entry(firmware_dir, "esp32s3", &manifest.targets.esp32s3);

    tauri_build::build();
}
