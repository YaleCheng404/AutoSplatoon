//! AutoSplatoon classic ESP32 firmware: Nintendo Switch Pro Controller over Bluetooth Classic (BR/EDR).
//! Shares wire framing, Chocolate/Vanilla handshake, and HID report encoders with `autosplatoon-protocol`.

use autosplatoon_protocol::switch1_pro::{
    encode_dummy_report_30, encode_input_report_30, handle_output_report, HID_DESCRIPTOR,
};
use autosplatoon_protocol::{ControllerInput, UartSession, UartStep, BAUD_RATE, RESP_USB_ACK};
use esp_idf_sys as sys;
use std::ffi::CString;
use std::ptr;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const UART_PORT: sys::uart_port_t = sys::uart_port_t_UART_NUM_0;
const BOOT_GPIO: sys::gpio_num_t = sys::gpio_num_t_GPIO_NUM_0;
const NVS_NAMESPACE: &str = "autosplatoon";
const NVS_KEY_MAC: &str = "bt_mac";
const NVS_KEY_PEER: &str = "peer_bda";

static CURRENT_INPUT: Mutex<ControllerInput> = Mutex::new(ControllerInput::neutral());
static UART_SYNCED: AtomicBool = AtomicBool::new(false);
static BT_CONNECTED: AtomicBool = AtomicBool::new(false);
static BT_PAIRED: AtomicBool = AtomicBool::new(false);
static HOST_STOPPED: AtomicBool = AtomicBool::new(false);
static REPORT_TIMER: AtomicU8 = AtomicU8::new(0);
static BT_MAC: Mutex<[u8; 6]> = Mutex::new([0xd4, 0xf0, 0x57, 0x10, 0x20, 0x30]);

fn nvs_init() {
    unsafe {
        let mut ret = sys::nvs_flash_init();
        if ret == sys::ESP_ERR_NVS_NO_FREE_PAGES || ret == sys::ESP_ERR_NVS_NEW_VERSION_FOUND {
            let _ = sys::nvs_flash_erase();
            ret = sys::nvs_flash_init();
        }
        assert_eq!(ret, sys::ESP_OK, "nvs_flash_init failed: {ret}");
    }
}

fn nvs_read_6(key: &str) -> Option<[u8; 6]> {
    let ns = CString::new(NVS_NAMESPACE).ok()?;
    let k = CString::new(key).ok()?;
    let mut handle: sys::nvs_handle_t = 0;
    unsafe {
        if sys::nvs_open(ns.as_ptr(), sys::nvs_open_mode_t_NVS_READONLY, &mut handle) != sys::ESP_OK
        {
            return None;
        }
        let mut buf = [0u8; 6];
        let mut len = buf.len();
        let err = sys::nvs_get_blob(handle, k.as_ptr(), buf.as_mut_ptr().cast(), &mut len);
        sys::nvs_close(handle);
        if err == sys::ESP_OK && len == 6 {
            Some(buf)
        } else {
            None
        }
    }
}

fn nvs_write_6(key: &str, value: &[u8; 6]) {
    let (Ok(ns), Ok(k)) = (CString::new(NVS_NAMESPACE), CString::new(key)) else {
        return;
    };
    let mut handle: sys::nvs_handle_t = 0;
    unsafe {
        if sys::nvs_open(ns.as_ptr(), sys::nvs_open_mode_t_NVS_READWRITE, &mut handle) != sys::ESP_OK
        {
            return;
        }
        let _ = sys::nvs_set_blob(handle, k.as_ptr(), value.as_ptr().cast(), value.len());
        let _ = sys::nvs_commit(handle);
        sys::nvs_close(handle);
    }
}

fn nvs_erase_key(key: &str) {
    let (Ok(ns), Ok(k)) = (CString::new(NVS_NAMESPACE), CString::new(key)) else {
        return;
    };
    let mut handle: sys::nvs_handle_t = 0;
    unsafe {
        if sys::nvs_open(ns.as_ptr(), sys::nvs_open_mode_t_NVS_READWRITE, &mut handle) != sys::ESP_OK
        {
            return;
        }
        let _ = sys::nvs_erase_key(handle, k.as_ptr());
        let _ = sys::nvs_commit(handle);
        sys::nvs_close(handle);
    }
}

