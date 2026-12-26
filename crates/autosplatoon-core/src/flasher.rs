//! Embedded UARTSwitchCon 1.2 firmware verification and pure-Rust espflash integration.

use espflash::connection::reset::{ResetAfterOperation, ResetBeforeOperation};
use espflash::flasher::{Flasher, ProgressCallbacks};
use espflash::targets::Chip;
use serde::{Deserialize, Serialize};
use serialport::{FlowControl, SerialPortType, UsbPortInfo};
use sha2::{Digest, Sha256};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use thiserror::Error;

pub const EXPECTED_FIRMWARE_LEN: usize = 648_768;
pub const EXPECTED_FIRMWARE_SHA256: &str =
    "d8b2e49b221bb363ef1d72908582ce48690e3b9538500aeb77f470b433b66039";

const FIRMWARE_BYTES: &[u8] = include_bytes!("../../../firmware/PRO-UART0.bin");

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
    if let Ok(ports) = serialport::available_ports() {
        for p in ports {
            if p.port_name == port_name {
                if let SerialPortType::UsbPort(info) = p.port_type {
                    return info;
                }
            }
        }
    }
    UsbPortInfo {
        vid: 0,
        pid: 0,
        serial_number: None,
        manufacturer: None,
        product: None,
    }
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

    on_progress(FlashProgress {
        percent: 0,
        log_line: Some(format!("Connecting to {port_name}...")),
        done: false,
        success: false,
        error: None,
    });

    if cancel.load(Ordering::SeqCst) {
        return Err(FlashError::Canceled);
    }

    let usb_info = lookup_usb_info(port_name);
    let serial = serialport::new(port_name, 115_200)
        .flow_control(FlowControl::None)
        .open_native()
        .map_err(|e| FlashError::Serial(e.to_string()))?;

    let mut flasher = Flasher::connect(
        serial,
        usb_info,
        None,
        true,
        false,
        false,
        Some(Chip::Esp32),
        ResetAfterOperation::HardReset,
        ResetBeforeOperation::DefaultReset,
    )
    .map_err(|e| match e {
        espflash::error::Error::ChipMismatch(_, found) => FlashError::UnsupportedChip(found),
        other => FlashError::Flash(other.to_string()),
    })?;

    if cancel.load(Ordering::SeqCst) {
        return Err(FlashError::Canceled);
    }

    on_progress(FlashProgress {
        percent: 5,
        log_line: Some("Chip verified: ESP32. Switching baud rate to 230400...".into()),
        done: false,
        success: false,
        error: None,
    });

    flasher
        .change_baud(230_400)
        .map_err(|e| FlashError::Flash(e.to_string()))?;

    if cancel.load(Ordering::SeqCst) {
        return Err(FlashError::Canceled);
    }

    let mut progress_cb = CallbackBridge {
        total_chunks: 1,
        last_pct: 5,
        cancel: &cancel,
        emit: &mut on_progress,
    };

    flasher
        .write_bin_to_flash(0x0, firmware, Some(&mut progress_cb))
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
        log_line: Some("Flashing complete. ESP32 reset to UARTSwitchCon 1.2.".into()),
        done: true,
        success: true,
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

impl<F> ProgressCallbacks for CallbackBridge<'_, F>
where
    F: FnMut(FlashProgress),
{
    fn init(&mut self, addr: u32, total: usize) {
        self.total_chunks = total.max(1);
        (self.emit)(FlashProgress {
            percent: 5,
            log_line: Some(format!("Writing firmware ({total} compressed blocks) at 0x{addr:X}...")),
            done: false,
            success: false,
            error: None,
        });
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
                error: None,
            });
        }
    }

    fn finish(&mut self) {
        (self.emit)(FlashProgress {
            percent: 99,
            log_line: Some("Flash write complete, resetting board...".into()),
            done: false,
            success: false,
            error: None,
        });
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
}
