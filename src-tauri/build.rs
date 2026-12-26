use sha2::{Digest, Sha256};
use std::fs;
use std::path::Path;

const EXPECTED_FIRMWARE_LEN: usize = 648_768;
const EXPECTED_FIRMWARE_SHA256: &str =
    "d8b2e49b221bb363ef1d72908582ce48690e3b9538500aeb77f470b433b66039";

fn main() {
    let firmware_path = Path::new("../firmware/PRO-UART0.bin");
    println!("cargo:rerun-if-changed={}", firmware_path.display());
    println!("cargo:rerun-if-changed=../public/art/app.svg");

    let bytes = fs::read(firmware_path).unwrap_or_else(|e| {
        panic!(
            "Missing bundled firmware at {}: {e}",
            firmware_path.display()
        )
    });
    assert_eq!(
        bytes.len(),
        EXPECTED_FIRMWARE_LEN,
        "Bundled firmware length mismatch: expected {EXPECTED_FIRMWARE_LEN}, got {}",
        bytes.len()
    );
    let actual_sha256 = hex::encode(Sha256::digest(&bytes));
    assert_eq!(
        actual_sha256, EXPECTED_FIRMWARE_SHA256,
        "Bundled firmware SHA-256 mismatch: expected {EXPECTED_FIRMWARE_SHA256}, got {actual_sha256}"
    );

    tauri_build::build();
}
