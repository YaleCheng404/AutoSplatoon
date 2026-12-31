# Bundled firmware

AutoSplatoon builds and embeds two wireless Rust firmware images compiled with ESP-IDF `v5.5.7` in [`.github/workflows/firmware.yml`](../.github/workflows/firmware.yml). Both images are merged 4 MB flash binaries written to `0x0`, keeping the board's USB port reserved for serial input from the computer.

| Target | Crate | Image | Size | SHA-256 | Wireless link | Consoles |
| --- | --- | --- | --- | --- | --- | --- |
| Original ESP32 | `firmware/esp32-bt` | `autosplatoon-esp32-bt.bin` | 1085440 bytes | `328776ed99843a7db6f876a8f27c76725a49651882b2fc63e4cba0e2bfbd2f6d` | Bluetooth Classic (BR/EDR) | Switch 1 and 2 |
| ESP32-S3 | `firmware/esp32s3-ble` | `autosplatoon-esp32s3-ble.bin` | 1085440 bytes | `97b97ff49331703820e59e477e48dbb07d448ac78ed5c49f5d75108a95a7f230` | BLE (`espp/switch2_pro` 1.6.1) | Switch 2 only |

`src-tauri/build.rs` and app startup verify both images against [`manifest.json`](manifest.json). Before writing to `0x0`, the built-in `espflash` integration detects whether the connected board is an original ESP32 or an ESP32-S3 and rejects other chips.

## Serial protocol

Both firmwares share `crates/autosplatoon-protocol`, which stays wire-compatible with [nullstalgia/UARTSwitchCon 1.2](https://github.com/nullstalgia/UARTSwitchCon/tree/1.2) (19200 baud, Chocolate and Vanilla handshakes, 9-byte CRC-8/SMBUS controller frames, `0x90` HID heartbeat, and `0x92` NACK). It also handles a reset-free `0xFF` resync burst while synced, which lets AutoSplatoon reconnect over ESP32-S3 native USB Serial/JTAG (`303A:1001`) without toggling DTR/RTS.

Classic ESP32 listens on `UART0`. ESP32-S3 listens on both `UART0` and native `USB Serial/JTAG` and replies on whichever port received the latest input or handshake.

## Pairing behavior

Neither firmware remembers previously paired consoles. On every boot or disconnect, classic ESP32 clears any residual bond records, generates a fresh random Nintendo OUI address (`D4:F0:57:XX:XX:XX`), and enters discoverable pairing mode. ESP32-S3 boots with `start_fresh = true` and clears bonding data on disconnect (and on reset-free serial resync when disconnected) so it immediately returns to discovery advertising for manual `L + R` pairing.

## License

The firmware crates and `crates/autosplatoon-protocol` are licensed under GPL-3.0, see [licenses/UARTSwitchCon.txt](../licenses/UARTSwitchCon.txt). The ESP32-S3 firmware links [`espp/switch2_pro`](https://components.espressif.com/components/espp/switch2_pro) `1.6.1` (MIT) via `firmware/esp32s3-ble/components/switch2_bridge`.
