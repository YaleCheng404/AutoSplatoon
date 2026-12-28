//! Shared UARTSwitchCon 1.2 wire constants, CRC-8/SMBUS framing, and controller input types.

pub const BAUD_RATE: u32 = 19_200;
pub const CONTROLLER_TYPE_PRO: u8 = 0x03;

pub const CMD_SYNC_START: u8 = 0xff;
pub const CMD_SYNC_1: u8 = 0x33;
pub const CMD_SYNC_2: u8 = 0xcc;
pub const CMD_CHOCO_1: u8 = 0x44;
pub const CMD_CHOCO_2: u8 = 0xee;

pub const RESP_USB_ACK: u8 = 0x90;
pub const RESP_UPDATE_ACK: u8 = 0x91;
pub const RESP_UPDATE_NACK: u8 = 0x92;
pub const RESP_SYNC_START: u8 = 0xff;
pub const RESP_SYNC_1: u8 = 0xcc;
pub const RESP_SYNC_OK: u8 = 0x33;
pub const RESP_CHOCO_1: u8 = 0xee;
pub const RESP_CHOCO_OK: u8 = CONTROLLER_TYPE_PRO;

pub const BTN_Y: u64 = 0x0000_0000_0000_0001;
pub const BTN_B: u64 = 0x0000_0000_0000_0002;
pub const BTN_A: u64 = 0x0000_0000_0000_0004;
pub const BTN_X: u64 = 0x0000_0000_0000_0008;
pub const BTN_L: u64 = 0x0000_0000_0000_0010;
pub const BTN_R: u64 = 0x0000_0000_0000_0020;
pub const BTN_ZL: u64 = 0x0000_0000_0000_0040;
pub const BTN_ZR: u64 = 0x0000_0000_0000_0080;
pub const BTN_MINUS: u64 = 0x0000_0000_0000_0100;
pub const BTN_PLUS: u64 = 0x0000_0000_0000_0200;
pub const BTN_LCLICK: u64 = 0x0000_0000_0000_0400;
pub const BTN_RCLICK: u64 = 0x0000_0000_0000_0800;
pub const BTN_HOME: u64 = 0x0000_0000_0000_1000;
pub const BTN_CAPTURE: u64 = 0x0000_0000_0000_2000;

pub const DPAD_U: u64 = 0x0000_0000_0001_0000;
pub const DPAD_R: u64 = 0x0000_0000_0002_0000;
pub const DPAD_D: u64 = 0x0000_0000_0004_0000;
pub const DPAD_L: u64 = 0x0000_0000_0008_0000;

pub const NO_INPUT: u64 = 0;

pub const HAT_UP: u8 = 0x00;
pub const HAT_UP_RIGHT: u8 = 0x01;
pub const HAT_RIGHT: u8 = 0x02;
pub const HAT_DOWN_RIGHT: u8 = 0x03;
pub const HAT_DOWN: u8 = 0x04;
pub const HAT_DOWN_LEFT: u8 = 0x05;
pub const HAT_LEFT: u8 = 0x06;
pub const HAT_UP_LEFT: u8 = 0x07;
pub const HAT_CENTER: u8 = 0x08;

const CRC8_SMBUS: crc::Crc<u8> = crc::Crc::<u8>::new(&crc::CRC_8_SMBUS);

const DPAD_MAP: [u8; 16] = [
    HAT_CENTER,
    HAT_UP,
    HAT_RIGHT,
    HAT_UP_RIGHT,
    HAT_DOWN,
    HAT_CENTER,
    HAT_DOWN_RIGHT,
    HAT_CENTER,
    HAT_LEFT,
    HAT_UP_LEFT,
    HAT_CENTER,
    HAT_CENTER,
    HAT_DOWN_LEFT,
    HAT_CENTER,
    HAT_CENTER,
    HAT_CENTER,
];

/// Compute CRC-8/SMBUS (polynomial 0x07, init 0x00) over the 8-byte controller frame.
pub fn crc8_smbus(data: &[u8; 8]) -> u8 {
    CRC8_SMBUS.checksum(data)
}

/// Verify the CRC-8 byte of a 9-byte UARTSwitchCon packet.
pub fn verify_packet(frame: &[u8; 9]) -> bool {
    let payload: [u8; 8] = [
        frame[0], frame[1], frame[2], frame[3], frame[4], frame[5], frame[6], frame[7],
    ];
    crc8_smbus(&payload) == frame[8]
}

/// Encode a controller action bitmask into the 9-byte UARTSwitchCon packet.
pub fn controller_packet(action: u64) -> [u8; 9] {
    let dir = ((action >> 16) & 0xff) as usize;
    let mut packet = [0u8; 9];
    packet[0] = ((action >> 8) & 0xff) as u8;
    packet[1] = (action & 0xff) as u8;
    packet[2] = if dir < DPAD_MAP.len() {
        DPAD_MAP[dir]
    } else {
        HAT_CENTER
    };
    packet[3..7].fill(0x80);
    let payload: [u8; 8] = [
        packet[0], packet[1], packet[2], packet[3], packet[4], packet[5], packet[6], packet[7],
    ];
    packet[8] = crc8_smbus(&payload);
    packet
}

