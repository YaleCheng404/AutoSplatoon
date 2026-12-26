//! Switch Pro Controller button bitmasks and UARTSwitchCon 1.2 9-byte CRC8 framing.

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
pub const BTN_HOME: u64 = 0x0000_0000_0000_1000;
pub const BTN_CAPTURE: u64 = 0x0000_0000_0000_2000;

pub const DPAD_U: u64 = 0x0000_0000_0001_0000;
pub const DPAD_R: u64 = 0x0000_0000_0002_0000;
pub const DPAD_D: u64 = 0x0000_0000_0004_0000;
pub const DPAD_L: u64 = 0x0000_0000_0008_0000;

pub const NO_INPUT: u64 = 0;

const DPAD_MAP: [u8; 16] = [
    0x08, 0x00, 0x02, 0x01, 0x04, 0x08, 0x03, 0x08,
    0x06, 0x07, 0x08, 0x08, 0x05, 0x08, 0x08, 0x08,
];

/// Encode a controller action bitmask into the 9-byte UARTSwitchCon packet with CRC-8/SMBUS (poly 0x07).
pub fn controller_packet(action: u64) -> [u8; 9] {
    let dir = ((action >> 16) & 0xff) as usize;
    let mut packet = [0u8; 9];
    packet[0] = ((action >> 8) & 0xff) as u8;
    packet[1] = (action & 0xff) as u8;
    packet[2] = if dir < DPAD_MAP.len() {
        DPAD_MAP[dir]
    } else {
        0x08
    };
    packet[3..7].fill(0x80);
    // packet[7] stays 0x00 (vendor byte)
    let mut crc = 0u8;
    for &byte in &packet[..8] {
        crc ^= byte;
        for _ in 0..8 {
            crc = if crc & 0x80 != 0 {
                (crc << 1) ^ 0x07
            } else {
                crc << 1
            };
        }
    }
    packet[8] = crc;
    packet
}

#[cfg(test)]
mod tests {
    use super::*;

    fn independent_crc8(bytes: &[u8; 8]) -> u8 {
        let mut remainder: u32 = 0;
        for &b in bytes {
            remainder ^= (b as u32) << 8;
            for _ in 0..8 {
                remainder <<= 1;
                if remainder & 0x10000 != 0 {
                    remainder ^= 0x10700;
                }
            }
        }
        (remainder >> 8) as u8
    }

    #[test]
    fn packet_layout_matches_legacy_protocol() {
        assert_eq!(&controller_packet(BTN_A)[..8], &[0x00, 0x04, 0x08, 0x80, 0x80, 0x80, 0x80, 0x00]);
        assert_eq!(&controller_packet(DPAD_R)[..8], &[0x00, 0x00, 0x02, 0x80, 0x80, 0x80, 0x80, 0x00]);
        assert_eq!(&controller_packet(BTN_MINUS)[..8], &[0x01, 0x00, 0x08, 0x80, 0x80, 0x80, 0x80, 0x00]);
        assert_eq!(&controller_packet(BTN_L | BTN_R)[..8], &[0x00, 0x30, 0x08, 0x80, 0x80, 0x80, 0x80, 0x00]);
        assert_eq!(&controller_packet(DPAD_U | DPAD_R)[..8], &[0x00, 0x00, 0x01, 0x80, 0x80, 0x80, 0x80, 0x00]);
        assert_eq!(&controller_packet(NO_INPUT)[..8], &[0x00, 0x00, 0x08, 0x80, 0x80, 0x80, 0x80, 0x00]);
    }

    #[test]
    fn packet_crc8_matches_polynomial_division() {
        for action in [
            NO_INPUT,
            BTN_A,
            BTN_B,
            BTN_X,
            BTN_Y,
            BTN_L | BTN_R,
            BTN_MINUS,
            BTN_PLUS,
            BTN_HOME,
            BTN_CAPTURE,
            DPAD_U,
            DPAD_R,
            DPAD_D,
            DPAD_L,
            DPAD_U | DPAD_L,
        ] {
            let pkt = controller_packet(action);
            let payload: [u8; 8] = pkt[..8].try_into().unwrap();
            assert_eq!(pkt[8], independent_crc8(&payload));
        }
    }
}
