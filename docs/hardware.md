# Hardware and troubleshooting

## Supported boards

AutoSplatoon ships Rust firmware for two wireless boards. Both keep the USB port connected to your computer for serial control.

| Board | Wireless link | Compatible consoles | Serial input |
| --- | --- | --- | --- |
| Original ESP32 (WROOM, WROVER, PICO) | Bluetooth Classic (BR/EDR) | Switch 1 and Switch 2 | UART0 at 19200 baud |
| ESP32-S3 | BLE | Switch 2 only | UART0 at 19200 baud or native USB Serial/JTAG |

Switch 1 requires Bluetooth Classic (BR/EDR) for wireless Pro Controller pairing. Newer ESP32 variants such as ESP32-S3, C3, C6, and H2 have BLE-only radios, and ESP32-S2 has no Bluetooth radio at all, so they cannot pair with Switch 1 wirelessly. AutoSplatoon does not bundle firmware for ESP32-S2, C3, C6, or H2.

Switch 2 supports both Bluetooth Classic and its own BLE controller protocol. That lets an original ESP32 work on both consoles, and lets an ESP32-S3 connect to Switch 2 over native BLE.

Standard dev boards connect directly over a USB data cable. On ESP32-S3 boards with two USB ports, the native USB port exposes Espressif USB Serial/JTAG (`303A:1001`) while the UART port connects to an external bridge chip (CP210x, CH340, or similar). Either port works with AutoSplatoon.

## First-time flashing

Follow the [first drawing steps](../README.md#first-drawing). The built-in flasher detects whether the connected board is an ESP32 or an ESP32-S3 and writes the matching merged image to `0x0` at 230400 baud. See [firmware/README.md](../firmware/README.md) for checksums, source crates, and protocol notes. You only need to reflash when the bundled firmware changes.

## Pairing, auto-reconnect, and button controls

Paired boards store bonding data in NVS flash and reconnect automatically on boot. For a first-time pairing, click **Connect**, open **Manual controls / Pairing**, and hold **Pair (L + R)** while the console is on **Change Grip/Order**.

Hold the onboard `BOOT` button (`GPIO 0`) for 3 seconds to clear saved pairing data. Classic ESP32 boards also rotate their Bluetooth MAC address inside the Nintendo OUI range and restart. On an ESP32-S3 that is already paired and disconnected, a short press of `BOOT` (under 1 second) sends a wake advertisement to Switch 2.

## Auto-reset and resync behavior

When connecting to an external USB-to-serial bridge (such as CP210x or CH340), AutoSplatoon toggles DTR and RTS to reset the board before starting the handshake. That also works with older UARTSwitchCon 1.2 firmware.

On an ESP32-S3 native USB Serial/JTAG port (`303A:1001`), toggling DTR and RTS resets the chip and drops the USB device, so AutoSplatoon leaves both lines low and sends a `0xFF` resync burst instead.

## Troubleshooting

| Symptom | What to check |
| --- | --- |
| Serial port missing | Confirm you are using a USB data cable. ESP32-S3 native USB rarely needs a driver; install CP210x or CH340 drivers for external bridge chips. On Linux, check device group permissions and sign back in after updating groups. |
| Cannot open serial port | Close serial monitors, Arduino IDE, or other apps holding the port open. |
| Flashing fails to connect | Verify the selected port and hold BOOT on the board while clicking Flash. Copy the full log error if it still fails. |
| Unsupported chip | Only original ESP32 and ESP32-S3 boards have bundled firmware. |
| Connected, but Start is disabled | Complete pairing on the Switch. Start unlocks once HID reports arrive. |
| Controller reports stop | After 5 seconds without HID reports, drawing stops. Click Disconnect, then Connect to resync or restart the board, then pair and recalibrate. |
| Board pairs to wrong console | Hold BOOT (`GPIO 0`) for 3 seconds to erase NVS pairing data and pair again. |
| Auto-reset unavailable | The bridge adapter cannot toggle DTR/RTS. Press RST on the board manually if pairing fails. |
| Drawing drifts | Stop and confirm the Switch cursor matches your start row and column. System stalls trigger an automatic pause; check the cursor before resuming. |
| Cropped edges or empty areas | Only content inside the purple frame in Compose view is exported and drawn. Drag, scroll to zoom, or reset framing. |

Check Device Manager on Windows or System Information on macOS to identify the USB-to-serial chip, then install the [Silicon Labs CP210x driver](https://www.silabs.com/developer-tools/usb-to-uart-bridge-vcp-drivers) or [WCH CH34x driver](https://www.wch.cn/downloads/CH341SER_EXE.html). On Debian or Ubuntu, if `/dev/ttyUSB*` or `/dev/ttyACM*` belongs to `dialout`, run `sudo usermod -aG dialout "$USER"` and sign out and back in.
