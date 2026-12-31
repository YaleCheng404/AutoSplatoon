use autosplatoon_protocol::switch1_pro::{
    encode_dummy_report_30, encode_input_report_30, handle_output_report, HID_DESCRIPTOR,
};
use autosplatoon_protocol::switch2_pro::{
    Switch2InputState, S2_BTN_A, S2_BTN_CAPTURE, S2_BTN_HOME, S2_BTN_L, S2_BTN_MINUS, S2_BTN_R,
    S2_DPAD_LEFT, S2_DPAD_UP,
};
use autosplatoon_protocol::{
    controller_packet, verify_packet, ControllerInput, SyncState, UartSession, UartStep, BTN_A,
    BTN_B, BTN_CAPTURE, BTN_HOME, BTN_L, BTN_LCLICK, BTN_MINUS, BTN_PLUS, BTN_R, BTN_RCLICK,
    BTN_X, BTN_Y, BTN_ZL, BTN_ZR, DPAD_D, DPAD_L, DPAD_R, DPAD_U, NO_INPUT, RESP_CHOCO_1,
    RESP_CHOCO_OK, RESP_SYNC_1, RESP_SYNC_OK, RESP_SYNC_START, RESP_UPDATE_NACK,
};

fn decode_packet(pkt: [u8; 9]) -> ControllerInput {
    assert!(verify_packet(&pkt));
    ControllerInput::from_chocolate_frame(&[
        pkt[0], pkt[1], pkt[2], pkt[3], pkt[4], pkt[5], pkt[6], pkt[7],
    ])
}

#[test]
fn wire_roundtrip_covers_buttons_dpad_and_neutral() {
    let neutral = decode_packet(controller_packet(NO_INPUT));
    assert_eq!(neutral, ControllerInput::neutral());

    type ButtonCheck = (u64, fn(&ControllerInput) -> bool);
    let cases: [ButtonCheck; 18] = [
        (BTN_A, |i: &ControllerInput| i.a),
        (BTN_B, |i: &ControllerInput| i.b),
        (BTN_X, |i: &ControllerInput| i.x),
        (BTN_Y, |i: &ControllerInput| i.y),
        (BTN_L, |i: &ControllerInput| i.l),
        (BTN_R, |i: &ControllerInput| i.r),
        (BTN_ZL, |i: &ControllerInput| i.zl),
        (BTN_ZR, |i: &ControllerInput| i.zr),
        (BTN_MINUS, |i: &ControllerInput| i.minus),
        (BTN_PLUS, |i: &ControllerInput| i.plus),
        (BTN_LCLICK, |i: &ControllerInput| i.lstick),
        (BTN_RCLICK, |i: &ControllerInput| i.rstick),
        (BTN_HOME, |i: &ControllerInput| i.home),
        (BTN_CAPTURE, |i: &ControllerInput| i.capture),
        (DPAD_U, |i: &ControllerInput| i.dpad_up),
        (DPAD_D, |i: &ControllerInput| i.dpad_down),
        (DPAD_L, |i: &ControllerInput| i.dpad_left),
        (DPAD_R, |i: &ControllerInput| i.dpad_right),
    ];
    for (mask, pred) in cases {
        let decoded = decode_packet(controller_packet(mask));
        assert!(pred(&decoded), "bitmask {mask:#x} did not decode properly");
    }

    let diag = decode_packet(controller_packet(DPAD_U | DPAD_R | BTN_L | BTN_R));
    assert!(diag.dpad_up && diag.dpad_right && diag.l && diag.r);
    assert!(!diag.dpad_down && !diag.dpad_left);
}

#[test]
fn chocolate_handshake_handles_ten_ff_burst_and_streaming() {
    let mut s = UartSession::new();
    for _ in 0..10 {
        assert_eq!(s.feed_byte(0xff), UartStep::Reply(RESP_SYNC_START));
    }
    assert_eq!(s.state(), SyncState::SyncStart);
    assert_eq!(s.feed_byte(0x44), UartStep::Reply(RESP_CHOCO_1));
    assert_eq!(s.feed_byte(0xee), UartStep::Reply(RESP_CHOCO_OK));
    assert_eq!(s.state(), SyncState::SyncedChocolate);

    // Feed two concatenated 9-byte packets byte by byte.
    let p1 = controller_packet(BTN_A | DPAD_R);
    let p2 = controller_packet(NO_INPUT);
    let mut out = Vec::new();
    for &b in p1.iter().chain(p2.iter()) {
        let step = s.feed_byte(b);
        if step != UartStep::None {
            out.push(step);
        }
    }
    assert_eq!(out.len(), 2);
    assert_eq!(out[0], UartStep::Input(decode_packet(p1)));
    assert_eq!(out[1], UartStep::Input(ControllerInput::neutral()));
}

