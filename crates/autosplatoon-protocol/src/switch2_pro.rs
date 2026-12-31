//! C-ABI input snapshot passed from Rust into the `espp/switch2_pro` BLE driver.

use crate::wire::ControllerInput;

pub const S2_BTN_A: u16 = 1 << 0;
pub const S2_BTN_B: u16 = 1 << 1;
pub const S2_BTN_X: u16 = 1 << 2;
pub const S2_BTN_Y: u16 = 1 << 3;
pub const S2_BTN_L: u16 = 1 << 4;
pub const S2_BTN_R: u16 = 1 << 5;
pub const S2_BTN_ZL: u16 = 1 << 6;
pub const S2_BTN_ZR: u16 = 1 << 7;
pub const S2_BTN_MINUS: u16 = 1 << 8;
pub const S2_BTN_PLUS: u16 = 1 << 9;
pub const S2_BTN_LSTICK: u16 = 1 << 10;
pub const S2_BTN_RSTICK: u16 = 1 << 11;
pub const S2_BTN_HOME: u16 = 1 << 12;
pub const S2_BTN_CAPTURE: u16 = 1 << 13;

pub const S2_DPAD_UP: u8 = 1 << 0;
pub const S2_DPAD_DOWN: u8 = 1 << 1;
pub const S2_DPAD_LEFT: u8 = 1 << 2;
pub const S2_DPAD_RIGHT: u8 = 1 << 3;

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Switch2InputState {
    pub buttons_lo: u16,
    pub buttons_hi: u8,
    pub lx: f32,
    pub ly: f32,
    pub rx: f32,
    pub ry: f32,
}

fn axis_x(raw: u8) -> f32 {
    if raw == 128 {
        0.0
    } else if raw < 128 {
        (raw as f32 - 128.0) / 128.0
    } else {
        (raw as f32 - 128.0) / 127.0
    }
}

fn axis_y(raw: u8) -> f32 {
    // Wire Y is 0 = up, 128 = center, 255 = down.
    // `espp::switch2::Pro2InputReport` expects +1.0 = up, -1.0 = down.
    -axis_x(raw)
}

impl Switch2InputState {
    pub fn from_controller_input(input: &ControllerInput) -> Self {
        let lo = u16::from(input.a)
            | (u16::from(input.b) << 1)
            | (u16::from(input.x) << 2)
            | (u16::from(input.y) << 3)
            | (u16::from(input.l) << 4)
            | (u16::from(input.r) << 5)
            | (u16::from(input.zl) << 6)
            | (u16::from(input.zr) << 7)
            | (u16::from(input.minus) << 8)
            | (u16::from(input.plus) << 9)
            | (u16::from(input.lstick) << 10)
            | (u16::from(input.rstick) << 11)
            | (u16::from(input.home) << 12)
            | (u16::from(input.capture) << 13);
        let hi = u8::from(input.dpad_up)
            | (u8::from(input.dpad_down) << 1)
            | (u8::from(input.dpad_left) << 2)
            | (u8::from(input.dpad_right) << 3);

        Self {
            buttons_lo: lo,
            buttons_hi: hi,
            lx: axis_x(input.lx),
            ly: axis_y(input.ly),
            rx: axis_x(input.rx),
            ry: axis_y(input.ry),
        }
    }
}
