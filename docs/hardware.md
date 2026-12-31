# Hardware and troubleshooting

## Supported boards

AutoSplatoon bundles wireless Rust firmware for two ESP32 families, leaving the USB port connected to your computer for serial control.

| Board | Wireless link | Compatible consoles | Serial input |
| --- | --- | --- | --- |
| Original ESP32 (WROOM, WROVER, PICO) | Bluetooth Classic (BR/EDR) | Switch 1 and Switch 2 | UART0 at 19200 baud |
| ESP32-S3 | BLE | Switch 2 only | UART0 at 19200 baud or native USB Serial/JTAG |

Switch 1 requires Bluetooth Classic (BR/EDR) for wireless Pro Controller pairing. Newer Espressif chips such as ESP32-S3, C3, C6, and H2 only have BLE radios, and ESP32-S2 has no Bluetooth radio at all, so none of them can pair with Switch 1 wirelessly. AutoSplatoon does not bundle firmware for ESP32-S2, C3, C6, or H2.

Switch 2 supports both Bluetooth Classic and its own BLE controller protocol. That means an original ESP32 works on both consoles, while an ESP32-S3 connects to Switch 2 over native BLE.

Standard dev boards connect with a regular USB data cable. On ESP32-S3 boards with two USB ports, the native USB port enumerates as Espressif USB Serial/JTAG (`303A:1001`) and the UART port goes through an external bridge chip (CP210x, CH340, or similar). Either port works.

## First-time flashing

Follow the [first drawing steps](../README.md#first-drawing). The built-in flasher checks whether the connected board is an ESP32 or an ESP32-S3 and writes the matching merged image to `0x0` at 230400 baud. See [firmware/README.md](../firmware/README.md) for checksums, source crates, and protocol notes. You only need to reflash when the bundled firmware updates.

## Pairing behavior

Neither firmware stores pairing records across reboots or disconnects, so switching consoles never requires clearing saved bonds manually. After every power-on or disconnect, both boards need manual pairing via **Pair (L + R)** in **Manual controls / Pairing**:

- **ESP32-S3 (Switch 2)**: starts fresh BLE discovery advertising on boot and clears its bond whenever Switch 2 disconnects. Click **Connect**, open **Manual controls / Pairing**, and hold **Pair (L + R)** on Switch 2's **Change Grip/Order** screen until the app reports the controller is active.
- **Original ESP32 (Switch 1 and 2)**: clears residual bonds and picks a fresh random MAC address inside the Nintendo OUI range on each boot. Click **Connect**, open **Manual controls / Pairing**, and hold **Pair (L + R)** while the Switch is on **Change Grip/Order** until the app reports the controller is active.

## Auto-reset and resync behavior

On external USB-to-serial bridges (such as CP210x or CH340), AutoSplatoon toggles DTR and RTS to reset the board before starting the handshake. This also works with older UARTSwitchCon 1.2 firmware.

On an ESP32-S3 native USB Serial/JTAG port (`303A:1001`), toggling DTR and RTS resets the chip and disconnects USB, so AutoSplatoon keeps both lines low and sends a `0xFF` resync burst instead.

## Troubleshooting

| Symptom | What to check |
| --- | --- |
| Serial port missing | Confirm you are using a USB data cable. ESP32-S3 native USB rarely needs a driver; install CP210x or CH340 drivers for external bridge chips. On Linux, check serial device group permissions and sign back in after updating groups. |
| Cannot open serial port | Close serial monitors, Arduino IDE, or other apps holding the port open. |
| Flashing fails to connect | Verify the selected port, then hold BOOT on the board while clicking Flash. Keep the full log if it still fails. |
| Unsupported chip | Only original ESP32 and ESP32-S3 boards have bundled firmware. |
| Connected, but Start is disabled | Open **Manual controls / Pairing** and hold **Pair (L + R)** on the Switch's **Change Grip/Order** screen to finish pairing. Start unlocks once HID reports arrive. |
| Controller reports stop | Drawing stops after 5 seconds without HID reports. Click Disconnect, then Connect to resync or restart the board, pair again, and recalibrate. |
| Switching to another console | Click Disconnect, then Connect (or press RST) so the board starts fresh in pairing mode. |
| Auto-reset unavailable | The serial adapter cannot toggle DTR/RTS. Press RST on the board manually if pairing fails. |
| Drawing drifts | Stop and verify the Switch cursor matches your start row and column. System stalls trigger an automatic pause; check the cursor before resuming. If wireless inputs occasionally skip at the default 40 ms interval, try raising the button interval to 50–70 ms. |
| Cropped edges or empty areas | Only content inside the framing box in Compose view is exported and drawn. Drag, scroll to zoom, or reset framing. |

Check Device Manager on Windows or System Information on macOS to identify the USB-to-serial chip, then install the [Silicon Labs CP210x driver](https://www.silabs.com/developer-tools/usb-to-uart-bridge-vcp-drivers) or [WCH CH34x driver](https://www.wch.cn/downloads/CH341SER_EXE.html). On Debian or Ubuntu, if `/dev/ttyUSB*` or `/dev/ttyACM*` belongs to `dialout`, run `sudo usermod -aG dialout "$USER"` and sign out and back in.
