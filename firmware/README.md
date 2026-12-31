# Bundled firmware

AutoSplatoon embeds two Rust firmware images built with ESP-IDF `v5.5.7` in [`.github/workflows/firmware.yml`](../.github/workflows/firmware.yml). Both are merged 4 MB flash binaries written at `0x0`, leaving the USB port free for serial input from the host.

| Target | Crate | Image | Size | SHA-256 | Wireless link | Consoles |
| --- | --- | --- | --- | --- | --- | --- |
| Original ESP32 | `firmware/esp32-bt` | `autosplatoon-esp32-bt.bin` | 1085440 bytes | `328776ed99843a7db6f876a8f27c76725a49651882b2fc63e4cba0e2bfbd2f6d` | Bluetooth Classic (BR/EDR) | Switch 1 and 2 |
| ESP32-S3 | `firmware/esp32s3-ble` | `autosplatoon-esp32s3-ble.bin` | 1085440 bytes | `97b97ff49331703820e59e477e48dbb07d448ac78ed5c49f5d75108a95a7f230` | BLE (`espp/switch2_pro` 1.6.1) | Switch 2 only |

`src-tauri/build.rs` and app startup both verify these images against [`manifest.json`](manifest.json). Before writing to `0x0`, the built-in `espflash` integration checks whether the connected board is an original ESP32 or an ESP32-S3 and refuses other chips.

## Serial protocol

Both firmwares share `crates/autosplatoon-protocol`, staying wire-compatible with [nullstalgia/UARTSwitchCon 1.2](https://github.com/nullstalgia/UARTSwitchCon/tree/1.2): 19200 baud, Chocolate and Vanilla handshakes, 9-byte CRC-8/SMBUS controller frames, `0x90` HID heartbeat, and `0x92` NACK. The state machine also accepts a reset-free `0xFF` resync burst while synced, so AutoSplatoon can reconnect over ESP32-S3 native USB Serial/JTAG (`303A:1001`) without toggling DTR/RTS.

Original ESP32 listens on `UART0`. ESP32-S3 listens on both `UART0` and native `USB Serial/JTAG`, replying on whichever channel received the latest input or handshake.

## Pairing behavior

Neither firmware remembers previously paired consoles:

- **Original ESP32**: on boot, clears residual bond records, generates a fresh random Nintendo OUI address (`D4:F0:57:XX:XX:XX`), and waits in discoverable mode for `L + R` pairing on **Change Grip/Order**.
- **ESP32-S3**: boots with `start_fresh = true` and clears bonding data on disconnect (and on reset-free serial resync while disconnected). It advertises directly over BLE so Switch 2 pairs automatically on **Change Grip/Order** without holding `L + R`.

## License

The firmware crates and `crates/autosplatoon-protocol` are licensed under GPL-3.0 (see [licenses/UARTSwitchCon.txt](../licenses/UARTSwitchCon.txt)). The ESP32-S3 firmware links [`espp/switch2_pro`](https://components.espressif.com/components/espp/switch2_pro) `1.6.1` (MIT) through `firmware/esp32s3-ble/components/switch2_bridge`.
