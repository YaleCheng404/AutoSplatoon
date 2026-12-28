//! Nintendo Switch Pro Controller Classic BT HID descriptor, report 0x30 encoder, and subcommands.
//! Protocol tables and HID descriptor match UARTSwitchCon 1.2 (GPL-3.0).

use crate::wire::{ControllerInput, CONTROLLER_TYPE_PRO};

/// Exact 170-byte Nintendo Switch Pro Controller HID report descriptor.
pub const HID_DESCRIPTOR: [u8; 170] = [
    0x05, 0x01, 0x09, 0x05, 0xa1, 0x01, 0x06, 0x01, 0xff, 0x85, 0x21, 0x09, 0x21, 0x75, 0x08, 0x95,
    0x30, 0x81, 0x02, 0x85, 0x30, 0x09, 0x30, 0x75, 0x08, 0x95, 0x30, 0x81, 0x02, 0x85, 0x31, 0x09,
    0x31, 0x75, 0x08, 0x96, 0x69, 0x01, 0x81, 0x02, 0x85, 0x32, 0x09, 0x32, 0x75, 0x08, 0x96, 0x69,
    0x01, 0x81, 0x02, 0x85, 0x33, 0x09, 0x33, 0x75, 0x08, 0x96, 0x69, 0x01, 0x81, 0x02, 0x85, 0x3f,
    0x05, 0x09, 0x19, 0x01, 0x29, 0x10, 0x15, 0x00, 0x25, 0x01, 0x75, 0x01, 0x95, 0x10, 0x81, 0x02,
    0x05, 0x01, 0x09, 0x39, 0x15, 0x00, 0x25, 0x07, 0x75, 0x04, 0x95, 0x01, 0x81, 0x42, 0x05, 0x09,
    0x75, 0x04, 0x95, 0x01, 0x81, 0x01, 0x05, 0x01, 0x09, 0x30, 0x09, 0x31, 0x09, 0x33, 0x09, 0x34,
    0x16, 0x00, 0x00, 0x27, 0xff, 0xff, 0x00, 0x00, 0x75, 0x10, 0x95, 0x04, 0x81, 0x02, 0x06, 0x01,
    0xff, 0x85, 0x01, 0x09, 0x01, 0x75, 0x08, 0x95, 0x30, 0x91, 0x02, 0x85, 0x10, 0x09, 0x10, 0x75,
    0x08, 0x95, 0x30, 0x91, 0x02, 0x85, 0x11, 0x09, 0x11, 0x75, 0x08, 0x95, 0x30, 0x91, 0x02, 0x85,
    0x12, 0x09, 0x12, 0x75, 0x08, 0x95, 0x30, 0x91, 0x02, 0xc0,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SubcommandOutcome {
    pub reply: [u8; 48],
    pub mark_paired: bool,
}

/// Fill the standard 11-byte header shared by input reports `0x30` and `0x21`.
fn fill_standard_header(dst: &mut [u8], timer: u8, input: &ControllerInput) {
    let but1 = (u8::from(input.y) << 0)
        | (u8::from(input.x) << 1)
        | (u8::from(input.b) << 2)
        | (u8::from(input.a) << 3)
        | (u8::from(input.r) << 6)
        | (u8::from(input.zr) << 7);

    let but2 = (u8::from(input.minus) << 0)
        | (u8::from(input.plus) << 1)
        | (u8::from(input.rstick) << 2)
        | (u8::from(input.lstick) << 3)
        | (u8::from(input.home) << 4)
        | (u8::from(input.capture) << 5);

    let but3 = (u8::from(input.dpad_down) << 0)
        | (u8::from(input.dpad_up) << 1)
        | (u8::from(input.dpad_right) << 2)
        | (u8::from(input.dpad_left) << 3)
        | (u8::from(input.l) << 6)
        | (u8::from(input.zl) << 7);

    // Pro Controller report 0x30/0x21 expects Y inverted relative to UARTSwitchCon wire byte.
    let ly = if input.ly == 128 {
        128
    } else {
        255u8.wrapping_sub(input.ly)
    };
    let ry = if input.ry == 128 {
        128
    } else {
        255u8.wrapping_sub(input.ry)
    };

    dst[0] = timer;
    dst[1] = 0x8e;
    dst[2] = but1;
    dst[3] = but2;
    dst[4] = but3;
    dst[5] = (input.lx << 4) & 0xf0;
    dst[6] = (input.lx & 0xf0) >> 4;
    dst[7] = ly;
    dst[8] = (input.rx << 4) & 0xf0;
    dst[9] = (input.rx & 0xf0) >> 4;
    dst[10] = ry;
}

/// Encode a 48-byte Pro Controller input report (Report ID `0x30`).
pub fn encode_input_report_30(timer: u8, input: &ControllerInput) -> [u8; 48] {
    let mut report = [0u8; 48];
    fill_standard_header(&mut report, timer, input);
    report[11] = 0x80;
    report
}

/// Encode the 11-byte neutral keepalive report (Report ID `0x30`).
pub fn encode_dummy_report_30(timer: u8) -> [u8; 11] {
    let mut report = [0u8; 11];
    fill_standard_header(&mut report, timer, &ControllerInput::neutral());
    report
}

fn base_reply_21(timer: u8, input: &ControllerInput, ack: u8, subcmd: u8) -> [u8; 48] {
    let mut r = [0u8; 48];
    fill_standard_header(&mut r, timer, input);
    r[11] = 0x00;
    r[12] = ack;
    r[13] = subcmd;
    r
}

fn build_spi_reply(
    timer: u8,
    input: &ControllerInput,
    addr: u32,
    req_len: u8,
) -> [u8; 48] {
    let mut r = base_reply_21(timer, input, 0x90, 0x10);
    let addr_bytes = addr.to_le_bytes();
    r[14] = addr_bytes[0];
    r[15] = addr_bytes[1];
    r[16] = addr_bytes[2];
    r[17] = addr_bytes[3];

    let max_payload = 29usize;
    let clamped_len = (req_len as usize).min(max_payload);

    match addr {
        0x0000_6000 => {
            r[18] = 0x10;
            r[19..35].fill(0xff);
            r[35] = 0x00;
            r[36] = 0x00;
            r[37] = CONTROLLER_TYPE_PRO;
            r[38] = 0xa0;
        }
        0x0000_6020 => {
            r[18] = 0x18;
            r[19..43].fill(0xff);
        }
        0x0000_603d => {
            // Factory left/right analog stick calibration matching UARTSwitchCon 1.2.
            const CALIB: [u8; 25] = [
                0x00, 0x07, 0x70, 0x00, 0x08, 0x80, 0x00, 0x07, 0x70, 0x00, 0x08, 0x80, 0x00,
                0x07, 0x70, 0x00, 0x07, 0x70, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
            ];
            r[18] = CALIB.len() as u8;
            r[19..19 + CALIB.len()].copy_from_slice(&CALIB);
        }
        0x0000_6050 => {
            // Body (#232323), buttons (#ffffff), left grip (#951515), right grip (#151595).
            const COLORS: [u8; 13] = [
                0x23, 0x23, 0x23, 0xff, 0xff, 0xff, 0x95, 0x15, 0x15, 0x15, 0x15, 0x95, 0xff,
            ];
            r[18] = COLORS.len() as u8;
            r[19..19 + COLORS.len()].copy_from_slice(&COLORS);
        }
        0x0000_6080 => {
            r[18] = 0x18;
            r[19..43].fill(0xff);
        }
        0x0000_6098 => {
            r[18] = 0x12;
            r[19..37].fill(0xff);
        }
        0x0000_8010 => {
            r[18] = 0x18;
            r[19..43].fill(0xff);
        }
        _ => {
            r[18] = clamped_len as u8;
            r[19..19 + clamped_len].fill(0xff);
        }
    }

    r
}

/// Handle an incoming Bluetooth Classic HID output/interrupt report (`report_id == 0x01`).
/// Note: Bluedroid delivers `data` starting at the rumble byte (`data[9]` is the subcommand ID).
pub fn handle_output_report(
    bt_mac: [u8; 6],
    timer: u8,
    input: &ControllerInput,
    report_id: u8,
    data: &[u8],
) -> Option<SubcommandOutcome> {
    if report_id != 0x01 || data.len() < 10 {
        return None;
    }

    let subcmd = data[9];
    match subcmd {
        0x02 => {
            // REQUEST_DEVICE_INFO
            let mut r = base_reply_21(timer, input, 0x82, 0x02);
            r[14] = 0x04;
            r[15] = 0x00;
            r[16] = CONTROLLER_TYPE_PRO;
            r[17] = 0x02;
            r[18..24].copy_from_slice(&bt_mac);
            r[24] = 0x01;
            r[25] = 0x02; // Use colors from SPI flash.
            Some(SubcommandOutcome {
                reply: r,
                mark_paired: false,
            })
        }
        0x03 => Some(SubcommandOutcome {
            reply: base_reply_21(timer, input, 0x80, 0x03),
            mark_paired: false,
        }),
        0x04 => {
            let mut r = base_reply_21(timer, input, 0x83, 0x04);
            r[22] = 0x2c;
            r[23] = 0x01;
            r[24] = 0x2c;
            r[25] = 0x01;
            Some(SubcommandOutcome {
                reply: r,
                mark_paired: false,
            })
        }
        0x08 => Some(SubcommandOutcome {
            reply: base_reply_21(timer, input, 0x80, 0x08),
            mark_paired: false,
        }),
        0x10 => {
            if data.len() < 14 {
                return None;
            }
            let addr = u32::from_le_bytes([data[10], data[11], data[12], data[13]]);
            let req_len = data.get(14).copied().unwrap_or(0x10);
            Some(SubcommandOutcome {
                reply: build_spi_reply(timer, input, addr, req_len),
                mark_paired: false,
            })
        }
        0x21 => {
            let mut r = base_reply_21(timer, input, 0xa0, 0x21);
            r[14] = 0x01;
            r[18] = 0x03;
            r[20] = 0x05;
            r[21] = 0x01;
            r[46] = 0x7b;
            Some(SubcommandOutcome {
                reply: r,
                mark_paired: true,
            })
        }
        0x22 => Some(SubcommandOutcome {
            reply: base_reply_21(timer, input, 0x80, 0x22),
            mark_paired: false,
        }),
        0x30 => Some(SubcommandOutcome {
            reply: base_reply_21(timer, input, 0x80, 0x30),
            mark_paired: true,
        }),
        0x40 => Some(SubcommandOutcome {
            reply: base_reply_21(timer, input, 0x80, 0x40),
            mark_paired: false,
        }),
        0x48 => Some(SubcommandOutcome {
            reply: base_reply_21(timer, input, 0x80, 0x48),
            mark_paired: false,
        }),
        _ => None,
    }
}
