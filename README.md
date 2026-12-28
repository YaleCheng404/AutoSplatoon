# AutoSplatoon

English | [简体中文](README.zh-CN.md)

AutoSplatoon turns images into 320 × 120 black-and-white Splatoon plaza posts and drives an ESP32 or ESP32-S3 board over serial to draw them wirelessly as a Nintendo Switch Pro Controller. Image editing, pixel touch-ups, and PNG export run offline without any hardware.

[Download](#download) · [Prepare an image](#prepare-an-image) · [First drawing](#first-drawing) · [Hardware and troubleshooting](docs/hardware.md) · [Build from source](docs/building.md)

![Squid Party color source beside the 320 × 120 line art output](docs/images/examples/en/squid-party-before-after.png)

## Download

**v2.0.0** · [GitHub Releases](https://github.com/YaleCheng404/AutoSplatoon/releases/latest)

| Platform | Download | Requirements |
| --- | --- | --- |
| Windows | [Installer (NSIS)](https://github.com/YaleCheng404/AutoSplatoon/releases/download/v2.0.0/AutoSplatoon_2.0.0_x64-setup.exe) · [Portable ZIP](https://github.com/YaleCheng404/AutoSplatoon/releases/download/v2.0.0/AutoSplatoon-2.0.0-Windows-x64.zip) | Windows 10 or 11, x64. Extract the full ZIP before launching. |
| macOS | [DMG](https://github.com/YaleCheng404/AutoSplatoon/releases/download/v2.0.0/AutoSplatoon_2.0.0_aarch64.dmg) | macOS 14.0 or later, Apple Silicon |
| Linux | [AppImage](https://github.com/YaleCheng404/AutoSplatoon/releases/download/v2.0.0/AutoSplatoon_2.0.0_amd64.AppImage) · [Archive (.tar.gz)](https://github.com/YaleCheng404/AutoSplatoon/releases/download/v2.0.0/AutoSplatoon-2.0.0-linux-x64.tar.gz) | x64 |

[SHA-256 checksums](https://github.com/YaleCheng404/AutoSplatoon/releases/download/v2.0.0/SHA256SUMS.txt) · [Release notes](docs/release-notes/v2.0.0.md)

Every package bundles verified Rust firmware for both original ESP32 (Bluetooth Classic, Switch 1 and 2) and ESP32-S3 (BLE, Switch 2) along with the built-in `espflash` flasher. On Linux without FUSE, run `APPIMAGE_EXTRACT_AND_RUN=1 ./AutoSplatoon_2.0.0_amd64.AppImage` or extract the `.tar.gz` archive.

## Prepare an image

Drop a PNG, JPG, WebP, BMP, GIF, TIFF, or SVG file into the window, click the drop zone, or start with one of the three built-in samples: Squid Party, Ink Party, or Controller Lines. Once an image is open, use the dropdown beside **Import image** to switch samples.

![AutoSplatoon sample gallery in English with Squid Party, Ink Party, and Controller Lines](docs/images/examples/en/sample-gallery.png)

Use **Preview** to inspect the 1-bit output, **Compose** to drag and zoom the source inside the 320 × 120 frame, and **Split** to compare both side by side. Transparent regions composite onto white. The toolbar adds zoom presets, a pixel grid, a 1 px pen and eraser, and undo/redo. Theme switching (system, light, dark), live English and Chinese switching, and **Reduce motion** sit in the top bar.

![Light workbench with the Squid Party 320 × 120 line art preview and settings panel](docs/images/examples/en/workbench-light.png)

![Dark split view comparing composition framing and the 320 × 120 monochrome output](docs/images/examples/en/workbench-split.png)

![Color source and all five conversion styles applied to Squid Party](docs/images/examples/en/squid-party-presets.png)

| Style | Good starting point for |
| --- | --- |
| Line art | Illustrations and cartoons with clear outlines and dark fills. This is the default. |
| Ink | Clean, continuous outlines using XDoG filtering with fewer stray dots |
| Threshold | Text, logos, and existing line art with a direct cutoff or Auto Otsu |
| Atkinson | Photos and gradients where bright areas should stay open |
| Halftone | Regular ordered Bayer dot patterns (`4×4` or `8×8`) |

The settings panel exposes only the controls used by the active style: detail, denoise, line width, threshold with Auto Otsu, dot size, and invert, plus collapsible brightness, contrast, and sharpen controls. Preview, PNG export, and the drawing plan all read the same 320 × 120 bitmap.

[View all three samples, five preset outputs, UI screenshots, and artwork credits](docs/images/README.md)

## First drawing

You need an original ESP32 board (WROOM, WROVER, or PICO, for Switch 1 and 2) or an ESP32-S3 board (for Switch 2 only), a USB data cable, and a Nintendo Switch console. Both firmwares stay wire-compatible with UARTSwitchCon 1.2 at 19200 baud, and ESP32-S3 listens on both UART0 and native USB Serial/JTAG. See [docs/hardware.md](docs/hardware.md) for board compatibility and pairing notes.

1. Connect the board over USB, refresh the serial port list, and select its port in the settings panel.
2. Click **Flash firmware** on first use. AutoSplatoon detects ESP32 or ESP32-S3 automatically and writes the matching merged image to `0x0`, which overwrites the board's existing firmware.
3. Click **Connect** to open the serial link. Paired boards reconnect on boot. For first-time pairing, open **Manual controls / Pairing** and hold **Pair (L + R)** while the Switch is on the **Change Grip/Order** screen until the app reports that the controller is active. Hold `BOOT` (`GPIO 0`) for 3 seconds to clear saved pairing.
4. Load an image or sample, check the 320 × 120 preview, and touch up fine details like eyes or small text if needed.
5. In Splatoon's drawing screen, clear the canvas, choose the smallest brush, move the cursor to `(0, 0)`, disable Switch Auto-Sleep, and click **Start**. Each button press and release lasts 70 ms by default. You can pause, resume, or stop at any time, and press `−` automatically to save when finished.

![Flash ESP32 firmware dialog showing UARTSwitchCon 1.2 and port COM4](docs/images/examples/en/flash-dialog.png)

If pairing or flashing fails, see [connection troubleshooting](docs/hardware.md#troubleshooting).

## Manual controls

Use the directional buttons to check cursor movement and **Pair (L + R)** to connect to the Switch.

![Manual controls and pairing dialog with Switch Pro Controller buttons](docs/images/examples/en/manual-control.png)

Buttons remain pressed only while you hold the mouse button down. Releasing the mouse, switching windows, closing the dialog, or disconnecting the serial port releases the input immediately. Stop drawing before opening Manual controls to recalibrate.

## Development

Report bugs or request features through [GitHub Issues](https://github.com/YaleCheng404/AutoSplatoon/issues/new/choose). For hardware issues, include your board model, OS, Switch firmware, game version, and any error log.

See [docs/building.md](docs/building.md) for platform prerequisites and [GitHub Actions](https://github.com/YaleCheng404/AutoSplatoon/actions/workflows/build.yml) for CI builds.

```bash
pnpm install
pnpm typecheck
cargo test --workspace
pnpm tauri dev
```

To build release packages:

```bash
pnpm build
pnpm tauri build
```

## License

AutoSplatoon builds on [jiangotto/AutoSplatoon](https://github.com/jiangotto/AutoSplatoon) and related upstream work. The code is licensed under [GPL-3.0](LICENSE). Third-party libraries, firmware, font, and artwork notices live in [licenses/THIRD_PARTY.md](licenses/THIRD_PARTY.md). Splatoon characters belong to Nintendo.