#[test]
fn vanilla_handshake_maps_dpad_to_left_stick() {
    let mut s = UartSession::new();
    assert_eq!(s.feed_byte(0xff), UartStep::Reply(RESP_SYNC_START));
    assert_eq!(s.feed_byte(0x33), UartStep::Reply(RESP_SYNC_1));
    assert_eq!(s.feed_byte(0xcc), UartStep::Reply(RESP_SYNC_OK));
    assert_eq!(s.state(), SyncState::SyncedVanilla);

    let pkt = controller_packet(DPAD_U | BTN_L);
    let mut last = UartStep::None;
    for &b in &pkt {
        last = s.feed_byte(b);
    }
    match last {
        UartStep::Input(inp) => {
            assert_eq!((inp.lx, inp.ly), (128, 0));
            assert!(inp.l && inp.zl);
        }
        other => panic!("unexpected step: {other:?}"),
    }
}

#[test]
fn bad_crc_nacks_and_ff_burst_resyncs_without_hardware_reset() {
    let mut s = UartSession::new();
    s.feed_byte(0xff);
    s.feed_byte(0x44);
    s.feed_byte(0xee);
    assert!(s.is_synced());

    // Bad CRC packet yields 0x92 and stays synced.
    let mut bad = controller_packet(BTN_A);
    bad[8] ^= 0x55;
    let mut last = UartStep::None;
    for &b in &bad {
        last = s.feed_byte(b);
    }
    assert_eq!(last, UartStep::Reply(RESP_UPDATE_NACK));
    assert!(s.is_synced());

    // Reset-free resync via [0xFF; 10] recovers cleanly into Chocolate mode.
    let mut resynced = false;
    for _ in 0..10 {
        if matches!(s.feed_byte(0xff), UartStep::Resynced { reply: 0xff }) {
            resynced = true;
        }
    }
    assert!(resynced);
    assert_eq!(s.state(), SyncState::SyncStart);
    assert_eq!(s.feed_byte(0x44), UartStep::Reply(RESP_CHOCO_1));
    assert_eq!(s.feed_byte(0xee), UartStep::Reply(RESP_CHOCO_OK));

    // Lone 0xFF burst followed by idle gap also resyncs cleanly.
    assert_eq!(s.feed_byte(0xff), UartStep::None);
    assert!(s.has_partial_frame());
    assert_eq!(
        s.on_rx_idle_gap(),
        UartStep::Resynced {
            reply: RESP_SYNC_START
        }
    );
    assert_eq!(s.state(), SyncState::SyncStart);
}

