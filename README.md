# AutoSplatoon (Rust + Tauri v2)

English | [简体中文](README.zh-CN.md)

AutoSplatoon turns images into **320 × 120 black-and-white Splatoon plaza posts** and drives an **original ESP32** running UARTSwitchCon 1.2 over UART to draw them on Nintendo Switch.

This branch (`feat/rust-migration`) migrates the desktop application from C++/Qt/OpenCV/esptool to a **pure-Rust core + Tauri v2 + React/Tailwind** studio:

- **Zero C++ / OpenCV / Python / external `esptool` runtime dependencies**
- **Bold Splatoon Graffiti Studio UI**: responsive light/dark/high-contrast themes, collapsible inspector drawer on narrow windows, live zh-CN / English switching (no restart), and full `Reduce motion` support
- **Curated high-clarity 1-bit filters** (`image` + `fast_image_resize` + `imageproc` + `resvg`): **Line Art**, **XDoG Ink**, **Threshold (with Auto Otsu)**, **Atkinson Dither**, and **Halftone (Bayer 4×4 / 8×8)**, plus pre-binarization **Brightness / Contrast / Sharpen**, **Denoise**, **Line Width**, and **Invert**
- **Enhanced canvas workbench**: **Preview / Composition / Split Compare** modes, drag-and-drop image import, pixel grid overlay, **1px Black Pen / White Eraser touch-up with Undo/Redo**, and a live `(row, column)` drawing cursor indicator
- **Built-in pure-Rust firmware flasher**: official Espressif `espflash` crate with compile-time SHA-256 verification of `firmware/PRO-UART0.bin`
- **Multi-platform CI**: Windows (NSIS installer + portable ZIP), macOS arm64 (DMG), and Linux x64 (AppImage + `.tar.gz`)

## Quick Start (Development)

See [docs/building.md](docs/building.md) for full prerequisites.

```bash
pnpm install
pnpm typecheck
cargo test --workspace
pnpm tauri dev
```

## Build & Package

```bash
pnpm build
pnpm tauri build
```

## Hardware & License

Hardware setup and troubleshooting remain in [docs/hardware.md](docs/hardware.md).  
AutoSplatoon is licensed under [GPL-3.0](LICENSE); third-party notices are listed in [licenses/THIRD_PARTY.md](licenses/THIRD_PARTY.md).
