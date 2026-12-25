# Validation and test procedures

## Measured connection recovery

The 2026-10-22 connection recovery test used a Windows build with auto-reset on connect.

| Check | Result |
| --- | --- |
| Board | YD-ESP32, CH340K, ESP32-D0WD-V3 v3.1 |
| Console | Switch 2, system version 23.0.1 |
| First connection | Pairing succeeded. Directional buttons and A responded. |
| Connection after reflashing the same firmware | Passed |
| Recovery after using a Joy-Con in-game | Disconnect and reconnect in the app recovered pairing and button response in 5 of 5 trials, without pressing RST or unplugging USB. |

Other hardware combinations, full 320 × 120 drawing and saving, long runs, USB removal, and timeouts require separate testing on the target device.

## Automated tests

CTest runs `core-zh_CN` and `core-en` across 100%, 125%, 150%, 200%, 250%, and 300% display scaling in [GitHub Actions](https://github.com/YaleCheng404/AutoSplatoon/actions/workflows/build.yml).

- **Drawing and playback:** single pixels, edge columns, empty rows, custom starts, save-at-end, pause/resume/stop, input release, overrun pause, controller packets/CRC, and firmware SHA-256.
- **Image processing and workbench:** all four presets (binary 320 × 120 output, transparency, tiny/flat artwork, scaling, pencil outlines), latest-result wins, sample defaults, and reduced motion.
- **Connection and flashing:** disabled states during connect, duplicate clicks, handshake/HID cleanup on disconnect or failure, and simulated flashing (success, unsupported chip, write failure, cancellation).
- **Localization:** language resolution and fallback, deferred switching, and the localized first-run guide.

## Package checks

Run `tools/verify_package.py` on the extracted or mounted package to verify the firmware SHA-256, esptool version, plugins, licenses, and documentation. Run `tools/check_gui.py` to test startup with SDK paths removed. Linux CI also checks X11, Wayland, and container startup on Ubuntu and Debian.

`AutoSplatoon --smoke-test` processes a test image and exits. Set `AUTOSPLATOON_SMOKE_OUTPUT` to an existing directory to save the screenshot, 320 × 120 image, language, and drawing plan checksum.

## Image and interface checks

Set `AUTOSPLATOON_QA_OUTPUT` to save core test artifacts (preset, photo, and binary outputs) for pixel comparison.

Packaged GUI checks run 18 resolution and scale combinations per language and require identical output pixels and drawing plans. The [example generator](building.md#generate-example-images) compares workbench and processor outputs for all three samples and four presets, checks 320 × 120 binary output, and records [source and output hashes](images/examples/examples.json).

## Hardware retest procedure

1. Flash and pair, calibrate the cursor, and draw a few test pixels.
2. Check pause, resume, release on stop, USB removal, and timeout handling.
3. Run a complete drawing and save.
4. For recovery checks, repeat five trials: use a Joy-Con in-game to trigger a disconnect, recover using only **Disconnect** and **Connect**, and verify directional buttons and A. Record the board, USB-to-serial chip, app and console versions, and executable SHA-256.
