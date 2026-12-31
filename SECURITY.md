# Security Policy

## Supported Versions

Security updates are provided only for the latest release (including its bundled ESP32 / ESP32-S3 firmware) and the `master` branch. Older releases are not actively maintained.

| Version | Supported |
| ------- | --------- |
| Latest release (`2.1.x`) / `master` | :white_check_mark: |
| Older versions (`< 2.1.0`) | :x: |

## Reporting a Vulnerability

Please **do not** report security vulnerabilities through public GitHub issues, pull requests, or discussions.

Instead, report them privately via [GitHub Private Vulnerability Reporting](https://github.com/YaleCheng404/AutoSplatoon/security/advisories/new) (or open the **Security** tab and click **Report a vulnerability**). Reports in either **English** or **Chinese** are welcome.

Please include as much of the following information as possible:
- AutoSplatoon version (and firmware version, if applicable), operating system, and target hardware.
- Clear steps to reproduce the issue, or a minimal proof of concept.
- Affected component (desktop UI, Tauri backend, core/protocol crate, or ESP32 firmware) and potential impact.

### Response & Disclosure Expectations

This is a volunteer-maintained open-source project and there is no bug bounty program.
- **Acknowledgment:** We aim to acknowledge new reports within 7 days and provide status updates on a best-effort basis.
- **Coordinated disclosure:** Please allow reasonable time to investigate and release a fix before disclosing the issue publicly. If you would like credit in the security advisory and release notes, let us know how you want to be listed.

## Scope

### In Scope
- **Desktop app & Tauri boundary:** XSS leading to unintended IPC access, overly permissive Tauri capabilities, arbitrary file read/write, or command execution triggered by untrusted inputs (such as malformed images, sample files, or settings).
- **Core, serial & firmware:** Memory safety bugs in Rust/C/C++ code, protocol parsing vulnerabilities, integrity or flashing issues in the built-in firmware flasher, and vulnerabilities in our custom ESP32/ESP32-S3 Bluetooth/BLE bridge code.
- **Release integrity:** Supply-chain or integrity issues affecting official GitHub Release artifacts and bundled firmware binaries.

### Out of Scope
- Unofficial builds, third-party forks, or modified firmware images.
- Upstream vulnerabilities in third-party dependencies, OS WebViews, USB/serial drivers, or ESP-IDF unless directly exploitable due to AutoSplatoon's configuration or usage.
- Abuse of intended local functionality by a user who already has local/physical access (e.g., sending controller inputs over an authorized serial port).
- Console-side or game-side restrictions and policies.
