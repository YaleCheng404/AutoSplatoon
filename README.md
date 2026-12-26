# AutoSplatoon

English | [简体中文](README.zh-CN.md)

AutoSplatoon converts images into 320 × 120 black-and-white Splatoon plaza posts and drives an original ESP32 running UARTSwitchCon 1.2 over UART to draw them on Nintendo Switch.

## Features

- Five 1-bit conversion styles: Line art, Ink (XDoG), Threshold with automatic Otsu detection, Atkinson dithering, and Bayer halftone (4×4 or 8×8).
- Pre-binarization brightness, contrast, sharpen, denoise, line width, and invert controls.
- Preview, composition framing, and side-by-side split views with a pixel grid, 1 px pen and eraser, undo/redo, and drag-and-drop import.
- Built-in UARTSwitchCon 1.2 flasher (`espflash`) with SHA-256 verification at build time and startup.
- Manual Switch Pro Controller panel for pairing and cursor checks, plus live `(row, column)` tracking, pause/resume, and automatic saving with `−`.
- Light, dark, and system themes, live English and Chinese switching, and a Reduce motion toggle.
- Native builds for Windows (NSIS and ZIP), macOS arm64 (DMG), and Linux x64 (AppImage and `.tar.gz`).

## First drawing

1. Connect an original ESP32 board (WROOM, WROVER, or PICO) over a USB data cable and select its serial port in the settings panel.
2. Click **Flash firmware** on first use. The app checks that the board is an original ESP32 before writing `PRO-UART0.bin` to `0x0`.
3. Click **Connect**, open **Manual controls / Pairing**, and hold **L + R** on the Switch Change Grip/Order screen.
4. Load an image or sample, adjust framing and style, and optionally touch up individual pixels.
5. In Splatoon's drawing screen, clear the canvas, select the smallest brush, move the cursor to `(0, 0)`, disable Switch Auto-Sleep, and click **Start**.

See [docs/hardware.md](docs/hardware.md) for wiring and connection troubleshooting.

## Development

See [docs/building.md](docs/building.md) for platform prerequisites.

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

AutoSplatoon is licensed under [GPL-3.0](LICENSE). Third-party libraries and artwork notices live in [licenses/THIRD_PARTY.md](licenses/THIRD_PARTY.md).