fn generate_nintendo_mac() -> [u8; 6] {
    let mut mac = [0xd4, 0xf0, 0x57, 0, 0, 0];
    unsafe {
        let r = sys::esp_random();
        mac[3] = (r & 0xff) as u8;
        mac[4] = ((r >> 8) & 0xff) as u8;
        // Keep unicast + Nintendo OUI range and reserve low 2 bits for ESP_MAC_BT (+2).
        mac[5] = ((r >> 16) as u8) & 0xfc;
    }
    mac
}

fn load_or_create_bt_mac() -> [u8; 6] {
    if let Some(saved) = nvs_read_6(NVS_KEY_MAC) {
        return saved;
    }
    let generated = generate_nintendo_mac();
    nvs_write_6(NVS_KEY_MAC, &generated);
    generated
}

fn uart_write_byte(byte: u8) {
    unsafe {
        let b = [byte];
        sys::uart_write_bytes(UART_PORT, b.as_ptr().cast(), 1);
    }
}

fn uart_init() {
    let mut cfg: sys::uart_config_t = unsafe { std::mem::zeroed() };
    cfg.baud_rate = BAUD_RATE as i32;
    cfg.data_bits = sys::uart_word_length_t_UART_DATA_8_BITS;
    cfg.parity = sys::uart_parity_t_UART_PARITY_DISABLE;
    cfg.stop_bits = sys::uart_stop_bits_t_UART_STOP_BITS_1;
    cfg.flow_ctrl = sys::uart_hw_flowcontrol_t_UART_HW_FLOWCTRL_DISABLE;
    unsafe {
        assert_eq!(
            sys::uart_driver_install(UART_PORT, 512, 512, 0, ptr::null_mut(), 0),
            sys::ESP_OK
        );
        assert_eq!(sys::uart_param_config(UART_PORT, &cfg), sys::ESP_OK);
        assert_eq!(
            sys::uart_set_pin(
                UART_PORT,
                1,
                3,
                sys::UART_PIN_NO_CHANGE,
                sys::UART_PIN_NO_CHANGE,
            ),
            sys::ESP_OK
        );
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

fn make_pro_cod() -> sys::esp_bt_cod_t {
    let mut cod = sys::esp_bt_cod_t::default();
    cod.set_minor(2);
    cod.set_major(5);
    cod.set_service(1);
    cod
}

fn clear_bonds_and_restart() -> ! {
    unsafe {
        let _ = sys::esp_bt_hid_device_virtual_cable_unplug();
    }
    std::thread::sleep(Duration::from_millis(250));
    unsafe {
        let _ = sys::esp_bt_hid_device_disconnect();
        let mut dev_num = sys::esp_bt_gap_get_bond_device_num();
        if dev_num > 0 {
            let mut list = vec![[0u8; 6]; dev_num as usize];
            if sys::esp_bt_gap_get_bond_device_list(&mut dev_num, list.as_mut_ptr()) == sys::ESP_OK
            {
                for bda in list.iter_mut().take(dev_num as usize) {
                    let _ = sys::esp_bt_gap_remove_bond_device(bda.as_mut_ptr());
                }
            }
        }
    }
    nvs_erase_key(NVS_KEY_PEER);
    let next_mac = generate_nintendo_mac();
    nvs_write_6(NVS_KEY_MAC, &next_mac);
    std::thread::sleep(Duration::from_millis(120));
    unsafe {
        sys::esp_restart();
    }
}

fn next_timer() -> u8 {
    REPORT_TIMER.fetch_add(1, Ordering::Relaxed)
}

unsafe extern "C" fn bt_gap_cb(
    event: sys::esp_bt_gap_cb_event_t,
    param: *mut sys::esp_bt_gap_cb_param_t,
) {
    if param.is_null() {
        return;
    }
    match event {
        sys::esp_bt_gap_cb_event_t_ESP_BT_GAP_CFM_REQ_EVT => {
            let bda = (*param).cfm_req.bda.as_mut_ptr();
            let _ = sys::esp_bt_gap_ssp_confirm_reply(bda, true);
        }
        sys::esp_bt_gap_cb_event_t_ESP_BT_GAP_PIN_REQ_EVT => {
            let bda = (*param).pin_req.bda.as_mut_ptr();
            let mut pin: sys::esp_bt_pin_code_t = [0; 16];
            pin[..4].copy_from_slice(b"0000");
            let _ = sys::esp_bt_gap_pin_reply(bda, true, 4, pin.as_mut_ptr());
        }
        sys::esp_bt_gap_cb_event_t_ESP_BT_GAP_AUTH_CMPL_EVT => {
            if (*param).auth_cmpl.stat == sys::esp_bt_status_t_ESP_BT_STATUS_SUCCESS {
                let mut bda = (*param).auth_cmpl.bda;
                nvs_write_6(NVS_KEY_PEER, &bda);
                let _ = sys::esp_bt_hid_device_connect(bda.as_mut_ptr());
            }
        }
        _ => {}
    }
}

static mut HID_APP_PARAM: sys::esp_hidd_app_param_t = sys::esp_hidd_app_param_t {
    name: ptr::null(),
    description: ptr::null(),
    provider: ptr::null(),
    subclass: sys::ESP_HID_CLASS_GPD as u8,
    desc_list: ptr::null_mut(),
    desc_list_len: 0,
};
static mut HID_DESC_COPY: [u8; 170] = HID_DESCRIPTOR;
static mut HID_QOS: sys::esp_hidd_qos_param_t = sys::esp_hidd_qos_param_t {
    service_type: 0,
    token_rate: 0,
    token_bucket_size: 0,
    peak_bandwidth: 0,
    access_latency: 0,
    delay_variation: 0,
};

unsafe fn handle_hid_output(report_id: u8, data_ptr: *const u8, len: usize) {
    if data_ptr.is_null() || len == 0 {
        return;
    }
    let slice = std::slice::from_raw_parts(data_ptr, len);
    let mac = *BT_MAC.lock().unwrap();
    let inp = *CURRENT_INPUT.lock().unwrap();
    if let Some(mut outcome) = handle_output_report(mac, next_timer(), &inp, report_id, slice) {
        if outcome.host_stopped {
            HOST_STOPPED.store(true, Ordering::Release);
        }
        let _ = sys::esp_bt_hid_device_send_report(
            sys::esp_hidd_report_type_t_ESP_HIDD_REPORT_TYPE_INTRDATA,
            0x21,
            outcome.reply.len() as u16,
            outcome.reply.as_mut_ptr(),
        );
        if outcome.mark_paired {
            BT_PAIRED.store(true, Ordering::Release);
        }
    }
}

unsafe extern "C" fn hidd_cb(
    event: sys::esp_hidd_cb_event_t,
    param: *mut sys::esp_hidd_cb_param_t,
) {
    if param.is_null() {
        return;
    }
    match event {
        sys::esp_hidd_cb_event_t_ESP_HIDD_INIT_EVT => {
            if (*param).init.status == sys::esp_hidd_status_t_ESP_HIDD_SUCCESS {
                HID_APP_PARAM.name = c"Wireless Gamepad".as_ptr();
                HID_APP_PARAM.description = c"Gamepad".as_ptr();
                HID_APP_PARAM.provider = c"Nintendo".as_ptr();
                HID_APP_PARAM.subclass = sys::ESP_HID_CLASS_GPD as u8;
                HID_APP_PARAM.desc_list = ptr::addr_of_mut!(HID_DESC_COPY).cast();
                HID_APP_PARAM.desc_list_len = HID_DESCRIPTOR.len() as i32;
                let _ = sys::esp_bt_hid_device_register_app(
                    ptr::addr_of_mut!(HID_APP_PARAM),
                    ptr::addr_of_mut!(HID_QOS),
                    ptr::addr_of_mut!(HID_QOS),
                );
            }
        }
        sys::esp_hidd_cb_event_t_ESP_HIDD_REGISTER_APP_EVT => {
            if (*param).register_app.status == sys::esp_hidd_status_t_ESP_HIDD_SUCCESS {
                let _ = sys::esp_bt_gap_set_device_name(c"Pro Controller".as_ptr());
                let _ = sys::esp_bt_gap_set_cod(
                    make_pro_cod(),
                    sys::esp_bt_cod_mode_t_ESP_BT_INIT_COD,
                );
                let _ = sys::esp_bt_gap_set_scan_mode(
                    sys::esp_bt_connection_mode_t_ESP_BT_CONNECTABLE,
                    sys::esp_bt_discovery_mode_t_ESP_BT_GENERAL_DISCOVERABLE,
                );
                // Reconnect automatically if a previously paired Switch BDA is stored in NVS.
                if let Some(mut peer) = nvs_read_6(NVS_KEY_PEER) {
                    let _ = sys::esp_bt_hid_device_connect(peer.as_mut_ptr());
                }
            }
        }
        sys::esp_hidd_cb_event_t_ESP_HIDD_OPEN_EVT => {
            let open = (*param).open;
            if open.conn_status == sys::esp_hidd_connection_state_t_ESP_HIDD_CONN_STATE_CONNECTED {
                HOST_STOPPED.store(false, Ordering::Release);
                nvs_write_6(NVS_KEY_PEER, &open.bd_addr);
                BT_CONNECTED.store(true, Ordering::Release);
                let _ = sys::esp_bt_gap_set_scan_mode(
                    sys::esp_bt_connection_mode_t_ESP_BT_NON_CONNECTABLE,
                    sys::esp_bt_discovery_mode_t_ESP_BT_NON_DISCOVERABLE,
                );
            }
        }
        sys::esp_hidd_cb_event_t_ESP_HIDD_CLOSE_EVT => {
            BT_CONNECTED.store(false, Ordering::Release);
            BT_PAIRED.store(false, Ordering::Release);
            HOST_STOPPED.store(false, Ordering::Release);
            let _ = sys::esp_bt_gap_set_scan_mode(
                sys::esp_bt_connection_mode_t_ESP_BT_CONNECTABLE,
                sys::esp_bt_discovery_mode_t_ESP_BT_GENERAL_DISCOVERABLE,
            );
        }
        sys::esp_hidd_cb_event_t_ESP_HIDD_INTR_DATA_EVT => {
            let intr = (*param).intr_data;
            handle_hid_output(intr.report_id, intr.data, intr.len as usize);
        }
        sys::esp_hidd_cb_event_t_ESP_HIDD_SET_REPORT_EVT => {
            let set_rep = (*param).set_report;
            if set_rep.report_type == sys::esp_hidd_report_type_t_ESP_HIDD_REPORT_TYPE_OUTPUT {
                let _ = sys::esp_bt_hid_device_report_error(0);
                handle_hid_output(set_rep.report_id, set_rep.data, set_rep.len as usize);
            }
        }
        _ => {}
    }
}

fn bt_init(base_mac: [u8; 6]) {
    unsafe {
        let _ = sys::esp_base_mac_addr_set(base_mac.as_ptr());
        let mut actual = [0u8; 6];
        if sys::esp_read_mac(actual.as_mut_ptr(), sys::esp_mac_type_t_ESP_MAC_BT) == sys::ESP_OK {
            *BT_MAC.lock().unwrap() = actual;
        }
        let _ = sys::esp_bt_controller_mem_release(sys::esp_bt_mode_t_ESP_BT_MODE_BLE);

        let mut cfg = sys::autosplatoon_bt_controller_config_default();
        assert_eq!(sys::esp_bt_controller_init(&mut cfg), sys::ESP_OK);
        assert_eq!(
            sys::esp_bt_controller_enable(sys::esp_bt_mode_t_ESP_BT_MODE_CLASSIC_BT),
            sys::ESP_OK
        );
        assert_eq!(sys::esp_bluedroid_init(), sys::ESP_OK);
        assert_eq!(sys::esp_bluedroid_enable(), sys::ESP_OK);

        let _ = sys::esp_bt_gap_set_cod(make_pro_cod(), sys::esp_bt_cod_mode_t_ESP_BT_INIT_COD);
        let mut iocap: sys::esp_bt_io_cap_t = sys::ESP_BT_IO_CAP_NONE as u8;
        let _ = sys::esp_bt_gap_set_security_param(
            sys::esp_bt_sp_param_t_ESP_BT_SP_IOCAP_MODE,
            ptr::addr_of_mut!(iocap).cast(),
            std::mem::size_of::<sys::esp_bt_io_cap_t>() as u8,
        );
        let _ = sys::esp_bt_gap_set_device_name(c"Pro Controller".as_ptr());

        let _ = sys::esp_bt_gap_register_callback(Some(bt_gap_cb));
        assert_eq!(sys::autosplatoon_sdp_init(), sys::ESP_OK);
        let _ = sys::esp_bt_hid_device_register_callback(Some(hidd_cb));
        let _ = sys::esp_bt_hid_device_init();
    }
}

fn spawn_uart_task() {
    std::thread::Builder::new()
        .name("uart".into())
        .stack_size(4096)
        .spawn(|| {
            let mut session = UartSession::new();
            let mut rx_buf = [0u8; 64];
            let mut last_rx = Instant::now();

            loop {
                let len = unsafe {
                    sys::uart_read_bytes(
                        UART_PORT,
                        rx_buf.as_mut_ptr().cast(),
                        rx_buf.len() as u32,
                        10,
                    )
                };
                if len > 0 {
                    last_rx = Instant::now();
                    for &byte in &rx_buf[..len as usize] {
                        match session.feed_byte(byte) {
                            UartStep::None => {}
                            UartStep::Reply(r) => uart_write_byte(r),
                            UartStep::Input(inp) => {
                                *CURRENT_INPUT.lock().unwrap() = inp;
                            }
                            UartStep::Resynced { reply } => {
                                *CURRENT_INPUT.lock().unwrap() = ControllerInput::neutral();
                                uart_write_byte(reply);
                            }
                        }
                    }
                    UART_SYNCED.store(session.is_synced(), Ordering::Release);
                } else if session.has_partial_frame()
                    && last_rx.elapsed() >= Duration::from_millis(40)
                {
                    if let UartStep::Resynced { reply } = session.on_rx_idle_gap() {
                        *CURRENT_INPUT.lock().unwrap() = ControllerInput::neutral();
                        uart_write_byte(reply);
                        UART_SYNCED.store(session.is_synced(), Ordering::Release);
                    }
                }
            }
        })
        .expect("spawn uart task");
}

fn spawn_hid_task() {
    std::thread::Builder::new()
        .name("hid".into())
        .stack_size(4096)
        .spawn(|| loop {
            if BT_CONNECTED.load(Ordering::Acquire) && !HOST_STOPPED.load(Ordering::Acquire) {
                let synced = UART_SYNCED.load(Ordering::Acquire);
                let paired = BT_PAIRED.load(Ordering::Acquire);
                if synced {
                    let inp = *CURRENT_INPUT.lock().unwrap();
                    let mut rep = encode_input_report_30(next_timer(), &inp);
                    unsafe {
                        let _ = sys::esp_bt_hid_device_send_report(
                            sys::esp_hidd_report_type_t_ESP_HIDD_REPORT_TYPE_INTRDATA,
                            0x30,
                            rep.len() as u16,
                            rep.as_mut_ptr(),
                        );
                    }
                    if paired || BT_CONNECTED.load(Ordering::Acquire) {
                        uart_write_byte(RESP_USB_ACK);
                    }
                    std::thread::sleep(Duration::from_millis(15));
                } else {
                    let mut dummy = encode_dummy_report_30(next_timer());
                    unsafe {
                        let _ = sys::esp_bt_hid_device_send_report(
                            sys::esp_hidd_report_type_t_ESP_HIDD_REPORT_TYPE_INTRDATA,
                            0x30,
                            dummy.len() as u16,
                            dummy.as_mut_ptr(),
                        );
                    }
                    std::thread::sleep(Duration::from_millis(100));
                }
            } else {
                std::thread::sleep(Duration::from_millis(50));
            }
        })
        .expect("spawn hid task");
}

fn main() {
    sys::link_patches();
    nvs_init();
    uart_init();
    boot_button_init();
    spawn_uart_task();

    let base_mac = load_or_create_bt_mac();
    *BT_MAC.lock().unwrap() = base_mac;
    bt_init(base_mac);

    spawn_hid_task();

    // Monitor BOOT (GPIO 0): hold for 3 seconds to clear Bluetooth bonds & rotate MAC.
    let mut pressed_since: Option<Instant> = None;
    loop {
        let low = unsafe { sys::gpio_get_level(BOOT_GPIO) == 0 };
        if low {
            let start = *pressed_since.get_or_insert_with(Instant::now);
            if start.elapsed() >= Duration::from_secs(3) {
                clear_bonds_and_restart();
            }
        } else {
            pressed_since = None;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}
