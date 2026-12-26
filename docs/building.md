# Building AutoSplatoon (Rust + Tauri v2)

## Prerequisites

- **Rust** (stable, `rustup`)
  - Windows: `x86_64-pc-windows-msvc` + Visual Studio Build Tools (Desktop development with C++)
  - macOS: Xcode Command Line Tools
  - Linux (Debian/Ubuntu): `libwebkit2gtk-4.1-dev libappindicator3-dev librsvg2-dev patchelf libudev-dev libssl-dev libgtk-3-dev pkg-config`
- **Node.js 22+** and **pnpm**

No Qt SDK, OpenCV, CMake, or external `esptool` binary is required.

## Workspace Layout

- `crates/autosplatoon-core/`: Pure-Rust core crate (input framing, SVG sample rendering via `resvg`, image processing pipeline, snake-scan planner, `spin_sleep` action queue player, UARTSwitchCon 1.2 serial controller, `espflash` firmware flasher, settings).
- `src-tauri/`: Tauri v2 desktop wrapper, commands, events, capabilities, and icons.
- `src/`: React 19 + TypeScript + Tailwind CSS v4 frontend.
- `public/`: Bundled `SourceHanSansCN-VF.ttf` and Splatoon SVG/pattern artwork.
- `firmware/PRO-UART0.bin`: Embedded UARTSwitchCon 1.2 firmware (SHA-256 verified at compile time and startup).

## Common Commands

```bash
# Install JS dependencies
pnpm install

# Type-check & build frontend
pnpm typecheck
pnpm build

# Run all pure-Rust unit & integration tests
cargo test --workspace

# Start live desktop development window
pnpm tauri dev

# Build release installer / bundle for the current platform
pnpm tauri build
```

## Notes

- On Linux, accessing `/dev/ttyUSB*` or `/dev/ttyACM*` requires membership in the `dialout` (or distro equivalent) group.
- `pnpm tauri dev` automatically builds the Rust backend and starts Vite on port `1420`.
- When running `pnpm dev` in a standalone browser (without Tauri), the frontend falls back to a lightweight in-browser mock engine for rapid UI layout previewing.
