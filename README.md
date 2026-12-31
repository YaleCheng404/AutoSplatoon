# AutoSplatoon

English | [简体中文](README.zh-CN.md)

AutoSplatoon converts images into 320 × 120 black-and-white Splatoon plaza posts and draws them on Nintendo Switch through an ESP32 or ESP32-S3 acting as a wireless Pro Controller. You can crop, convert, touch up pixels, and export PNGs offline without connecting any board.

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

AutoSplatoon ships with a built-in `espflash` flasher and bundled firmware. The `v2.0.0` packages bundle classic ESP32 firmware; builds from `master` include verified Rust firmware for both classic ESP32 (Bluetooth Classic, Switch 1 and 2) and ESP32-S3 (BLE, Switch 2). On Linux without FUSE, run `APPIMAGE_EXTRACT_AND_RUN=1 ./AutoSplatoon_2.0.0_amd64.AppImage` or extract the `.tar.gz` archive.

## Prepare an image

Drop a PNG, JPG, WebP, BMP, GIF, TIFF, or SVG file into the window, click the drop zone, or open one of the three built-in samples: Squid Party, Ink Party, or Controller Lines. Once an image is loaded, you can switch samples from the dropdown next to **Import image**.

![AutoSplatoon sample gallery in English with Squid Party, Ink Party, and Controller Lines](docs/images/examples/en/sample-gallery.png)

Switch between **Preview** (the 1-bit result), **Compose** (drag and zoom the source inside the 320 × 120 frame, with transparent areas filled white), and **Split** (side-by-side comparison). The canvas toolbar gives you zoom presets, a pixel grid, a 1 px pen and eraser, and undo/redo. Theme switching (system, light, dark), live English and Chinese switching, and **Reduce motion** are in the top bar.

![Light workbench with the Squid Party 320 × 120 line art preview and settings panel](docs/images/examples/en/workbench-light.png)

![Dark split view comparing composition framing and the 320 × 120 monochrome output](docs/images/examples/en/workbench-split.png)

![Color source and all five conversion styles applied to Squid Party](docs/images/examples/en/squid-party-presets.png)

| Style | Good starting point for |
| --- | --- |
| Line art | Illustrations and cartoons with clear outlines and dark fills (default) |
| Ink | Continuous outlines via XDoG filtering with fewer stray dots |
| Threshold | Text, logos, and clean line art with a manual cutoff or Auto Otsu |
| Atkinson | Photos and gradients where bright areas should stay open |
| Halftone | Ordered Bayer dot patterns (`4×4` or `8×8`) |

The settings panel only shows controls that apply to the active style (detail, denoise, line width, threshold with Auto Otsu, dot size, and invert), plus collapsible brightness, contrast, and sharpen sliders. Preview, PNG export, and the drawing plan all use the same 320 × 120 bitmap.

[View all three samples, five preset outputs, UI screenshots, and artwork credits](docs/images/README.md)

## First drawing

You need either a classic ESP32 board (WROOM, WROVER, or PICO, for Switch 1 and 2) or an ESP32-S3 board (for Switch 2 only), a USB data cable, and a Nintendo Switch. Both firmwares stay wire-compatible with UARTSwitchCon 1.2 at 19200 baud, and ESP32-S3 also accepts input over native USB Serial/JTAG. See [docs/hardware.md](docs/hardware.md) for board details and troubleshooting.

1. Plug in the board over USB, refresh the port list, and pick its serial port in the settings panel.
2. Click **Flash firmware** on first use. AutoSplatoon detects ESP32 or ESP32-S3 automatically and writes the matching merged image to `0x0`, overwriting whatever firmware was on the board.
3. Click **Connect** to open the serial link, then open **Change Grip/Order** on your Switch:
   - **ESP32-S3 (Switch 2)**: pairs directly over BLE as soon as the Switch opens the screen, without pressing **Pair (L + R)**.
   - **Classic ESP32 (Switch 1 and 2)**: open **Manual controls / Pairing** and hold **Pair (L + R)** until the app shows the controller is active.
   Neither board stores pairing records, so every reboot or disconnect starts fresh in pairing mode.
4. Load an image or sample, inspect the 320 × 120 preview, and clean up small details like eyes or text if needed.
5. In Splatoon's drawing screen, clear the canvas, choose the smallest brush, move the cursor to `(0, 0)`, turn off Switch Auto-Sleep, and click **Start**. Each press and release lasts 40 ms by default (adjustable from 20 to 500 ms in Settings). You can pause, resume, or stop at any time, and optionally press `−` automatically to save when finished.

![Flash ESP32 firmware dialog showing UARTSwitchCon 1.2 and port COM4](docs/images/examples/en/flash-dialog.png)

If pairing or flashing fails, see [connection troubleshooting](docs/hardware.md#troubleshooting).

## Manual controls

Use the directional and face buttons to check cursor movement and test inputs before drawing. Classic ESP32 users also hold **Pair (L + R)** here to pair with the Switch (ESP32-S3 pairs directly on Switch 2 without holding it).

![Manual controls and pairing dialog with Switch Pro Controller buttons](docs/images/examples/en/manual-control.png)

Inputs stay held only while the mouse button is down, and release immediately if you let go, switch windows, close the dialog, or disconnect the serial port. Stop an active drawing before opening Manual controls to recalibrate.

## Development

Report bugs or request features on [GitHub Issues](https://github.com/YaleCheng404/AutoSplatoon/issues/new/choose). For hardware problems, include your board model, OS, Switch firmware, game version, and any error log.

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

AutoSplatoon builds on [jiangotto/AutoSplatoon](https://github.com/jiangotto/AutoSplatoon) and related upstream work. The code is licensed under [GPL-3.0](LICENSE). Third-party notices for libraries, firmware, fonts, and artwork are in [licenses/THIRD_PARTY.md](licenses/THIRD_PARTY.md). Splatoon characters belong to Nintendo.
