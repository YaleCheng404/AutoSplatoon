//! AutoSplatoon ESP32-S3 firmware: Nintendo Switch 2 Pro Controller over native BLE (espp/switch2_pro).
//! Listens simultaneously on UART0 (19200 baud) and native USB Serial/JTAG for UARTSwitchCon 1.2 framing.

use autosplatoon_protocol::switch2_pro::Switch2InputState;
use autosplatoon_protocol::{ControllerInput, UartSession, UartStep, BAUD_RATE, RESP_USB_ACK};
use esp_idf_sys as sys;
use std::ptr;
use std::time::{Duration, Instant};

const UART_PORT: sys::uart_port_t = sys::uart_port_t_UART_NUM_0;
const BOOT_GPIO: sys::gpio_num_t = sys::gpio_num_t_GPIO_NUM_0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum SerialChannel {
    Uart0,
    UsbSerialJtag,
}

fn uart_init() {
    let cfg = sys::uart_config_t {
        baud_rate: BAUD_RATE as i32,
        data_bits: sys::uart_word_length_t_UART_DATA_8_BITS,
        parity: sys::uart_parity_t_UART_PARITY_DISABLE,
        stop_bits: sys::uart_stop_bits_t_UART_STOP_BITS_1,
        flow_ctrl: sys::uart_hw_flowcontrol_t_UART_HW_FLOWCTRL_DISABLE,
        rx_flow_ctrl_thresh: 0,
        source_clk: sys::soc_periph_uart_clk_src_legacy_t_UART_SCLK_DEFAULT,
        flags: sys::uart_config_t__bindgen_ty_1::default(),
    };
    unsafe {
        sys::uart_param_config(UART_PORT, &cfg);
        sys::uart_set_pin(
            UART_PORT,
            sys::UART_PIN_NO_CHANGE,
            sys::UART_PIN_NO_CHANGE,
            sys::UART_PIN_NO_CHANGE,
            sys::UART_PIN_NO_CHANGE,
        );
        sys::uart_driver_install(UART_PORT, 512, 512, 0, ptr::null_mut(), 0);
    }
}

fn usb_jtag_init() {
    let mut cfg = sys::usb_serial_jtag_driver_config_t {
        tx_buffer_size: 512,
        rx_buffer_size: 512,
    };
    unsafe {
        let _ = sys::usb_serial_jtag_driver_install(&mut cfg);
    }
}

fn boot_button_init() {
    let cfg = sys::gpio_config_t {
        pin_bit_mask: 1u64 << (BOOT_GPIO as u32),
        mode: sys::gpio_mode_t_GPIO_MODE_INPUT,
        pull_up_en: sys::gpio_pullup_t_GPIO_PULLUP_ENABLE,
        pull_down_en: sys::gpio_pulldown_t_GPIO_PULLDOWN_DISABLE,
        intr_type: sys::gpio_int_type_t_GPIO_INTR_DISABLE,
    };
    unsafe {
        sys::gpio_config(&cfg);
    }
}

fn write_byte(channel: SerialChannel, byte: u8) {
    let b = [byte];
    unsafe {
        match channel {
            SerialChannel::Uart0 => {
                sys::uart_write_bytes(UART_PORT, b.as_ptr().cast(), 1);
            }
            SerialChannel::UsbSerialJtag => {
                let _ = sys::usb_serial_jtag_write_bytes(b.as_ptr().cast(), 1, 0);
            }
        }
    }
}

fn apply_input(input: &ControllerInput) {
    let mapped = Switch2InputState::from_controller_input(input);
    let c_input = sys::s2_input_t {
        buttons_lo: mapped.buttons_lo,
        buttons_hi: mapped.buttons_hi,
        lx: mapped.lx,
        ly: mapped.ly,
        rx: mapped.rx,
        ry: mapped.ry,
    };
    unsafe {
        sys::s2_pro_set_input(&c_input);
        if input.home && !sys::s2_pro_is_connected() && sys::s2_pro_is_paired() {
            let _ = sys::s2_pro_wake_console();
        }
    }
}

fn main() {
    sys::link_patches();
    uart_init();
    usb_jtag_init();
    boot_button_init();

    unsafe {
        assert!(
            sys::s2_pro_init(c"Pro Controller".as_ptr()),
            "Failed to initialize Switch2Pro BLE driver"
        );
    }

    let mut session = UartSession::new();
    let mut active_channel = SerialChannel::Uart0;
    let mut rx_buf = [0u8; 64];
    let mut last_rx = Instant::now();
    let mut last_ack = Instant::now();
    let mut pressed_since: Option<Instant> = None;
    let mut cleared_this_hold = false;

    loop {
        let mut got_bytes = false;

        let ulen = unsafe {
            sys::uart_read_bytes(UART_PORT, rx_buf.as_mut_ptr().cast(), rx_buf.len() as u32, 0)
        };
        if ulen > 0 {
            got_bytes = true;
            active_channel = SerialChannel::Uart0;
            process_rx(&mut session, active_channel, &rx_buf[..ulen as usize]);
        }

        let jlen = unsafe {
            sys::usb_serial_jtag_read_bytes(
                rx_buf.as_mut_ptr().cast(),
                rx_buf.len() as u32,
                0,
            )
        };
        if jlen > 0 {
            got_bytes = true;
            active_channel = SerialChannel::UsbSerialJtag;
            process_rx(&mut session, active_channel, &rx_buf[..jlen as usize]);
        }

        if got_bytes {
            last_rx = Instant::now();
        } else if session.has_partial_frame() && last_rx.elapsed() >= Duration::from_millis(40) {
            if let UartStep::Resynced { reply } = session.on_rx_idle_gap() {
                apply_input(&ControllerInput::neutral());
                write_byte(active_channel, reply);
            }
        }

        if last_ack.elapsed() >= Duration::from_millis(15) {
            last_ack = Instant::now();
            if session.is_synced() && unsafe { sys::s2_pro_is_streaming() } {
                write_byte(active_channel, RESP_USB_ACK);
            }
        }

        // BOOT button (GPIO 0):
        // - Hold >= 3s: clear NVS bond and enter fresh Switch 2 discovery advertising.
        // - Short press (< 1s) while bonded & disconnected: send wake advertisement.
        let low = unsafe { sys::gpio_get_level(BOOT_GPIO) == 0 };
        if low {
            let start = *pressed_since.get_or_insert_with(Instant::now);
            if !cleared_this_hold && start.elapsed() >= Duration::from_secs(3) {
                cleared_this_hold = true;
                unsafe {
                    let _ = sys::s2_pro_clear_bond();
                }
            }
        } else if let Some(start) = pressed_since.take() {
            if !cleared_this_hold && start.elapsed() < Duration::from_secs(1) {
                unsafe {
                    if sys::s2_pro_is_paired() && !sys::s2_pro_is_connected() {
                        let _ = sys::s2_pro_wake_console();
                    }
                }
            }
            cleared_this_hold = false;
        }

        std::thread::sleep(Duration::from_millis(5));
    }
}

fn process_rx(session: &mut UartSession, channel: SerialChannel, bytes: &[u8]) {
    for &byte in bytes {
        match session.feed_byte(byte) {
            UartStep::None => {}
            UartStep::Reply(r) => write_byte(channel, r),
            UartStep::Input(inp) => apply_input(&inp),
            UartStep::Resynced { reply } => {
                apply_input(&ControllerInput::neutral());
                write_byte(channel, reply);
            }
        }
    }
}
