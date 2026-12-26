//! Embedded UARTSwitchCon 1.2 firmware verification and ESP32 flashing via espflash.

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

pub const EXPECTED_FIRMWARE_LEN: usize = 648_768;
pub const EXPECTED_FIRMWARE_SHA256: &str =
    "d8b2e49b221bb363ef1d72908582ce48690e3b9538500aeb77f470b433b66039";

const FIRMWARE_BYTES: &[u8] = include_bytes!("../../../firmware/PRO-UART0.bin");
const FLASH_BAUD: u32 = 230_400;

#[derive(Debug, Error)]
pub enum FlashError {
    #[error("Bundled firmware checksum mismatch")]
    FirmwareChecksum,
    #[error("No serial port selected")]
    NoPort,
    #[error("Flashing canceled")]
    Canceled,
    #[error("Unsupported chip detected ({0}); only original ESP32 is supported")]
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

/// Verify the compile-time embedded `PRO-UART0.bin` matches its pinned length and SHA-256 digest.
pub fn verified_firmware() -> Result<&'static [u8], FlashError> {
    if FIRMWARE_BYTES.len() != EXPECTED_FIRMWARE_LEN {
        return Err(FlashError::FirmwareChecksum);
    }
    let digest = hex::encode(Sha256::digest(FIRMWARE_BYTES));
    if digest != EXPECTED_FIRMWARE_SHA256 {
        return Err(FlashError::FirmwareChecksum);
    }
    Ok(FIRMWARE_BYTES)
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

fn connect_esp32_flasher<F: FnMut(FlashProgress)>(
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
        match Flasher::try_connect(
            connection,
            true,
            false,
            false,
            Some(Chip::Esp32),
            Some(FLASH_BAUD),
        ) {
            Ok(flasher) => return Ok(flasher),
            Err(boxed) => {
                let (err, returned) = *boxed;
                match err {
                    espflash::Error::ChipMismatch(_, found) => {
                        return Err(FlashError::UnsupportedChip(found));
                    }
                    espflash::Error::Connection(_) if attempt == 1 => {
                        emit_log(on_progress, 1, "Retrying ESP32 connection...");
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
                            Some(Chip::Esp32),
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
            .unwrap_or_else(|| "Could not connect to ESP32".into()),
    ))
}

/// Flash `PRO-UART0.bin` to `0x0` at 230400 baud after confirming the connected chip is classic ESP32.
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
    let firmware = verified_firmware()?;

    emit_log(&mut on_progress, 0, format!("Connecting to {port_name}..."));

    if cancel.load(Ordering::SeqCst) {
        return Err(FlashError::Canceled);
    }

    let mut flasher = connect_esp32_flasher(port_name, &cancel, &mut on_progress)?;

    if cancel.load(Ordering::SeqCst) {
        return Err(FlashError::Canceled);
    }

    emit_log(&mut on_progress, 5, "ESP32 verified. Flashing at 230400 baud...");

    let mut progress_cb = CallbackBridge {
        total_chunks: 1,
        last_pct: 5,
        cancel: &cancel,
        emit: &mut on_progress,
    };

    flasher
        .write_bin_to_flash(0x0, firmware, &mut progress_cb)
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
        log_line: Some("Done. Board reset to UARTSwitchCon 1.2.".into()),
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

    #[test]
    fn bundled_firmware_matches_pinned_checksum() {
        let data = verified_firmware().expect("bundled firmware should verify");
        assert_eq!(data.len(), 648_768);
    }

    #[test]
    #[ignore = "Requires live ESP32 hardware; set AUTOSPLATOON_TEST_PORT"]
    fn hardware_probe_readonly() {
        let port = std::env::var("AUTOSPLATOON_TEST_PORT").expect("AUTOSPLATOON_TEST_PORT not set");
        let cancel = AtomicBool::new(false);
        let mut flasher = connect_esp32_flasher(&port, &cancel, &mut |p| {
            if let Some(line) = p.log_line {
                println!("[probe] {line}");
            }
        })
        .expect("should connect to ESP32 without writing flash");

        let info = flasher.device_info().expect("device_info should succeed");
        println!(
            "[probe] chip={:?} flash_size={:?} mac={:?} xtal={:?}",
            info.chip, info.flash_size, info.mac_address, info.crystal_frequency
        );
        assert_eq!(info.chip, Chip::Esp32);
        flasher
            .connection()
            .reset_after(true, Chip::Esp32)
            .expect("hard reset should succeed");
    }
}
