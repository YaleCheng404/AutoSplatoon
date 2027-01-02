//! UARTSwitchCon 1.2 serial protocol state machine and transport worker.

use crate::input;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use serialport::{ClearBuffer, DataBits, FlowControl, Parity, SerialPort, StopBits};
use std::io::{self, Read, Write};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

const BAUD_RATE: u32 = 19_200;
const RESET_HOLD_MS: u64 = 100;
const BOOT_WAIT_MS: u64 = 1_000;
const SYNC_TIMEOUT_MS: u64 = 5_000;
const REPLY_WINDOW_MS: u64 = 75;
const HID_WATCHDOG_MS: u64 = 5_000;
const HID_CHECK_INTERVAL_MS: u64 = 250;
const MAX_RESPONSE_BUF: usize = 1024;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SerialPortInfo {
    pub port_name: String,
    pub description: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HandshakeStage {
    WaitFirstFf = 0,
    WaitSecondFf = 1,
    WaitEe = 2,
    WaitControllerType = 3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartupPhase {
    Idle,
    ResetHeld,
    BootWait,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SerialStateSnapshot {
    pub connecting: bool,
    pub ready: bool,
    pub hid_active: bool,
    pub reset_unavailable: bool,
    pub status_code: String,
    pub status_detail: Option<String>,
    pub error: Option<String>,
}

impl Default for SerialStateSnapshot {
    fn default() -> Self {
        Self {
            connecting: false,
            ready: false,
            hid_active: false,
            reset_unavailable: false,
            status_code: "disconnected".into(),
            status_detail: None,
            error: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SerialEvent {
    StateChanged(SerialStateSnapshot),
    Failed(String),
    HidLost,
}

/// Pure, hardware-free protocol state machine for UARTSwitchCon 1.2 Chocolate handshake and HID tracking.
pub struct ProtocolState {
    pub startup_phase: StartupPhase,
    pub stage: HandshakeStage,
    pub connecting: bool,
    pub ready: bool,
    pub hid_active: bool,
    pub reset_unavailable: bool,
    pub last_hid_report: Option<Instant>,
    pub response_buf: Vec<u8>,
    pub reply_deadline: Option<Instant>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProtocolStep {
    None,
    Write(&'static [u8]),
    BecameReady { remaining_hid_bytes: bool },
    HidChanged(bool),
    RejectPacket,
}

impl Default for ProtocolState {
    fn default() -> Self {
        Self::new()
    }
}

impl ProtocolState {
    pub fn new() -> Self {
        Self {
            startup_phase: StartupPhase::Idle,
            stage: HandshakeStage::WaitFirstFf,
            connecting: false,
            ready: false,
            hid_active: false,
            reset_unavailable: false,
            last_hid_report: None,
            response_buf: Vec::new(),
            reply_deadline: None,
        }
    }

    pub fn reset(&mut self) {
        self.startup_phase = StartupPhase::Idle;
        self.stage = HandshakeStage::WaitFirstFf;
        self.connecting = false;
        self.ready = false;
        self.hid_active = false;
        self.reset_unavailable = false;
        self.last_hid_report = None;
        self.response_buf.clear();
        self.reply_deadline = None;
    }

    /// Feed raw bytes received from the UART line.
    pub fn on_bytes(&mut self, bytes: &[u8], now: Instant) -> ProtocolStep {
        if self.startup_phase != StartupPhase::Idle {
            // Discard ROM / firmware boot logs while resetting.
            return ProtocolStep::None;
        }
        if self.ready {
            return self.process_ready_bytes(bytes, now);
        }

        if !bytes.is_empty() {
            self.response_buf.extend_from_slice(bytes);
            if self.response_buf.len() > MAX_RESPONSE_BUF {
                let excess = self.response_buf.len() - MAX_RESPONSE_BUF;
                self.response_buf.drain(0..excess);
            }
            // Already-paired firmware streams 0x90 every ~15 ms. Starting the 75 ms window
            // only when inactive ensures incoming 0x90 bytes never starve handshake parsing.
            if self.reply_deadline.is_none() {
                self.reply_deadline = Some(now + Duration::from_millis(REPLY_WINDOW_MS));
            }
        }
        ProtocolStep::None
    }

    /// Poll the 75 ms handshake reply timer when due.
    pub fn poll_reply(&mut self, now: Instant) -> ProtocolStep {
        if self.ready {
            return ProtocolStep::None;
        }
        let Some(deadline) = self.reply_deadline else {
            return ProtocolStep::None;
        };
        if now < deadline {
            return ProtocolStep::None;
        }
        self.reply_deadline = None;
        if self.response_buf.is_empty() {
            return ProtocolStep::None;
        }

        let bytes = std::mem::take(&mut self.response_buf);
        match self.stage {
            HandshakeStage::WaitFirstFf if bytes.contains(&0xff) => {
                self.stage = HandshakeStage::WaitSecondFf;
                ProtocolStep::Write(&[0xff])
            }
            HandshakeStage::WaitSecondFf if bytes.contains(&0xff) => {
                self.stage = HandshakeStage::WaitEe;
                ProtocolStep::Write(&[0x44])
            }
            HandshakeStage::WaitEe if bytes.contains(&0xee) => {
                self.stage = HandshakeStage::WaitControllerType;
                ProtocolStep::Write(&[0xee])
            }
            HandshakeStage::WaitControllerType if bytes.contains(&0x03) => {
                self.ready = true;
                self.connecting = false;
                let ready_step = self.process_ready_bytes(&bytes, now);
                let remaining_hid_bytes = matches!(ready_step, ProtocolStep::HidChanged(true));
                if matches!(ready_step, ProtocolStep::RejectPacket) {
                    return ProtocolStep::RejectPacket;
                }
                ProtocolStep::BecameReady {
                    remaining_hid_bytes,
                }
            }
            _ => ProtocolStep::None,
        }
    }

    fn process_ready_bytes(&mut self, bytes: &[u8], now: Instant) -> ProtocolStep {
        if bytes.contains(&0x92) {
            return ProtocolStep::RejectPacket;
        }
        if bytes.contains(&0x90) {
            self.last_hid_report = Some(now);
            if !self.hid_active {
                self.hid_active = true;
                return ProtocolStep::HidChanged(true);
            }
        }
        ProtocolStep::None
    }

    /// Check whether periodic 0x90 HID reports have timed out (> 5000 ms after first report).
    pub fn check_hid_watchdog(&mut self, now: Instant) -> bool {
        if self.ready && self.hid_active {
            if let Some(last) = self.last_hid_report {
                if now.saturating_duration_since(last) > Duration::from_millis(HID_WATCHDOG_MS) {
                    self.hid_active = false;
                    return true;
                }
            }
        }
        false
    }
}

/// Enumerate available serial ports on the current platform.
pub fn list_serial_ports() -> Vec<SerialPortInfo> {
    let Ok(ports) = serialport::available_ports() else {
        return Vec::new();
    };
    let mut result: Vec<SerialPortInfo> = ports
        .into_iter()
        .map(|p| {
            let description = match p.port_type {
                serialport::SerialPortType::UsbPort(info) => [info.product, info.manufacturer]
                    .into_iter()
                    .flatten()
                    .map(|s| s.trim().to_string())
                    .find(|s| !s.is_empty())
                    .unwrap_or_else(|| format!("USB {:04X}:{:04X}", info.vid, info.pid)),
                serialport::SerialPortType::BluetoothPort => "Bluetooth Serial".into(),
                serialport::SerialPortType::PciPort => "PCI Serial".into(),
                serialport::SerialPortType::Unknown => "Serial Port".into(),
            };
            SerialPortInfo {
                port_name: p.port_name,
                description,
            }
        })
        .collect();
    result.sort_by(|a, b| a.port_name.cmp(&b.port_name));
    result
}

enum SerialCommand {
    Open(String),
    Close,
    CloseAndAck(Sender<()>),
    SendAction(u64),
    Shutdown,
}

pub struct SerialController {
    tx: Sender<SerialCommand>,
    snapshot: Arc<Mutex<SerialStateSnapshot>>,
    worker: Option<JoinHandle<()>>,
}

impl SerialController {
    pub fn new<F>(on_event: F) -> Self
    where
        F: FnMut(SerialEvent) + Send + 'static,
    {
        let (tx, rx) = mpsc::channel();
        let snapshot = Arc::new(Mutex::new(SerialStateSnapshot::default()));
        let snapshot_bg = Arc::clone(&snapshot);

        let worker = thread::Builder::new()
            .name("autosplatoon-serial".into())
            .spawn(move || serial_worker(rx, snapshot_bg, on_event))
            .expect("failed to spawn serial controller thread");

        Self {
            tx,
            snapshot,
            worker: Some(worker),
        }
    }

    pub fn snapshot(&self) -> SerialStateSnapshot {
        self.snapshot.lock().clone()
    }

    pub fn open(&self, port_name: String) {
        let _ = self.tx.send(SerialCommand::Open(port_name));
    }

    pub fn close(&self) {
        let _ = self.tx.send(SerialCommand::Close);
    }

    pub fn close_and_wait(&self, timeout: Duration) {
        let (ack_tx, ack_rx) = mpsc::channel();
        if self.tx.send(SerialCommand::CloseAndAck(ack_tx)).is_ok() {
            let _ = ack_rx.recv_timeout(timeout);
        }
    }

    pub fn send_action(&self, action: u64) {
        let _ = self.tx.send(SerialCommand::SendAction(action));
    }
}

impl Drop for SerialController {
    fn drop(&mut self) {
        let _ = self.tx.send(SerialCommand::Shutdown);
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
    }
}

fn is_unsupported_control_error(err: &serialport::Error) -> bool {
    matches!(err.kind(), serialport::ErrorKind::Io(io::ErrorKind::Unsupported))
        || err.description.to_lowercase().contains("unsupported")
        || err.description.to_lowercase().contains("not implemented")
}

fn is_espressif_usb_jtag(port_name: &str) -> bool {
    let Ok(ports) = serialport::available_ports() else {
        return false;
    };
    ports.into_iter().any(|p| {
        p.port_name.eq_ignore_ascii_case(port_name)
            && matches!(
                p.port_type,
                serialport::SerialPortType::UsbPort(info)
                    if info.vid == 0x303A && info.pid == 0x1001
            )
    })
}

struct SerialWorker<F> {
    port: Option<Box<dyn SerialPort>>,
    proto: ProtocolState,
    reset_deadline: Option<Instant>,
    sync_deadline: Option<Instant>,
    snapshot: Arc<Mutex<SerialStateSnapshot>>,
    emit: F,
}

impl<F: FnMut(SerialEvent) + Send + 'static> SerialWorker<F> {
    fn push_state(&mut self, next: SerialStateSnapshot) {
        *self.snapshot.lock() = next.clone();
        (self.emit)(SerialEvent::StateChanged(next));
    }

    fn close_port(&mut self) {
        if let Some(mut p) = self.port.take() {
            if self.proto.ready {
                let _ = p.write_all(&input::controller_packet(input::NO_INPUT));
                let _ = p.flush();
            }
            if self.proto.startup_phase == StartupPhase::ResetHeld {
                let _ = p.write_request_to_send(false);
            }
        }
        self.proto.reset();
        self.reset_deadline = None;
        self.sync_deadline = None;
    }

    fn fail(&mut self, code: &str, detail: Option<String>) {
        self.close_port();
        let msg = detail.clone().unwrap_or_else(|| code.to_string());
        self.push_state(SerialStateSnapshot {
            connecting: false,
            ready: false,
            hid_active: false,
            reset_unavailable: false,
            status_code: code.to_string(),
            status_detail: detail,
            error: Some(msg.clone()),
        });
        (self.emit)(SerialEvent::Failed(msg));
    }

    fn begin_handshake(&mut self) {
        let Some(p) = self.port.as_mut() else {
            return;
        };
        self.proto.startup_phase = StartupPhase::Idle;
        self.proto.stage = HandshakeStage::WaitFirstFf;
        self.proto.response_buf.clear();
        self.proto.reply_deadline = None;
        let _ = p.clear(ClearBuffer::Input);
        self.sync_deadline = Some(Instant::now() + Duration::from_millis(SYNC_TIMEOUT_MS));
        let status_code = if self.proto.reset_unavailable {
            "connecting_no_reset"
        } else {
            "connecting"
        };
        let reset_unavailable = self.proto.reset_unavailable;
        self.push_state(SerialStateSnapshot {
            connecting: true,
            ready: false,
            hid_active: false,
            reset_unavailable,
            status_code: status_code.into(),
            status_detail: None,
            error: None,
        });
        let write_err = self.port.as_mut().and_then(|p| {
            p.write_all(&[0xff; 10])
                .err()
                .map(|e| e.to_string())
                .or_else(|| {
                    let _ = p.flush();
                    None
                })
        });
        if let Some(err) = write_err {
            self.fail("write_failed", Some(err));
        }
    }

    fn open_port(&mut self, name: &str) {
        if self.proto.connecting {
            return;
        }
        self.close_port();
        self.proto.connecting = true;
        self.push_state(SerialStateSnapshot {
            connecting: true,
            ready: false,
            hid_active: false,
            reset_unavailable: false,
            status_code: "restarting".into(),
            status_detail: None,
            error: None,
        });

        let usb_jtag = is_espressif_usb_jtag(name);
        let mut p = match serialport::new(name, BAUD_RATE)
            .data_bits(DataBits::Eight)
            .parity(Parity::None)
            .stop_bits(StopBits::One)
            .flow_control(FlowControl::None)
            .dtr_on_open(false)
            .timeout(Duration::from_millis(10))
            .open()
        {
            Ok(p) => p,
            Err(e) => return self.fail("open_failed", Some(e.to_string())),
        };

        if usb_jtag {
            // On native ESP32-S3 USB Serial/JTAG (0x303A:0x1001), asserting RTS=1 with DTR=0
            // resets the chip and drops USB, while RTS=0 with DTR=1 latches download mode.
            // Keep both deasserted and rely on reset-free 0xFF resync in UartSession.
            let _ = p.write_data_terminal_ready(false);
            let _ = p.write_request_to_send(false);
            self.port = Some(p);
            self.begin_handshake();
            return;
        }

        // Keep DTR deasserted so GPIO0 is not held in download mode.
        match p
            .write_data_terminal_ready(false)
            .and_then(|()| p.write_request_to_send(true))
        {
            Ok(()) => {
                self.proto.startup_phase = StartupPhase::ResetHeld;
                self.reset_deadline = Some(Instant::now() + Duration::from_millis(RESET_HOLD_MS));
                self.port = Some(p);
            }
            Err(e) if is_unsupported_control_error(&e) => {
                self.proto.reset_unavailable = true;
                self.port = Some(p);
                self.begin_handshake();
            }
            Err(e) => {
                drop(p);
                self.fail("reset_failed", Some(e.to_string()));
            }
        }
    }

    fn handle_command(&mut self, cmd: SerialCommand) -> bool {
        match cmd {
            SerialCommand::Open(name) => self.open_port(&name),
            SerialCommand::Close => {
                self.close_port();
                self.push_state(SerialStateSnapshot::default());
            }
            SerialCommand::CloseAndAck(ack) => {
                self.close_port();
                self.push_state(SerialStateSnapshot::default());
                let _ = ack.send(());
            }
            SerialCommand::SendAction(action) => {
                if self.proto.ready {
                    let write_err = self.port.as_mut().and_then(|p| {
                        p.write_all(&input::controller_packet(action))
                            .err()
                            .map(|e| e.to_string())
                    });
                    if let Some(err) = write_err {
                        self.fail("write_failed", Some(err));
                    }
                }
            }
            SerialCommand::Shutdown => {
                self.close_port();
                return true;
            }
        }
        false
    }
}

fn serial_worker<F: FnMut(SerialEvent) + Send + 'static>(
    rx: mpsc::Receiver<SerialCommand>,
    snapshot: Arc<Mutex<SerialStateSnapshot>>,
    emit: F,
) {
    let mut w = SerialWorker {
        port: None,
        proto: ProtocolState::new(),
        reset_deadline: None,
        sync_deadline: None,
        snapshot,
        emit,
    };
    let mut last_hid_check = Instant::now();
    let mut read_buf = [0u8; 256];

    loop {
        if w.port.is_none() {
            match rx.recv() {
                Ok(cmd) => {
                    if w.handle_command(cmd) {
                        break;
                    }
                    continue;
                }
                Err(_) => break,
            }
        }

        match rx.recv_timeout(Duration::from_millis(10)) {
            Ok(cmd) => {
                if w.handle_command(cmd) {
                    break;
                }
                while let Ok(extra) = rx.try_recv() {
                    if w.handle_command(extra) {
                        return;
                    }
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => {
                w.close_port();
                break;
            }
        }

        let now = Instant::now();

        if w.proto.ready {
            if let Some(p) = w.port.as_mut() {
                match p.read(&mut read_buf) {
                    Ok(n) if n > 0 => match w.proto.process_ready_bytes(&read_buf[..n], now) {
                        ProtocolStep::HidChanged(active) => {
                            w.push_state(SerialStateSnapshot {
                                connecting: false,
                                ready: true,
                                hid_active: active,
                                reset_unavailable: w.proto.reset_unavailable,
                                status_code: if active { "hid_active" } else { "waiting_pair" }.into(),
                                status_detail: None,
                                error: None,
                            });
                        }
                        ProtocolStep::RejectPacket => {
                            w.fail("packet_rejected", None);
                            continue;
                        }
                        _ => {}
                    },
                    Ok(_) => {}
                    Err(ref e) if e.kind() == io::ErrorKind::TimedOut => {}
                    Err(e) => {
                        w.fail("serial_error", Some(e.to_string()));
                        continue;
                    }
                }
            }

            if now.saturating_duration_since(last_hid_check)
                >= Duration::from_millis(HID_CHECK_INTERVAL_MS)
            {
                last_hid_check = now;
                if w.proto.check_hid_watchdog(now) {
                    w.push_state(SerialStateSnapshot {
                        connecting: false,
                        ready: true,
                        hid_active: false,
                        reset_unavailable: w.proto.reset_unavailable,
                        status_code: "hid_lost".into(),
                        status_detail: None,
                        error: None,
                    });
                    (w.emit)(SerialEvent::HidLost);
                }
            }
            continue;
        }

        if let Some(deadline) = w.reset_deadline {
            if now >= deadline {
                w.reset_deadline = None;
                match w.proto.startup_phase {
                    StartupPhase::ResetHeld => {
                        let rel_err = w
                            .port
                            .as_mut()
                            .and_then(|p| p.write_request_to_send(false).err().map(|e| e.to_string()));
                        if let Some(err) = rel_err {
                            w.fail("reset_release_failed", Some(err));
                            continue;
                        }
                        w.proto.startup_phase = StartupPhase::BootWait;
                        w.reset_deadline = Some(now + Duration::from_millis(BOOT_WAIT_MS));
                    }
                    StartupPhase::BootWait => w.begin_handshake(),
                    StartupPhase::Idle => {}
                }
            }
        }

        if let Some(deadline) = w.sync_deadline {
            if now >= deadline && w.proto.connecting && !w.proto.ready {
                let code = if w.proto.reset_unavailable {
                    "timeout_no_reset"
                } else {
                    "timeout"
                };
                w.fail(code, None);
                continue;
            }
        }

        if let Some(p) = w.port.as_mut() {
            match p.read(&mut read_buf) {
                Ok(n) if n > 0 => match w.proto.on_bytes(&read_buf[..n], now) {
                    ProtocolStep::HidChanged(active) => {
                        w.push_state(SerialStateSnapshot {
                            connecting: false,
                            ready: true,
                            hid_active: active,
                            reset_unavailable: w.proto.reset_unavailable,
                            status_code: if active { "hid_active" } else { "waiting_pair" }.into(),
                            status_detail: None,
                            error: None,
                        });
                    }
                    ProtocolStep::RejectPacket => {
                        w.fail("packet_rejected", None);
                        continue;
                    }
                    _ => {}
                },
                Ok(_) => {}
                Err(ref e) if e.kind() == io::ErrorKind::TimedOut => {}
                Err(e) => {
                    w.fail("serial_error", Some(e.to_string()));
                    continue;
                }
            }
        }

        match w.proto.poll_reply(now) {
            ProtocolStep::Write(data) => {
                let write_err = w.port.as_mut().and_then(|p| {
                    p.write_all(data)
                        .err()
                        .map(|e| e.to_string())
                        .or_else(|| {
                            let _ = p.flush();
                            None
                        })
                });
                if let Some(err) = write_err {
                    w.fail("write_failed", Some(err));
                    continue;
                }
            }
            ProtocolStep::BecameReady { remaining_hid_bytes } => {
                w.sync_deadline = None;
                if let Some(p) = w.port.as_mut() {
                    let _ = p.write_all(&input::controller_packet(input::NO_INPUT));
                    let _ = p.flush();
                }
                let code = if remaining_hid_bytes {
                    "hid_active"
                } else if w.proto.reset_unavailable {
                    "ready_no_reset"
                } else {
                    "ready"
                };
                w.push_state(SerialStateSnapshot {
                    connecting: false,
                    ready: true,
                    hid_active: w.proto.hid_active,
                    reset_unavailable: w.proto.reset_unavailable,
                    status_code: code.into(),
                    status_detail: None,
                    error: None,
                });
            }
            ProtocolStep::RejectPacket => {
                w.fail("packet_rejected", None);
                continue;
            }
            _ => {}
        }

        if now.saturating_duration_since(last_hid_check)
            >= Duration::from_millis(HID_CHECK_INTERVAL_MS)
        {
            last_hid_check = now;
            if w.proto.check_hid_watchdog(now) {
                w.push_state(SerialStateSnapshot {
                    connecting: false,
                    ready: true,
                    hid_active: false,
                    reset_unavailable: w.proto.reset_unavailable,
                    status_code: "hid_lost".into(),
                    status_detail: None,
                    error: None,
                });
                (w.emit)(SerialEvent::HidLost);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn four_stage_chocolate_handshake_and_hid_stream() {
        let t0 = Instant::now();
        let mut p = ProtocolState::new();
        p.connecting = true;

        p.on_bytes(&[0xff], t0);
        assert_eq!(p.poll_reply(t0 + Duration::from_millis(50)), ProtocolStep::None);
        assert_eq!(
            p.poll_reply(t0 + Duration::from_millis(76)),
            ProtocolStep::Write(&[0xff])
        );

        let t1 = t0 + Duration::from_millis(80);
        p.on_bytes(&[0xff], t1);
        assert_eq!(
            p.poll_reply(t1 + Duration::from_millis(76)),
            ProtocolStep::Write(&[0x44])
        );

        let t2 = t1 + Duration::from_millis(80);
        p.on_bytes(&[0xee], t2);
        assert_eq!(
            p.poll_reply(t2 + Duration::from_millis(76)),
            ProtocolStep::Write(&[0xee])
        );

        let t3 = t2 + Duration::from_millis(80);
        // Simulate paired firmware bundling 0x90 right after controller type 0x03.
        p.on_bytes(&[0x03, 0x90], t3);
        assert_eq!(
            p.poll_reply(t3 + Duration::from_millis(76)),
            ProtocolStep::BecameReady {
                remaining_hid_bytes: true
            }
        );
        assert!(p.ready && !p.connecting && p.hid_active);
    }

    #[test]
    fn handshake_timer_not_starved_by_periodic_hid_reports() {
        let t0 = Instant::now();
        let mut p = ProtocolState::new();
        p.stage = HandshakeStage::WaitControllerType;
        p.on_bytes(&[0x03], t0);
        for step in 1..=10 {
            let t = t0 + Duration::from_millis(step * 10);
            p.on_bytes(&[0x90], t);
            if step == 8 {
                // At 80 ms (> 75 ms from first byte), reply timer must fire despite continuous 0x90 stream.
                assert_eq!(
                    p.poll_reply(t),
                    ProtocolStep::BecameReady {
                        remaining_hid_bytes: true
                    }
                );
                return;
            }
        }
        panic!("reply timer was starved by periodic 0x90 bytes");
    }

    #[test]
    fn hid_watchdog_and_packet_rejection() {
        let t0 = Instant::now();
        let mut p = ProtocolState::new();
        p.ready = true;

        // Before first HID report, silence is normal (manual L+R pairing required).
        assert!(!p.check_hid_watchdog(t0 + Duration::from_secs(60)));
        assert!(p.ready && !p.hid_active);

        // Periodic 0x90 marks HID active.
        assert_eq!(p.on_bytes(&[0x90, 0x90], t0), ProtocolStep::HidChanged(true));
        assert!(!p.check_hid_watchdog(t0 + Duration::from_millis(4999)));
        assert!(p.hid_active);
        assert!(p.check_hid_watchdog(t0 + Duration::from_millis(5001)));
        assert!(p.ready && !p.hid_active);

        // Recovery on next 0x90.
        assert_eq!(
            p.on_bytes(&[0x90], t0 + Duration::from_secs(6)),
            ProtocolStep::HidChanged(true)
        );
        // Reject packet 0x92 fails session.
        assert_eq!(
            p.on_bytes(&[0x92], t0 + Duration::from_secs(7)),
            ProtocolStep::RejectPacket
        );
    }

    #[test]
    fn boot_noise_discarded_during_reset() {
        let t0 = Instant::now();
        let mut p = ProtocolState::new();
        p.connecting = true;
        p.startup_phase = StartupPhase::ResetHeld;
        assert_eq!(
            p.on_bytes(&[0xff, 0xff, 0xee, 0x03, 0x90], t0),
            ProtocolStep::None
        );
        assert!(p.response_buf.is_empty());
        assert!(p.reply_deadline.is_none());
        assert!(!p.hid_active);
    }

    #[test]
    fn close_and_wait_completes_without_blocking() {
        let controller = SerialController::new(|_| {});
        let start = Instant::now();
        controller.close_and_wait(Duration::from_secs(1));
        assert!(start.elapsed() < Duration::from_millis(500));
    }

    #[test]
    fn host_protocol_state_completes_handshake_with_firmware_session() {
        use autosplatoon_protocol::{ControllerInput, UartSession, UartStep};

        fn drive_handshake(host: &mut ProtocolState, fw: &mut UartSession, start: Instant) {
            let mut t = start;
            let mut tx_to_fw: Vec<u8> = vec![0xff; 10];
            for _ in 0..8 {
                let mut rx_from_fw = Vec::new();
                for byte in tx_to_fw.drain(..) {
                    match fw.feed_byte(byte) {
                        UartStep::Reply(r) => rx_from_fw.push(r),
                        UartStep::Resynced { reply } => rx_from_fw.push(reply),
                        _ => {}
                    }
                }
                if !rx_from_fw.is_empty() {
                    host.on_bytes(&rx_from_fw, t);
                }
                t += Duration::from_millis(80);
                match host.poll_reply(t) {
                    ProtocolStep::Write(data) => tx_to_fw.extend_from_slice(data),
                    ProtocolStep::BecameReady { .. } => return,
                    other => panic!("unexpected handshake step: {other:?}"),
                }
            }
            panic!("handshake did not complete within 8 rounds");
        }

        let t0 = Instant::now();
        let mut host = ProtocolState::new();
        let mut fw = UartSession::new();
        host.connecting = true;

        drive_handshake(&mut host, &mut fw, t0);
        assert!(host.ready && !host.connecting);
        assert!(fw.is_synced());

        // Verify a real controller packet round-trips cleanly after handshake.
        let pkt = input::controller_packet(input::BTN_A | input::BTN_L);
        let mut decoded: Option<ControllerInput> = None;
        for byte in pkt {
            if let UartStep::Input(inp) = fw.feed_byte(byte) {
                decoded = Some(inp);
            }
        }
        let inp = decoded.expect("firmware should decode complete 9-byte packet");
        assert!(inp.a && inp.l && !inp.b && !inp.r);

        // Verify reset-free 0xFF resync from SyncedChocolate back through a fresh handshake.
        host.reset();
        host.connecting = true;
        drive_handshake(&mut host, &mut fw, t0 + Duration::from_secs(1));
        assert!(host.ready && fw.is_synced());
    }
}
