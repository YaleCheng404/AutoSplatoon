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
        let mut lo = 0u16;
        if input.a {
            lo |= S2_BTN_A;
        }
        if input.b {
            lo |= S2_BTN_B;
        }
        if input.x {
            lo |= S2_BTN_X;
        }
        if input.y {
            lo |= S2_BTN_Y;
        }
        if input.l {
            lo |= S2_BTN_L;
        }
        if input.r {
            lo |= S2_BTN_R;
        }
        if input.zl {
            lo |= S2_BTN_ZL;
        }
        if input.zr {
            lo |= S2_BTN_ZR;
        }
        if input.minus {
            lo |= S2_BTN_MINUS;
        }
        if input.plus {
            lo |= S2_BTN_PLUS;
        }
        if input.lstick {
            lo |= S2_BTN_LSTICK;
        }
        if input.rstick {
            lo |= S2_BTN_RSTICK;
        }
        if input.home {
            lo |= S2_BTN_HOME;
        }
        if input.capture {
            lo |= S2_BTN_CAPTURE;
        }

        let mut hi = 0u8;
        if input.dpad_up {
            hi |= S2_DPAD_UP;
        }
        if input.dpad_down {
            hi |= S2_DPAD_DOWN;
        }
        if input.dpad_left {
            hi |= S2_DPAD_LEFT;
        }
        if input.dpad_right {
            hi |= S2_DPAD_RIGHT;
        }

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