/// Decoded Switch Pro Controller input state.
/// Stick bytes follow the raw UARTSwitchCon wire convention: 128 center, Y 0 = up, 255 = down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ControllerInput {
    pub a: bool,
    pub b: bool,
    pub x: bool,
    pub y: bool,
    pub l: bool,
    pub r: bool,
    pub zl: bool,
    pub zr: bool,
    pub minus: bool,
    pub plus: bool,
    pub lstick: bool,
    pub rstick: bool,
    pub home: bool,
    pub capture: bool,
    pub dpad_up: bool,
    pub dpad_down: bool,
    pub dpad_left: bool,
    pub dpad_right: bool,
    pub lx: u8,
    pub ly: u8,
    pub rx: u8,
    pub ry: u8,
}

impl Default for ControllerInput {
    fn default() -> Self {
        Self::neutral()
    }
}

impl ControllerInput {
    pub const fn neutral() -> Self {
        Self {
            a: false,
            b: false,
            x: false,
            y: false,
            l: false,
            r: false,
            zl: false,
            zr: false,
            minus: false,
            plus: false,
            lstick: false,
            rstick: false,
            home: false,
            capture: false,
            dpad_up: false,
            dpad_down: false,
            dpad_left: false,
            dpad_right: false,
            lx: 128,
            ly: 128,
            rx: 128,
            ry: 128,
        }
    }

    /// Decode an 8-byte payload sent after the Chocolate handshake (`0xFF 0x44 0xEE`).
    /// Exact bit positions match UARTSwitchCon 1.2 `main.c` (`CHOCO_SYNCED` Pro Controller mode).
    pub fn from_chocolate_frame(frame: &[u8; 8]) -> Self {
        let b0 = frame[0];
        let b1 = frame[1];
        let hat = frame[2];

        let (dpad_up, dpad_down, dpad_left, dpad_right) = match hat {
            HAT_UP => (true, false, false, false),
            HAT_UP_RIGHT => (true, false, false, true),
            HAT_RIGHT => (false, false, false, true),
            HAT_DOWN_RIGHT => (false, true, false, true),
            HAT_DOWN => (false, true, false, false),
            HAT_DOWN_LEFT => (false, true, true, false),
            HAT_LEFT => (false, false, true, false),
            HAT_UP_LEFT => (true, false, true, false),
            _ => (false, false, false, false),
        };

        Self {
            y: (b1 & (1 << 0)) != 0,
            b: (b1 & (1 << 1)) != 0,
            a: (b1 & (1 << 2)) != 0,
            x: (b1 & (1 << 3)) != 0,
            l: (b1 & (1 << 4)) != 0,
            r: (b1 & (1 << 5)) != 0,
            zl: (b1 & (1 << 6)) != 0,
            zr: (b1 & (1 << 7)) != 0,
            minus: (b0 & (1 << 0)) != 0,
            plus: (b0 & (1 << 1)) != 0,
            lstick: (b0 & (1 << 2)) != 0,
            rstick: (b0 & (1 << 3)) != 0,
            home: (b0 & (1 << 4)) != 0,
            capture: (b0 & (1 << 5)) != 0,
            dpad_up,
            dpad_down,
            dpad_left,
            dpad_right,
            lx: frame[3],
            ly: frame[4],
            rx: frame[5],
            ry: frame[6],
        }
    }

    /// Decode an 8-byte payload sent after the Vanilla handshake (`0xFF 0x33 0xCC`).
    /// Simplified mapping matches UARTSwitchCon 1.2 `main.c` (`SYNCED` Pro Controller mode).
    pub fn from_vanilla_frame(frame: &[u8; 8]) -> Self {
        let b0 = frame[0];
        let b1 = frame[1];
        let hat = frame[2];

        let left_shoulder = (b0 & (1 << 6)) != 0 || (b1 & (1 << 4)) != 0 || (b1 & (1 << 6)) != 0;
        let right_shoulder = (b0 & (1 << 7)) != 0 || (b1 & (1 << 5)) != 0 || (b1 & (1 << 7)) != 0;
        let plus = (b0 & (1 << 1)) != 0 || (b0 & (1 << 0)) != 0;
        let stick_click = (b0 & (1 << 3)) != 0 || (b0 & (1 << 2)) != 0;

        let (lx, ly) = match hat {
            HAT_UP => (128, 0),
            HAT_UP_RIGHT => (255, 0),
            HAT_RIGHT => (255, 128),
            HAT_DOWN_RIGHT => (255, 255),
            HAT_DOWN => (128, 255),
            HAT_DOWN_LEFT => (0, 255),
            HAT_LEFT => (0, 128),
            HAT_UP_LEFT => (0, 0),
            _ => {
                if frame[3] != 128 || frame[4] != 128 {
                    (frame[3], frame[4])
                } else if frame[5] != 128 || frame[6] != 128 {
                    (frame[5], frame[6])
                } else {
                    (128, 128)
                }
            }
        };

        Self {
            y: (b1 & (1 << 0)) != 0,
            b: (b1 & (1 << 1)) != 0,
            a: (b1 & (1 << 2)) != 0,
            x: (b1 & (1 << 3)) != 0,
            l: left_shoulder,
            zl: left_shoulder,
            r: right_shoulder,
            zr: right_shoulder,
            minus: false,
            plus,
            lstick: stick_click,
            rstick: false,
            home: (b0 & (1 << 4)) != 0,
            capture: (b0 & (1 << 5)) != 0,
            dpad_up: false,
            dpad_down: false,
            dpad_left: false,
            dpad_right: false,
            lx,
            ly,
            rx: 128,
            ry: 128,
        }
    }
}
