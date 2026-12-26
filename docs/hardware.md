# Hardware and troubleshooting

## Board requirements

Use an original ESP32 board with a USB-to-serial chip, such as a WROOM, WROVER, or PICO board supported by UARTSwitchCon 1.2. The bundled firmware uses Bluetooth Classic and UART0 at 19200 baud. ESP32-S2, S3, C3, and C6 are unsupported. See [firmware/README.md](../firmware/README.md) and the [UARTSwitchCon 1.2 repository](https://github.com/nullstalgia/UARTSwitchCon/tree/1.2).

Standard dev boards connect directly over a USB data cable. For custom boards or external adapters, follow the upstream documentation for UART0 wiring, ground, and logic levels. Do not use UART2 wiring with this firmware.

## First-time flashing

Follow the [first drawing steps](../README.md#first-drawing). The built-in flasher verifies that the chip is an original ESP32 before writing `PRO-UART0.bin` to `0x0` at 230400 baud. You only need to reflash if the bundled firmware version changes.

## Troubleshooting

| Symptom | What to check |
| --- | --- |
| Serial port missing | Confirm you are using a USB data cable and install the matching driver. On Linux, check device group permissions and sign back in after updating groups. |
| Cannot open serial port | Close serial monitors, Arduino IDE, or other apps holding the port open. |
| Flashing fails to connect | Verify the selected port and hold BOOT on the board while clicking Flash. Copy the full log error if it still fails. |
| Unsupported chip | Only original ESP32 chips work with UARTSwitchCon 1.2. |
| Connected, but Start is disabled | Complete pairing on the Switch. Start unlocks once HID reports arrive. |
| Controller reports stop | After 5 seconds without HID reports, drawing stops. Click Disconnect, then Connect to reset the board and repeat the handshake, then pair and recalibrate. |
| Auto-reset unavailable | The adapter cannot toggle DTR/RTS. Press RST on the board manually if pairing fails. |
| Drawing drifts | Stop and confirm the Switch cursor matches your start row and column. System stalls trigger an automatic pause; check the cursor before resuming. |
| Cropped edges or empty areas | Only content inside the purple frame in Compose view is exported and drawn. Drag, scroll to zoom, or reset framing. |

Check Device Manager on Windows or System Information on macOS to identify the USB-to-serial chip, then install the [Silicon Labs CP210x driver](https://www.silabs.com/developer-tools/usb-to-uart-bridge-vcp-drivers) or [WCH CH34x driver](https://www.wch.cn/downloads/CH341SER_EXE.html). On Debian or Ubuntu, if `/dev/ttyUSB*` or `/dev/ttyACM*` belongs to `dialout`, run `sudo usermod -aG dialout "$USER"` and sign out and back in.

## Auto-reset behavior

Every Connect toggles DTR and RTS to restart the ESP32, which drops any existing Bluetooth pairing. Your board needs the standard auto-reset transistor circuit for automatic rebooting.
