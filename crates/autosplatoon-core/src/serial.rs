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
        let mut became_active = false;
        for &b in bytes {
            if b == 0x90 {
                self.last_hid_report = Some(now);
                if !self.hid_active {
                    self.hid_active = true;
                    became_active = true;
                }
            } else if b == 0x92 {
                return ProtocolStep::RejectPacket;
            }
        }
        if became_active {
            ProtocolStep::HidChanged(true)
        } else {
            ProtocolStep::None
        }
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
                serialport::SerialPortType::UsbPort(info) => {
                    let mut parts = Vec::new();
                    if let Some(prod) = info.product {
                        let t = prod.trim();
                        if !t.is_empty() {
                            parts.push(t.to_string());
                        }
                    }
                    if parts.is_empty() {
                        if let Some(mfg) = info.manufacturer {
                            let t = mfg.trim();
                            if !t.is_empty() {
                                parts.push(t.to_string());
                            }
                        }
                    }
                    if parts.is_empty() {
                        format!("USB {:04X}:{:04X}", info.vid, info.pid)
                    } else {
                        parts.join(" · ")
                    }
                }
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

fn serial_worker<F>(
    rx: mpsc::Receiver<SerialCommand>,
    snapshot: Arc<Mutex<SerialStateSnapshot>>,
    mut emit: F,
) where
    F: FnMut(SerialEvent) + Send + 'static,
{
    let mut port: Option<Box<dyn SerialPort>> = None;
    let mut proto = ProtocolState::new();
    let mut reset_deadline: Option<Instant> = None;
    let mut sync_deadline: Option<Instant> = None;
    let mut last_hid_check = Instant::now();
    let mut read_buf = [0u8; 256];

    let push_state = |snapshot: &Arc<Mutex<SerialStateSnapshot>>,
                      emit: &mut F,
                      next: SerialStateSnapshot| {
        *snapshot.lock() = next.clone();
        emit(SerialEvent::StateChanged(next));
    };

    let close_port = |port: &mut Option<Box<dyn SerialPort>>,
                      proto: &mut ProtocolState,
                      reset_deadline: &mut Option<Instant>,
                      sync_deadline: &mut Option<Instant>| {
        if let Some(mut p) = port.take() {
            if proto.ready {
                let pkt = input::controller_packet(input::NO_INPUT);
                let _ = p.write_all(&pkt);
                let _ = p.flush();
            }
            if proto.startup_phase == StartupPhase::ResetHeld {
                let _ = p.write_request_to_send(false);
            }
        }
        proto.reset();
        *reset_deadline = None;
        *sync_deadline = None;
    };

    let fail = |port: &mut Option<Box<dyn SerialPort>>,
                proto: &mut ProtocolState,
                reset_deadline: &mut Option<Instant>,
                sync_deadline: &mut Option<Instant>,
                snapshot: &Arc<Mutex<SerialStateSnapshot>>,
                emit: &mut F,
                code: &str,
                detail: Option<String>| {
        close_port(port, proto, reset_deadline, sync_deadline);
        let msg = detail.clone().unwrap_or_else(|| code.to_string());
        push_state(
            snapshot,
            emit,
            SerialStateSnapshot {
                connecting: false,
                ready: false,
                hid_active: false,
                reset_unavailable: false,
                status_code: code.to_string(),
                status_detail: detail,
                error: Some(msg.clone()),
            },
        );
        emit(SerialEvent::Failed(msg));
    };

    let begin_handshake = |port: &mut Option<Box<dyn SerialPort>>,
                           proto: &mut ProtocolState,
                           sync_deadline: &mut Option<Instant>,
                           snapshot: &Arc<Mutex<SerialStateSnapshot>>,
                           emit: &mut F| {
        let Some(p) = port.as_mut() else {
            return;
        };
        proto.startup_phase = StartupPhase::Idle;
        proto.stage = HandshakeStage::WaitFirstFf;
        proto.response_buf.clear();
        proto.reply_deadline = None;
        let _ = p.clear(ClearBuffer::Input);
        *sync_deadline = Some(Instant::now() + Duration::from_millis(SYNC_TIMEOUT_MS));
        let status_code = if proto.reset_unavailable {
            "connecting_no_reset"
        } else {
            "connecting"
        };
        push_state(
            snapshot,
            emit,
            SerialStateSnapshot {
                connecting: true,
                ready: false,
                hid_active: false,
                reset_unavailable: proto.reset_unavailable,
                status_code: status_code.into(),
                status_detail: None,
                error: None,
            },
        );
        if let Err(e) = p.write_all(&[0xff; 10]) {
            let err = e.to_string();
            let _ = p;
            fail_write_err(err, port, proto, sync_deadline, snapshot, emit);
        } else {
            let _ = p.flush();
        }
    };

    loop {
        let wait_timeout = if port.is_some() {
            Duration::from_millis(10)
        } else {
            Duration::from_millis(200)
        };

        let mut handle_command = |cmd: SerialCommand| -> bool {
            match cmd {
                SerialCommand::Open(name) => {
                    if proto.connecting {
                        return false;
                    }
                    close_port(&mut port, &mut proto, &mut reset_deadline, &mut sync_deadline);
                    proto.connecting = true;
                    push_state(
                        &snapshot,
                        &mut emit,
                        SerialStateSnapshot {
                            connecting: true,
                            ready: false,
                            hid_active: false,
                            reset_unavailable: false,
                            status_code: "restarting".into(),
                            status_detail: None,
                            error: None,
                        },
                    );

                    match serialport::new(&name, BAUD_RATE)
                        .data_bits(DataBits::Eight)
                        .parity(Parity::None)
                        .stop_bits(StopBits::One)
                        .flow_control(FlowControl::None)
                        .timeout(Duration::from_millis(10))
                        .open()
                    {
                        Ok(mut p) => {
                            // Keep DTR deasserted so GPIO0 is not held in download mode.
                            let dtr_res = p.write_data_terminal_ready(false);
                            let rts_res = p.write_request_to_send(true);
                            match dtr_res.and(rts_res) {
                                Ok(()) => {
                                    proto.startup_phase = StartupPhase::ResetHeld;
                                    reset_deadline =
                                        Some(Instant::now() + Duration::from_millis(RESET_HOLD_MS));
                                    port = Some(p);
                                }
                                Err(e) if is_unsupported_control_error(&e) => {
                                    proto.reset_unavailable = true;
                                    port = Some(p);
                                    begin_handshake(
                                        &mut port,
                                        &mut proto,
                                        &mut sync_deadline,
                                        &snapshot,
                                        &mut emit,
                                    );
                                }
                                Err(e) => {
                                    drop(p);
                                    fail(
                                        &mut port,
                                        &mut proto,
                                        &mut reset_deadline,
                                        &mut sync_deadline,
                                        &snapshot,
                                        &mut emit,
                                        "reset_failed",
                                        Some(e.to_string()),
                                    );
                                }
                            }
                        }
                        Err(e) => {
                            fail(
                                &mut port,
                                &mut proto,
                                &mut reset_deadline,
                                &mut sync_deadline,
                                &snapshot,
                                &mut emit,
                                "open_failed",
                                Some(e.to_string()),
                            );
                        }
                    }
                }
                SerialCommand::Close => {
                    close_port(&mut port, &mut proto, &mut reset_deadline, &mut sync_deadline);
                    push_state(&snapshot, &mut emit, SerialStateSnapshot::default());
                }
                SerialCommand::CloseAndAck(ack) => {
                    close_port(&mut port, &mut proto, &mut reset_deadline, &mut sync_deadline);
                    push_state(&snapshot, &mut emit, SerialStateSnapshot::default());
                    let _ = ack.send(());
                }
                SerialCommand::SendAction(action) => {
                    if proto.ready {
                        if let Some(p) = port.as_mut() {
                            let pkt = input::controller_packet(action);
                            if let Err(e) = p.write_all(&pkt) {
                                let err = e.to_string();
                                fail(
                                    &mut port,
                                    &mut proto,
                                    &mut reset_deadline,
                                    &mut sync_deadline,
                                    &snapshot,
                                    &mut emit,
                                    "write_failed",
                                    Some(err),
                                );
                            }
                        }
                    }
                }
                SerialCommand::Shutdown => {
                    close_port(&mut port, &mut proto, &mut reset_deadline, &mut sync_deadline);
                    return true;
                }
            }
            false
        };

        match rx.recv_timeout(wait_timeout) {
            Ok(cmd) => {
                if handle_command(cmd) {
                    break;
                }
                while let Ok(extra) = rx.try_recv() {
                    if handle_command(extra) {
                        return;
                    }
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => {
                close_port(&mut port, &mut proto, &mut reset_deadline, &mut sync_deadline);
                break;
            }
        }

        let now = Instant::now();

        // Advance auto-reset startup timer.
        if let Some(deadline) = reset_deadline {
            if now >= deadline {
                reset_deadline = None;
                match proto.startup_phase {
                    StartupPhase::ResetHeld => {
                        if let Some(p) = port.as_mut() {
                            if let Err(e) = p.write_request_to_send(false) {
                                let err = e.to_string();
                                fail(
                                    &mut port,
                                    &mut proto,
                                    &mut reset_deadline,
                                    &mut sync_deadline,
                                    &snapshot,
                                    &mut emit,
                                    "reset_release_failed",
                                    Some(err),
                                );
                                continue;
                            }
                        }
                        proto.startup_phase = StartupPhase::BootWait;
                        reset_deadline = Some(now + Duration::from_millis(BOOT_WAIT_MS));
                    }
                    StartupPhase::BootWait => {
                        begin_handshake(
                            &mut port,
                            &mut proto,
                            &mut sync_deadline,
                            &snapshot,
                            &mut emit,
                        );
                    }
                    StartupPhase::Idle => {}
                }
            }
        }

        // Check handshake timeout.
        if let Some(deadline) = sync_deadline {
            if now >= deadline && proto.connecting && !proto.ready {
                let code = if proto.reset_unavailable {
                    "timeout_no_reset"
                } else {
                    "timeout"
                };
                fail(
                    &mut port,
                    &mut proto,
                    &mut reset_deadline,
                    &mut sync_deadline,
                    &snapshot,
                    &mut emit,
                    code,
                    None,
                );
                continue;
            }
        }

        // Poll incoming bytes from open serial port.
        if let Some(p) = port.as_mut() {
            match p.read(&mut read_buf) {
                Ok(n) if n > 0 => {
                    let step = proto.on_bytes(&read_buf[..n], now);
                    match step {
                        ProtocolStep::HidChanged(active) => {
                            push_state(
                                &snapshot,
                                &mut emit,
                                SerialStateSnapshot {
                                    connecting: false,
                                    ready: true,
                                    hid_active: active,
                                    reset_unavailable: proto.reset_unavailable,
                                    status_code: if active {
                                        "hid_active".into()
                                    } else {
                                        "waiting_pair".into()
                                    },
                                    status_detail: None,
                                    error: None,
                                },
                            );
                        }
                        ProtocolStep::RejectPacket => {
                            fail(
                                &mut port,
                                &mut proto,
                                &mut reset_deadline,
                                &mut sync_deadline,
                                &snapshot,
                                &mut emit,
                                "packet_rejected",
                                None,
                            );
                            continue;
                        }
                        _ => {}
                    }
                }
                Ok(_) => {}
                Err(ref e) if e.kind() == io::ErrorKind::TimedOut => {}
                Err(e) => {
                    let err = e.to_string();
                    fail(
                        &mut port,
                        &mut proto,
                        &mut reset_deadline,
                        &mut sync_deadline,
                        &snapshot,
                        &mut emit,
                        "serial_error",
                        Some(err),
                    );
                    continue;
                }
            }
        }

        // Poll non-restarting 75 ms handshake reply timer.
        match proto.poll_reply(now) {
            ProtocolStep::Write(data) => {
                if let Some(p) = port.as_mut() {
                    if let Err(e) = p.write_all(data) {
                        let err = e.to_string();
                        fail(
                            &mut port,
                            &mut proto,
                            &mut reset_deadline,
                            &mut sync_deadline,
                            &snapshot,
                            &mut emit,
                            "write_failed",
                            Some(err),
                        );
                        continue;
                    }
                    let _ = p.flush();
                }
            }
            ProtocolStep::BecameReady { remaining_hid_bytes } => {
                sync_deadline = None;
                if let Some(p) = port.as_mut() {
                    let neutral = input::controller_packet(input::NO_INPUT);
                    let _ = p.write_all(&neutral);
                    let _ = p.flush();
                }
                let code = if remaining_hid_bytes {
                    "hid_active"
                } else if proto.reset_unavailable {
                    "ready_no_reset"
                } else {
                    "ready"
                };
                push_state(
                    &snapshot,
                    &mut emit,
                    SerialStateSnapshot {
                        connecting: false,
                        ready: true,
                        hid_active: proto.hid_active,
                        reset_unavailable: proto.reset_unavailable,
                        status_code: code.into(),
                        status_detail: None,
                        error: None,
                    },
                );
            }
            ProtocolStep::RejectPacket => {
                fail(
                    &mut port,
                    &mut proto,
                    &mut reset_deadline,
                    &mut sync_deadline,
                    &snapshot,
                    &mut emit,
                    "packet_rejected",
                    None,
                );
                continue;
            }
            _ => {}
        }

        // HID activity watchdog every 250 ms.
        if now.saturating_duration_since(last_hid_check)
            >= Duration::from_millis(HID_CHECK_INTERVAL_MS)
        {
            last_hid_check = now;
            if proto.check_hid_watchdog(now) {
                push_state(
                    &snapshot,
                    &mut emit,
                    SerialStateSnapshot {
                        connecting: false,
                        ready: true,
                        hid_active: false,
                        reset_unavailable: proto.reset_unavailable,
                        status_code: "hid_lost".into(),
                        status_detail: None,
                        error: None,
                    },
                );
                emit(SerialEvent::HidLost);
            }
        }
    }
}

fn fail_write_err<F>(
    err: String,
    port: &mut Option<Box<dyn SerialPort>>,
    proto: &mut ProtocolState,
    sync_deadline: &mut Option<Instant>,
    snapshot: &Arc<Mutex<SerialStateSnapshot>>,
    emit: &mut F,
) where
    F: FnMut(SerialEvent) + Send + 'static,
{
    port.take();
    proto.reset();
    *sync_deadline = None;
    let next = SerialStateSnapshot {
        connecting: false,
        ready: false,
        hid_active: false,
        reset_unavailable: false,
        status_code: "write_failed".into(),
        status_detail: Some(err.clone()),
        error: Some(err.clone()),
    };
    *snapshot.lock() = next.clone();
    emit(SerialEvent::StateChanged(next));
    emit(SerialEvent::Failed(err));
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
}
