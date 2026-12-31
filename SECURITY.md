# Security Policy

## Supported Versions

Only the latest release (and the `master` branch) receives security updates. Older releases are not actively maintained.

| Version | Supported |
| ------- | ------------------ |
| Latest release | :white_check_mark: |
| Older versions | :x: |

## Reporting a Vulnerability

Please **do not** report security vulnerabilities through public GitHub issues.

Instead, report them privately via GitHub's **Private Vulnerability Reporting**:
1. Open the **Security** tab of this repository.
2. Click **Report a vulnerability** and submit the details.

Please include as much of the following information as possible:
- AutoSplatoon version, operating system, and target hardware environment.
- Clear steps to reproduce the issue (or a minimal proof of concept).
- Potential impact of the vulnerability.

### Response Expectations

This is a volunteer-maintained open-source project. We aim to acknowledge reports within 7 days and provide status updates on a best-effort basis. Please note that there is no bug bounty program.

## Scope

- **In scope:** Memory safety bugs or code execution triggered by malformed inputs (such as images or config files), host-side vulnerabilities in serial/device communication, and integrity issues in official release builds.
- **Out of scope:** Unofficial builds or third-party forks, third-party hardware/driver bugs outside this codebase, and game-side or platform-side restrictions.
