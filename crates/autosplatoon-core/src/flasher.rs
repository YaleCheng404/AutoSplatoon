//! Embedded UARTSwitchCon 1.2 firmware verification and pure-Rust espflash integration.

use espflash::connection::reset::{ResetAfterOperation, ResetBeforeOperation};
#[cfg(unix)]
use espflash::connection::reset::{ResetStrategy, UnixTightReset};
use espflash::flasher::{Flasher, ProgressCallbacks};
use espflash::targets::Chip;
use serde::{Deserialize, Serialize};
use serialport::{ClearBuffer, DataBits, FlowControl, Parity, SerialPort, SerialPortType, StopBits, UsbPortInfo};
use sha2::{Digest, Sha256};
use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use thiserror::Error;

pub const EXPECTED_FIRMWARE_LEN: usize = 648_768;
pub const EXPECTED_FIRMWARE_SHA256: &str =
    "d8b2e49b221bb363ef1d72908582ce48690e3b9538500aeb77f470b433b66039";

const FIRMWARE_BYTES: &[u8] = include_bytes!("../../../firmware/PRO-UART0.bin");
const MAX_RESET_ATTEMPTS: usize = 16;
const RESET_TIMINGS: [(u64, u64); 7] = [
    (150, 50),
    (250, 100),
    (100, 50),
    (300, 100),
    (200, 150),
    (300, 120),
    (100, 500),
];
const ROM_SYNC_FRAME: [u8; 46] = [
    0xC0, 0x00, 0x08, 0x24, 0x00, 0x00, 0x00, 0x00, 0x00, 0x07, 0x07, 0x12, 0x20, 0x55, 0x55, 0x55,
    0x55, 0x55, 0x55, 0x55, 0x55, 0x55, 0x55, 0x55, 0x55, 0x55, 0x55, 0x55, 0x55, 0x55, 0x55, 0x55,
    0x55, 0x55, 0x55, 0x55, 0x55, 0x55, 0x55, 0x55, 0x55, 0x55, 0x55, 0x55, 0x55, 0xC0,
];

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

#[derive(Debug, Clone, PartialEq, Eq)]
enum BootBanner {
    DownloadMode,
    NormalBoot(String),
    Unknown,
}

fn has_sync_response(buf: &[u8]) -> bool {
    buf.windows(3).any(|w| w == [0xC0, 0x01, 0x08])
}

fn classify_boot_banner(text: &str) -> BootBanner {
    if text.contains("DOWNLOAD_BOOT") || text.contains("waiting for download") {
        return BootBanner::DownloadMode;
    }
    if let Some(pos) = text.find("boot:0x") {
        let rest = &text[pos..];
        let end = rest.find(['\r', '\n']).unwrap_or(rest.len()).min(48);
        return BootBanner::NormalBoot(rest[..end].trim().to_string());
    }
    if text.contains("SPI_FAST_FLASH_BOOT") {
        return BootBanner::NormalBoot("SPI_FAST_FLASH_BOOT".to_string());
    }
    BootBanner::Unknown
}

fn read_available_bytes(serial: &mut impl SerialPort) -> io::Result<Vec<u8>> {
    let available = serial.bytes_to_read().map_err(io::Error::from)?;
    if available == 0 {
        return Ok(Vec::new());
    }
    let to_read = (available as usize).min(4096);
    let mut buf = vec![0u8; to_read];
    match serial.read(&mut buf) {
        Ok(n) => {
            buf.truncate(n);
            Ok(buf)
        }
        Err(ref e) if e.kind() == io::ErrorKind::TimedOut => Ok(Vec::new()),
        Err(e) => Err(e),
    }
}

fn sleep_cancelable(ms: u64, cancel: &AtomicBool) -> Result<(), FlashError> {
    let mut remaining = ms;
    while remaining > 0 {
        if cancel.load(Ordering::SeqCst) {
            return Err(FlashError::Canceled);
        }
        let step = remaining.min(20);
        std::thread::sleep(Duration::from_millis(step));
        remaining -= step;
    }
    if cancel.load(Ordering::SeqCst) {
        return Err(FlashError::Canceled);
    }
    Ok(())
}

