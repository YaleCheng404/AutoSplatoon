//! Embedded dual-chip Rust firmware verification and auto-detected ESP32/ESP32-S3 flashing via espflash.

use espflash::connection::{Connection, ResetAfterOperation, ResetBeforeOperation};
use espflash::flasher::Flasher;
use espflash::target::{Chip, ProgressCallbacks};
use serde::{Deserialize, Serialize};
use serialport::{DataBits, FlowControl, Parity, SerialPortType, StopBits, UsbPortInfo};
use sha2::{Digest, Sha256};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use thiserror::Error;

const FIRMWARE_MANIFEST_JSON: &str = include_str!("../../../firmware/manifest.json");
const ESP32_FIRMWARE_BYTES: &[u8] = include_bytes!("../../../firmware/autosplatoon-esp32-bt.bin");
const ESP32S3_FIRMWARE_BYTES: &[u8] = include_bytes!("../../../firmware/autosplatoon-esp32s3-ble.bin");
const FLASH_BAUD: u32 = 230_400;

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
    length: usize,
    sha256: String,
}

#[derive(Debug, Clone, Copy)]
pub struct VerifiedFirmwares {
    pub esp32: &'static [u8],
    pub esp32s3: &'static [u8],
}

#[derive(Debug, Error)]
pub enum FlashError {
    #[error("Bundled firmware checksum mismatch")]
    FirmwareChecksum,
    #[error("No serial port selected")]
    NoPort,
    #[error("Flashing canceled")]
    Canceled,
    #[error("Unsupported chip detected ({0}); only ESP32 and ESP32-S3 are supported")]
    UnsupportedChip(String),
    #[error("Serial port error: {0}")]
    Serial(String),
    #[error("Flashing error: {0}")]
    Flash(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FlashProgress {
    pub percent: u8,
    pub log_line: Option<String>,
    pub done: bool,
    pub success: bool,
    pub canceled: bool,
    pub error: Option<String>,
}

fn verify_blob(bytes: &'static [u8], entry: &FirmwareEntry) -> Result<&'static [u8], FlashError> {
    if bytes.len() != entry.length {
        return Err(FlashError::FirmwareChecksum);
    }
    let digest = hex::encode(Sha256::digest(bytes));
    if digest != entry.sha256 {
        return Err(FlashError::FirmwareChecksum);
    }
    Ok(bytes)
}

/// Verify both compile-time embedded merged images against `firmware/manifest.json`.
pub fn verified_firmware() -> Result<VerifiedFirmwares, FlashError> {
    let manifest: Manifest =
        serde_json::from_str(FIRMWARE_MANIFEST_JSON).map_err(|_| FlashError::FirmwareChecksum)?;
    Ok(VerifiedFirmwares {
        esp32: verify_blob(ESP32_FIRMWARE_BYTES, &manifest.targets.esp32)?,
        esp32s3: verify_blob(ESP32S3_FIRMWARE_BYTES, &manifest.targets.esp32s3)?,
    })
}

fn lookup_usb_info(port_name: &str) -> UsbPortInfo {
    serialport::available_ports()
        .ok()
        .and_then(|ports| {
            ports.into_iter().find_map(|p| {
                if p.port_name.eq_ignore_ascii_case(port_name) {
                    if let SerialPortType::UsbPort(info) = p.port_type {
                        return Some(info);
                    }
                }
                None
            })
        })
        .unwrap_or(UsbPortInfo {
            vid: 0,
            pid: 0,
            serial_number: None,
            manufacturer: None,
            product: None,
        })
}

fn emit_log<F: FnMut(FlashProgress)>(on_progress: &mut F, percent: u8, msg: impl Into<String>) {
    on_progress(FlashProgress {
        percent,
        log_line: Some(msg.into()),
        done: false,
        success: false,
        canceled: false,
        error: None,
    });
}

fn connect_flasher<F: FnMut(FlashProgress)>(
    port_name: &str,
    cancel: &AtomicBool,
    on_progress: &mut F,
) -> Result<Flasher, FlashError> {
    let usb_info = lookup_usb_info(port_name);
    let serial = serialport::new(port_name, 115_200)
        .data_bits(DataBits::Eight)
        .parity(Parity::None)
        .stop_bits(StopBits::One)
        .flow_control(FlowControl::None)
        .dtr_on_open(false)
        .timeout(Duration::from_secs(3))
        .open_native()
        .map_err(|e| FlashError::Serial(e.to_string()))?;

    let mut connection = Connection::new(
        serial,
        usb_info.clone(),
        ResetAfterOperation::HardReset,
        ResetBeforeOperation::DefaultReset,
        115_200,
    );

    // Retry auto-reset once on transient connection failures (helps CH340K boards),
    // then try NoReset in case the user is already holding BOOT.
    let mut last_err = None;
    for attempt in 1..=2 {
        if cancel.load(Ordering::SeqCst) {
            return Err(FlashError::Canceled);
        }
        match Flasher::try_connect(connection, true, false, false, None, Some(FLASH_BAUD)) {
            Ok(flasher) => return Ok(flasher),
            Err(boxed) => {
                let (err, returned) = *boxed;
                match err {
                    espflash::Error::ChipMismatch(_, found) => {
                        return Err(FlashError::UnsupportedChip(found));
                    }
                    espflash::Error::Connection(_) if attempt == 1 => {
                        emit_log(on_progress, 1, "Retrying connection...");
                        connection = returned;
                        last_err = Some(err);
                    }
                    espflash::Error::Connection(_) => {
                        let no_reset = Connection::new(
                            returned.into_serial(),
                            usb_info,
                            ResetAfterOperation::HardReset,
                            ResetBeforeOperation::NoReset,
                            115_200,
                        );
                        return Flasher::try_connect(
                            no_reset,
                            true,
                            false,
                            false,
                            None,
                            Some(FLASH_BAUD),
                        )
                        .map_err(|b| match b.0 {
                            espflash::Error::ChipMismatch(_, found) => {
                                FlashError::UnsupportedChip(found)
                            }
                            other => FlashError::Flash(format!(
                                "{other}. Hold the BOOT button while clicking Flash and retry."
                            )),
                        });
                    }
                    other => return Err(FlashError::Flash(other.to_string())),
                }
            }
        }
    }

    Err(FlashError::Flash(
        last_err
            .map(|e| e.to_string())
            .unwrap_or_else(|| "Could not connect to board".into()),
    ))
}

/// Auto-detect classic ESP32 or ESP32-S3 and flash the matching merged image to `0x0` at 230400 baud.
pub fn flash_firmware<F>(
    port_name: &str,
    cancel: Arc<AtomicBool>,
    mut on_progress: F,
) -> Result<(), FlashError>
where
    F: FnMut(FlashProgress),
{
    if port_name.trim().is_empty() {
        return Err(FlashError::NoPort);
    }
    let firmwares = verified_firmware()?;

    emit_log(&mut on_progress, 0, format!("Connecting to {port_name}..."));

    if cancel.load(Ordering::SeqCst) {
        return Err(FlashError::Canceled);
    }

    let mut flasher = connect_flasher(port_name, &cancel, &mut on_progress)?;

    if cancel.load(Ordering::SeqCst) {
        return Err(FlashError::Canceled);
    }

    let chip = flasher.chip();
    let (selected, label) = match chip {
        Chip::Esp32 => (
            firmwares.esp32,
            "ESP32 (Bluetooth Classic, Switch 1 & 2)",
        ),
        Chip::Esp32s3 => (firmwares.esp32s3, "ESP32-S3 (BLE, Switch 2)"),
        other => {
            let _ = flasher.connection().reset_after(true, other);
            return Err(FlashError::UnsupportedChip(other.to_string()));
        }
    };

    emit_log(
        &mut on_progress,
        5,
        format!("Detected {label}. Flashing at {FLASH_BAUD} baud..."),
    );

    let mut progress_cb = CallbackBridge {
        total_chunks: 1,
        last_pct: 5,
        cancel: &cancel,
        emit: &mut on_progress,
    };

    flasher
        .write_bin_to_flash(0x0, selected, &mut progress_cb)
        .map_err(|e| {
            if cancel.load(Ordering::SeqCst) {
                FlashError::Canceled
            } else {
                FlashError::Flash(e.to_string())
            }
        })?;

    if cancel.load(Ordering::SeqCst) {
        return Err(FlashError::Canceled);
    }

    on_progress(FlashProgress {
        percent: 100,
        log_line: Some(format!("Done. Board reset to AutoSplatoon firmware for {label}.")),
        done: true,
        success: true,
        canceled: false,
        error: None,
    });

    Ok(())
}

struct CallbackBridge<'a, F> {
    total_chunks: usize,
    last_pct: u8,
    cancel: &'a AtomicBool,
    emit: &'a mut F,
}

impl<F: FnMut(FlashProgress)> ProgressCallbacks for CallbackBridge<'_, F> {
    fn init(&mut self, addr: u32, total: usize) {
        self.total_chunks = total.max(1);
        emit_log(
            self.emit,
            5,
            format!("Writing {total} blocks at 0x{addr:X}..."),
        );
    }

    fn update(&mut self, current: usize) {
        if self.cancel.load(Ordering::SeqCst) {
            return;
        }
        let raw_pct = 5.0 + (current as f64 / self.total_chunks as f64) * 94.0;
        let pct = raw_pct.round().clamp(5.0, 99.0) as u8;
        if pct > self.last_pct {
            self.last_pct = pct;
            (self.emit)(FlashProgress {
                percent: pct,
                log_line: None,
                done: false,
                success: false,
                canceled: false,
                error: None,
            });
        }
    }

    fn verifying(&mut self) {
        emit_log(self.emit, 99, "Verifying flash...");
    }

    fn finish(&mut self, _skipped: bool) {
        emit_log(self.emit, 99, "Write complete. Resetting board...");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input;
    use crate::serial::{list_serial_ports, SerialController};
    use std::time::Instant;

    #[test]
    fn bundled_firmwares_match_manifest_checksums() {
        let data = verified_firmware().expect("bundled firmwares should verify");
        assert!(!data.esp32.is_empty());
        assert!(!data.esp32s3.is_empty());
    }

    #[test]
    #[ignore = "Requires live ESP32 or ESP32-S3 hardware; set AUTOSPLATOON_TEST_PORT"]
    fn hardware_probe_readonly() {
        let port = std::env::var("AUTOSPLATOON_TEST_PORT").expect("AUTOSPLATOON_TEST_PORT not set");
        let cancel = AtomicBool::new(false);
        let mut flasher = connect_flasher(&port, &cancel, &mut |p| {
            if let Some(line) = p.log_line {
                println!("[probe] {line}");
            }
        })
        .expect("should connect without writing flash");

        let info = flasher.device_info().expect("device_info should succeed");
        println!(
            "[probe] chip={:?} flash_size={:?} mac={:?} xtal={:?}",
            info.chip, info.flash_size, info.mac_address, info.crystal_frequency
        );
        assert!(matches!(info.chip, Chip::Esp32 | Chip::Esp32s3));
        flasher
            .connection()
            .reset_after(true, info.chip)
            .expect("hard reset should succeed");
    }

    #[test]
    #[ignore = "Flashes live ESP32 or ESP32-S3 hardware and checks handshake; set AUTOSPLATOON_TEST_PORT"]
    fn hardware_flash_and_handshake_test() {
        let port = std::env::var("AUTOSPLATOON_TEST_PORT").expect("AUTOSPLATOON_TEST_PORT not set");
        flash_firmware(&port, Arc::new(AtomicBool::new(false)), |p| {
            if let Some(line) = p.log_line {
                println!("[flash {}%] {line}", p.percent);
            }
        })
        .expect("flash_firmware should succeed");

        // Wait for reboot and potential ESP32-S3 native USB Serial/JTAG re-enumeration.
        std::thread::sleep(Duration::from_secs(2));
        let wait_start = Instant::now();
        while wait_start.elapsed() < Duration::from_secs(5) {
            if list_serial_ports()
                .iter()
                .any(|p| p.port_name.eq_ignore_ascii_case(&port))
            {
                break;
            }
            std::thread::sleep(Duration::from_millis(250));
        }

        let serial = SerialController::new(|_| {});
        serial.open(port.clone());

        let deadline = Instant::now() + Duration::from_secs(8);
        let snap = loop {
            let s = serial.snapshot();
            if s.ready {
                break s;
            }
            if let Some(err) = s.error {
                serial.close_and_wait(Duration::from_secs(2));
                panic!("handshake failed on {port}: {err} (status={})", s.status_code);
            }
            assert!(
                Instant::now() < deadline,
                "timed out waiting for handshake on {port} (last status={})",
                s.status_code
            );
            std::thread::sleep(Duration::from_millis(50));
        };

        serial.send_action(input::NO_INPUT);
        std::thread::sleep(Duration::from_millis(200));
        println!("[handshake] ok: {snap:?}");
        serial.close_and_wait(Duration::from_secs(2));
    }
}