#[test]
fn switch1_reports_and_subcommands_match_expected_layout() {
    assert_eq!(HID_DESCRIPTOR.len(), 170);

    let dummy = encode_dummy_report_30(7);
    assert_eq!(
        dummy,
        [7, 0x8e, 0x00, 0x00, 0x00, 0x00, 0x08, 0x80, 0x00, 0x08, 0x80]
    );

    let inp = decode_packet(controller_packet(
        BTN_A | BTN_MINUS | BTN_L | DPAD_U | DPAD_R,
    ));
    let rep = encode_input_report_30(42, &inp);
    assert_eq!(rep[0], 42);
    assert_eq!(rep[1], 0x8e);
    assert_eq!(rep[2], 0x08); // A
    assert_eq!(rep[3], 0x01); // Minus
    assert_eq!(rep[4], 0x46); // L (0x40) | Up (0x02) | Right (0x04)
    assert_eq!(rep[11], 0x80);

    let mac = [0xd4, 0xf0, 0x57, 0x11, 0x22, 0x33];
    let mut cmd = [0u8; 48];
    cmd[9] = 0x02;
    let out = handle_output_report(mac, 5, &inp, 0x01, &cmd).unwrap();
    assert_eq!(out.reply[12], 0x82);
    assert_eq!(out.reply[13], 0x02);
    assert_eq!(out.reply[16], 0x03);
    assert_eq!(&out.reply[18..24], &mac);
    assert!(!out.mark_paired);

    // SPI flash read for factory stick calibration 0x603D.
    cmd[9] = 0x10;
    cmd[10..14].copy_from_slice(&0x0000_603du32.to_le_bytes());
    cmd[14] = 0x19;
    let spi = handle_output_report(mac, 6, &inp, 0x01, &cmd).unwrap();
    assert_eq!(spi.reply[12], 0x90);
    assert_eq!(spi.reply[14..16], [0x3d, 0x60]);
    assert_eq!(spi.reply[18], 0x19);

    // Unknown SPI read returns 0xFF-padded fallback safely.
    cmd[10..14].copy_from_slice(&0x0000_60f0u32.to_le_bytes());
    cmd[14] = 0x10;
    let fallback = handle_output_report(mac, 7, &inp, 0x01, &cmd).unwrap();
    assert_eq!(fallback.reply[18], 0x10);
    assert!(fallback.reply[19..35].iter().all(|&b| b == 0xff));

    // Player lights (0x30) and MCU config (0x21) mark paired.
    cmd[9] = 0x30;
    assert!(handle_output_report(mac, 8, &inp, 0x01, &cmd)
        .unwrap()
        .mark_paired);
    cmd[9] = 0x21;
    assert!(handle_output_report(mac, 9, &inp, 0x01, &cmd)
        .unwrap()
        .mark_paired);

    // SET_PAIRING (0x01) phase 1 returns reversed MAC and Pro Controller descriptor string.
    cmd[9] = 0x01;
    cmd[10] = 1;
    let p1 = handle_output_report(mac, 10, &inp, 0x01, &cmd).unwrap();
    assert_eq!(p1.reply[12], 0x81);
    assert_eq!(p1.reply[13], 0x01);
    assert_eq!(p1.reply[14], 1);
    assert_eq!(&p1.reply[15..21], &[0x33, 0x22, 0x11, 0x57, 0xf0, 0xd4]);
    assert_eq!(&p1.reply[21..24], &[0x00, 0x25, 0x08]);
    assert_eq!(&p1.reply[24..38], b"Pro Controller");
    assert_eq!(p1.reply[44], 0x68);
    assert!(!p1.mark_paired && !p1.host_stopped);

    cmd[10] = 2;
    let p2 = handle_output_report(mac, 11, &inp, 0x01, &cmd).unwrap();
    assert_eq!(p2.reply[12], 0x81);
    assert_eq!(p2.reply[14], 2);
    assert!(p2.reply[15..31].iter().all(|&b| b == 0));

    // SET_HCI_STATE (0x06) with state=0 marks host_stopped.
    cmd[9] = 0x06;
    cmd[10] = 0;
    let hci = handle_output_report(mac, 12, &inp, 0x01, &cmd).unwrap();
    assert_eq!(hci.reply[12], 0x80);
    assert_eq!(hci.reply[13], 0x06);
    assert!(hci.host_stopped);

    // Unknown subcommand returns default 0x80 ACK instead of dropping.
    cmd[9] = 0x55;
    let unk = handle_output_report(mac, 13, &inp, 0x01, &cmd).unwrap();
    assert_eq!(unk.reply[12], 0x80);
    assert_eq!(unk.reply[13], 0x55);
    assert!(!unk.mark_paired && !unk.host_stopped);

    // Truncated packet must return None without panicking.
    assert!(handle_output_report(mac, 1, &inp, 0x01, &[0; 4]).is_none());
    assert!(handle_output_report(mac, 1, &inp, 0x10, &[0; 20]).is_none());
}

#[test]
fn switch2_input_state_maps_buttons_and_stick_polarity() {
    let neutral = Switch2InputState::from_controller_input(&ControllerInput::neutral());
    assert_eq!(neutral.buttons_lo, 0);
    assert_eq!(neutral.buttons_hi, 0);
    assert_eq!((neutral.lx, neutral.ly, neutral.rx, neutral.ry), (0.0, 0.0, 0.0, 0.0));

    let mut inp = decode_packet(controller_packet(
        BTN_A | BTN_L | BTN_R | BTN_MINUS | BTN_HOME | BTN_CAPTURE | DPAD_U | DPAD_L,
    ));
    inp.lx = 0;
    inp.ly = 0; // Up on wire -> +1.0 on Switch 2
    inp.rx = 255;
    inp.ry = 255; // Down on wire -> -1.0 on Switch 2
    let s2 = Switch2InputState::from_controller_input(&inp);
    assert_eq!(
        s2.buttons_lo,
        S2_BTN_A | S2_BTN_L | S2_BTN_R | S2_BTN_MINUS | S2_BTN_HOME | S2_BTN_CAPTURE
    );
    assert_eq!(s2.buttons_hi, S2_DPAD_UP | S2_DPAD_LEFT);
    assert_eq!(s2.lx, -1.0);
    assert_eq!(s2.ly, 1.0);
    assert_eq!(s2.rx, 1.0);
    assert_eq!(s2.ry, -1.0);
}