fn probe_rom_sync(serial: &mut impl SerialPort, cancel: &AtomicBool) -> Result<bool, FlashError> {
    let _ = serial.clear(ClearBuffer::Input);
    for _ in 0..3 {
        if cancel.load(Ordering::SeqCst) {
            return Err(FlashError::Canceled);
        }
        if serial.write_all(&ROM_SYNC_FRAME).is_err() {
            return Ok(false);
        }
        let _ = serial.flush();
        sleep_cancelable(80, cancel)?;
        if let Ok(bytes) = read_available_bytes(serial) {
            if has_sync_response(&bytes) {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

fn esptool_classic_reset(
    serial: &mut impl SerialPort,
    hold_ms: u64,
    post_ms: u64,
    cancel: &AtomicBool,
) -> Result<(), FlashError> {
    let _ = serial.clear(ClearBuffer::Input);
    serial
        .write_data_terminal_ready(false)
        .map_err(|e| FlashError::Serial(e.to_string()))?;
    serial
        .write_request_to_send(true)
        .map_err(|e| FlashError::Serial(e.to_string()))?;
    sleep_cancelable(hold_ms, cancel)?;
    serial
        .write_data_terminal_ready(true)
        .map_err(|e| FlashError::Serial(e.to_string()))?;
    serial
        .write_request_to_send(false)
        .map_err(|e| FlashError::Serial(e.to_string()))?;
    sleep_cancelable(post_ms, cancel)?;
    serial
        .write_data_terminal_ready(false)
        .map_err(|e| FlashError::Serial(e.to_string()))?;
    Ok(())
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
            if p.port_name.eq_ignore_ascii_case(port_name) {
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

fn emit_log<F>(on_progress: &mut F, percent: u8, message: impl Into<String>)
where
    F: FnMut(FlashProgress),
{
    on_progress(FlashProgress {
        percent,
        log_line: Some(message.into()),
        done: false,
        success: false,
        canceled: false,
        error: None,
    });
}

fn connect_esp32_flasher<F>(
    port_name: &str,
    cancel: &AtomicBool,
    on_progress: &mut F,
) -> Result<Flasher, FlashError>
where
    F: FnMut(FlashProgress),
{
    let usb_info = lookup_usb_info(port_name);
    let mut serial = serialport::new(port_name, 115_200)
        .data_bits(DataBits::Eight)
        .parity(Parity::None)
        .stop_bits(StopBits::One)
        .flow_control(FlowControl::None)
        .dtr_on_open(false)
        .timeout(Duration::from_millis(200))
        .open_native()
        .map_err(|e| FlashError::Serial(e.to_string()))?;

    let mut entered = false;
    let mut last_boot_mode: Option<String> = None;

    if probe_rom_sync(&mut serial, cancel)? {
        emit_log(on_progress, 2, "ESP32 is already in download mode.");
        entered = true;
    }

    if !entered {
        for attempt in 1..=MAX_RESET_ATTEMPTS {
            if cancel.load(Ordering::SeqCst) {
                return Err(FlashError::Canceled);
            }
            let (hold_ms, post_ms) = RESET_TIMINGS[(attempt - 1) % RESET_TIMINGS.len()];

            #[cfg(unix)]
            {
                if attempt % 2 == 0 {
                    UnixTightReset::new(attempt >= 6)
                        .reset(&mut serial)
                        .map_err(|e| FlashError::Serial(e.to_string()))?;
                } else {
                    esptool_classic_reset(&mut serial, hold_ms, post_ms, cancel)?;
                }
            }
            #[cfg(not(unix))]
            {
                esptool_classic_reset(&mut serial, hold_ms, post_ms, cancel)?;
            }

            sleep_cancelable(70, cancel)?;
            let boot_bytes = read_available_bytes(&mut serial).unwrap_or_default();
            let boot_text = String::from_utf8_lossy(&boot_bytes);

            match classify_boot_banner(&boot_text) {
                BootBanner::DownloadMode => {
                    emit_log(
                        on_progress,
                        3,
                        format!("ESP32 entered download mode (attempt {attempt})."),
                    );
                    let _ = serial.clear(ClearBuffer::Input);
                    entered = true;
                    break;
                }
                BootBanner::NormalBoot(detail) => {
                    if matches!(attempt, 1 | 5 | 9 | 13) {
                        emit_log(
                            on_progress,
                            1,
                            format!(
                                "Attempt {attempt}/{MAX_RESET_ATTEMPTS}: chip booted normally ({detail}), retrying auto-reset (or hold BOOT)..."
                            ),
                        );
                    }
                    last_boot_mode = Some(detail);
                }
                BootBanner::Unknown => {
                    if probe_rom_sync(&mut serial, cancel)? {
                        emit_log(
                            on_progress,
                            3,
                            format!("ESP32 bootloader responded to sync (attempt {attempt})."),
                        );
                        entered = true;
                        break;
                    }
                    if matches!(attempt, 4 | 8 | 12) {
                        emit_log(
                            on_progress,
                            1,
                            format!(
                                "Waiting for ESP32 bootloader (attempt {attempt}/{MAX_RESET_ATTEMPTS})... Hold BOOT if auto-reset is unsupported."
                            ),
                        );
                    }
                }
            }
        }
    }

    if !entered {
        let suffix = last_boot_mode
            .map(|m| format!(" (last boot: {m})"))
            .unwrap_or_default();
        return Err(FlashError::Flash(format!(
            "Could not enter ESP32 download mode after {MAX_RESET_ATTEMPTS} attempts{suffix}. Hold the BOOT button while clicking Flash."
        )));
    }

    serial
        .set_timeout(Duration::from_secs(3))
        .map_err(|e| FlashError::Serial(e.to_string()))?;
    let _ = serial.clear(ClearBuffer::Input);

    Flasher::connect(
        serial,
        usb_info,
        None,
        true,
        false,
        false,
        Some(Chip::Esp32),
        ResetAfterOperation::HardReset,
        ResetBeforeOperation::NoReset,
    )
    .map_err(|e| match e {
        espflash::error::Error::ChipMismatch(_, found) => FlashError::UnsupportedChip(found),
        other => FlashError::Flash(other.to_string()),
    })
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

    emit_log(
        &mut on_progress,
        5,
        "Chip verified: ESP32. Switching baud rate to 230400...",
    );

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
            canceled: false,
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
                canceled: false,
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
            canceled: false,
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

    #[test]
    fn classify_boot_banner_detects_download_and_normal_modes() {
        assert_eq!(
            classify_boot_banner(
                "rst:0x1 (POWERON_RESET),boot:0x3 (DOWNLOAD_BOOT(UART0/UART1/SDIO_REI_REO_V2))\r\nwaiting for download\r\n"
            ),
            BootBanner::DownloadMode
        );
        assert_eq!(
            classify_boot_banner("waiting for download"),
            BootBanner::DownloadMode
        );
        assert_eq!(
            classify_boot_banner(
                "ets Jul 29 2019\r\nrst:0x1 (POWERON_RESET),boot:0x13 (SPI_FAST_FLASH_BOOT)\r\nconfigsip: 0"
            ),
            BootBanner::NormalBoot("boot:0x13 (SPI_FAST_FLASH_BOOT)".to_string())
        );
        assert_eq!(
            classify_boot_banner("SPI_FAST_FLASH_BOOT"),
            BootBanner::NormalBoot("SPI_FAST_FLASH_BOOT".to_string())
        );
        assert_eq!(classify_boot_banner(""), BootBanner::Unknown);
    }

    #[test]
    fn sync_response_parser_detects_valid_rom_reply() {
        assert!(has_sync_response(&[
            0xC0, 0x01, 0x08, 0x04, 0x00, 0x07, 0x07, 0x12, 0x55, 0x00, 0x00, 0x00, 0x00, 0xC0
        ]));
        assert!(has_sync_response(&[0x00, 0xFF, 0xC0, 0x01, 0x08, 0x04]));
        assert!(!has_sync_response(&[0xC0, 0x00, 0x08, 0x24]));
        assert!(!has_sync_response(&[]));
    }

    #[test]
    #[ignore = "Requires live ESP32 hardware attached to COM4 (or AUTOSPLATOON_TEST_PORT)"]
    fn hardware_probe_com4_readonly() {
        let port = std::env::var("AUTOSPLATOON_TEST_PORT").unwrap_or_else(|_| "COM4".into());
        let cancel = AtomicBool::new(false);
        let mut logs = Vec::new();
        let mut flasher = connect_esp32_flasher(&port, &cancel, &mut |p| {
            if let Some(line) = p.log_line {
                println!("[probe] {line}");
                logs.push(line);
            }
        })
        .expect("should connect to ESP32 in download mode without writing flash");

        let info = flasher.device_info().expect("device_info should succeed");
        println!(
            "[probe] chip={:?} flash_size={:?} mac={} xtal={:?}",
            info.chip, info.flash_size, info.mac_address, info.crystal_frequency
        );
        assert_eq!(info.chip, Chip::Esp32);

        flasher
            .change_baud(230_400)
            .expect("change_baud(230_400) should succeed");
        println!("[probe] change_baud(230_400) OK");

        flasher
            .connection()
            .reset_after(true)
            .expect("hard reset back to normal firmware should succeed");
        println!("[probe] reset_after(true) OK");
    }
}
