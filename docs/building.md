# Building AutoSplatoon

## Prerequisites

- Rust (stable via `rustup`)
  - Windows: `x86_64-pc-windows-msvc` and Visual Studio Build Tools with C++ desktop components
  - macOS: Xcode Command Line Tools
  - Linux (Debian/Ubuntu): `libwebkit2gtk-4.1-dev libappindicator3-dev librsvg2-dev patchelf libudev-dev libssl-dev libgtk-3-dev pkg-config`
- Node.js 22 or newer and pnpm

## Workspace layout

- `crates/autosplatoon-core/`: Image processing (`image`, `imageproc`, `resvg`), snake-scan planner, `spin_sleep` action queue, UARTSwitchCon 1.2 serial controller (`serialport`, `crc`), `espflash` firmware flasher, and settings.
- `src-tauri/`: Tauri v2 desktop shell, IPC commands, events, capabilities, and app icons.
- `src/`: React 19, TypeScript, and Tailwind CSS v4 frontend.
- `public/`: Bundled `SourceHanSansCN-VF.ttf` font and SVG icons/sample artwork.
- `firmware/PRO-UART0.bin`: Embedded UARTSwitchCon 1.2 firmware image.

## Commands

```bash
pnpm install
pnpm typecheck
pnpm build
cargo test --workspace
pnpm tauri dev
pnpm tauri build
```

## Platform notes

- On Linux, add your user to the `dialout` group (or your distribution's equivalent) to access `/dev/ttyUSB*` and `/dev/ttyACM*`, then sign back in.
- `pnpm tauri dev` builds the Rust backend and starts Vite on port `1420`.
- `src-tauri/build.rs` and app startup both verify the length and SHA-256 checksum of `firmware/PRO-UART0.bin`.
