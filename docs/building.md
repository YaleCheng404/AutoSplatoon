# Building AutoSplatoon

## Prerequisites

- Rust (stable via `rustup`)
  - Windows: `x86_64-pc-windows-msvc` and Visual Studio Build Tools with C++ desktop components
  - macOS: Xcode Command Line Tools
  - Linux (Debian/Ubuntu): `libwebkit2gtk-4.1-dev libappindicator3-dev librsvg2-dev patchelf libudev-dev libssl-dev libgtk-3-dev pkg-config`
- Node.js 24 or newer and pnpm

## Workspace layout

- `crates/autosplatoon-protocol/`: Shared `#![no_std]` UARTSwitchCon 1.2 wire protocol, CRC-8/SMBUS framing, reset-free resync state machine, and Switch 1/2 controller payload codecs.
- `crates/autosplatoon-core/`: Image processing (`image`, `imageproc`, `resvg`), snake-scan planner, `spin_sleep` action queue, serial controller (`serialport`), `espflash` dual-chip firmware flasher, and persistent settings.
- `src-tauri/`: Tauri v2 desktop shell, IPC commands, events, capabilities, and app icons.
- `src/`: React 19, TypeScript, and Tailwind CSS v4 frontend.
- `public/`: Bundled `SourceHanSansCN-VF.ttf` font and SVG icons/sample artwork.
- `firmware/`: Rust firmware crates (`esp32-bt`, `esp32s3-ble`), merged binaries (`autosplatoon-esp32-bt.bin`, `autosplatoon-esp32s3-ble.bin`), and `manifest.json`.

## Commands

```bash
pnpm install
pnpm typecheck
pnpm build
cargo test --workspace
pnpm perf:check
pnpm tauri dev
pnpm tauri build
```

## Platform notes

- On Linux, add your user to the `dialout` group (or your distribution's equivalent) for `/dev/ttyUSB*` and `/dev/ttyACM*` access, then sign back in.
- `pnpm tauri dev` builds the Rust backend and runs Vite on port `1420`.
- Both `src-tauri/build.rs` and app startup check the length and SHA-256 digest of both firmware images against `firmware/manifest.json`.
- Desktop builds use the prebuilt binaries in `firmware/`. When firmware code changes, `.github/workflows/firmware.yml` cross-compiles both targets in official `espressif/idf-rust` containers with ESP-IDF `v5.5.7`.
