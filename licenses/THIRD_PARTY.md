# Third-party software and sources

AutoSplatoon is distributed under GPL-3.0; see [LICENSE](../LICENSE).

| Component | Source | License / notice |
| --- | --- | --- |
| Original application | [jiangotto/AutoSplatoon](https://github.com/jiangotto/AutoSplatoon), [wang-ji-yuan fork](https://github.com/wang-ji-yuan/AutoSplatoon) | GPL-3.0, project LICENSE |
| Action queue and serial transport | [zhougz520 fork, 1309d77](https://github.com/zhougz520/AutoSplatoon/tree/1309d77af0210cd951d49d7aaf4e2b1e2baf7d1c) | GPL-3.0, project LICENSE |
| Manual control layout and icons | [ClubchatGames, af2bdac](https://github.com/nullstalgia/ClubchatGames/tree/af2bdace90e0f0641aa4e21e0a24ca998a676ad0) | GPL-3.0, project LICENSE |
| Tauri v2 | [tauri-apps/tauri](https://github.com/tauri-apps/tauri) | Apache-2.0 / MIT |
| Image processing | `image`, `imageproc`, `resvg` | MIT / Apache-2.0 |
| ESP32 flasher | [esp-rs/espflash](https://github.com/esp-rs/espflash) | Apache-2.0 / MIT |
| Serial transport | `serialport` | MPL-2.0 |
| CRC calculation | `crc` | MIT / Apache-2.0 |
| Precision timing | `spin_sleep` | Apache-2.0 |
| Frontend stack | React 19, Tailwind CSS v4, Lucide Icons, Zustand, Vite 8 | MIT / ISC |
| Application typeface | [Adobe Source Han Sans CN Variable, 2.005R](https://github.com/adobe-fonts/source-han-sans/releases/tag/2.005R) | SIL OFL-1.1, `SourceHanSans-OFL.txt` |
| UARTSwitchCon protocol reference | [nullstalgia/UARTSwitchCon 1.2](https://github.com/nullstalgia/UARTSwitchCon/tree/1.2) | GPL-3.0, `UARTSwitchCon.txt`. AutoSplatoon's Rust firmware (`firmware/esp32-bt`, `firmware/esp32s3-ble`) implements its wire protocol and Switch 1 HID/SPI compatibility. |
| Switch 2 BLE controller driver | [espp/switch2_pro 1.6.1](https://components.espressif.com/components/espp/switch2_pro) | MIT |
| ESP-IDF and Rust bindings | [espressif/esp-idf v5.5.7](https://github.com/espressif/esp-idf), [esp-rs/esp-idf-sys](https://github.com/esp-rs/esp-idf-sys) | Apache-2.0 / MIT |
| Squid and ink artwork | [Slidoon by Mzyy94](https://github.com/mzyy94/Slidoon) | CC BY-SA 4.0 |
| Ink Splash | [3070260, uploaded by oksmith](https://openclipart.org/detail/298859/ink-splash) | CC0 1.0 |
| Controller artwork and button prompts | [Zacksly](https://zacksly.itch.io/switch-button-icons-and-controls) | CC BY 3.0 |
| Paint Roller | [Delapouite, Game-icons.net](https://game-icons.net/1x1/delapouite/paint-roller.html) | CC BY 3.0 |

See [ARTWORK.json](ARTWORK.json) for file-level artwork credits, checksums, and modification notices. Splatoon and Nintendo Switch are marks of Nintendo.
