//! Switch Pro Controller button bitmasks and UARTSwitchCon 1.2 packet encoding (re-exported from `autosplatoon-protocol`).

pub use autosplatoon_protocol::wire::{
    controller_packet, BTN_A, BTN_B, BTN_CAPTURE, BTN_HOME, BTN_L, BTN_LCLICK, BTN_MINUS,
    BTN_PLUS, BTN_R, BTN_RCLICK, BTN_X, BTN_Y, BTN_ZL, BTN_ZR, DPAD_D, DPAD_L, DPAD_R, DPAD_U,
    NO_INPUT,
};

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
