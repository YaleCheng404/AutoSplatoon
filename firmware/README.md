# Bundled firmware

AutoSplatoon builds and embeds two wireless Rust firmware images compiled with ESP-IDF `v5.5.7` in [`.github/workflows/firmware.yml`](../.github/workflows/firmware.yml). Both images are merged 4 MB flash binaries written to `0x0`, keeping the board's USB port reserved for serial input from the computer.

| Target | Crate | Image | Size | SHA-256 | Wireless link | Consoles |
| --- | --- | --- | --- | --- | --- | --- |
| Original ESP32 | `firmware/esp32-bt` | `autosplatoon-esp32-bt.bin` | 4194304 bytes | `c0cad4e702a027786b388bff913c10fcb22f609fc9341793153a12a99e62a1ad` | Bluetooth Classic (BR/EDR) | Switch 1 and 2 |
| ESP32-S3 | `firmware/esp32s3-ble` | `autosplatoon-esp32s3-ble.bin` | 4194304 bytes | `89017826cbb65d157a47b093d944804eb85de5ce3bc654385b817417c7b64efa` | BLE (`espp/switch2_pro` 1.6.1) | Switch 2 only |

`src-tauri/build.rs` and app startup verify both images against [`manifest.json`](manifest.json). Before writing to `0x0`, the built-in `espflash` integration detects whether the connected board is an original ESP32 or an ESP32-S3 and rejects other chips.

## Serial protocol

Both firmwares share `crates/autosplatoon-protocol`, which stays wire-compatible with [nullstalgia/UARTSwitchCon 1.2](https://github.com/nullstalgia/UARTSwitchCon/tree/1.2) (19200 baud, Chocolate and Vanilla handshakes, 9-byte CRC-8/SMBUS controller frames, `0x90` HID heartbeat, and `0x92` NACK). It also handles a reset-free `0xFF` resync burst while synced, which lets AutoSplatoon reconnect over ESP32-S3 native USB Serial/JTAG (`303A:1001`) without toggling DTR/RTS.

Classic ESP32 listens on `UART0`. ESP32-S3 listens on both `UART0` and native `USB Serial/JTAG` and replies on whichever port received the latest input or handshake.

## Pairing and BOOT button

Both boards persist pairing data in NVS flash and reconnect automatically on boot.

Hold `BOOT` (`GPIO 0`) for 3 seconds to erase pairing data. Classic ESP32 boards also rotate their Bluetooth MAC address inside the Nintendo OUI range (`D4:F0:57:XX:XX:XX`) and restart. On ESP32-S3, a short press of `BOOT` (under 1 second) while bonded and disconnected sends a wake advertisement to Switch 2.

## License

The firmware crates and `crates/autosplatoon-protocol` are licensed under GPL-3.0, see [licenses/UARTSwitchCon.txt](../licenses/UARTSwitchCon.txt). The ESP32-S3 firmware links [`espp/switch2_pro`](https://components.espressif.com/components/espp/switch2_pro) `1.6.1` (MIT) via `firmware/esp32s3-ble/components/switch2_bridge`.
