# Bundled firmware

| Item | Details |
| --- | --- |
| Source | [nullstalgia/UARTSwitchCon 1.2](https://github.com/nullstalgia/UARTSwitchCon/releases/tag/1.2) |
| Release asset | `PRO-UART0.bin` from `ESP32.Binaries.zip` |
| Size | 648768 bytes |
| SHA-256 | `d8b2e49b221bb363ef1d72908582ce48690e3b9538500aeb77f470b433b66039` |
| Flash address | `0x0` (combined bootloader, partition table, and application) |
| Communication | UART0, 19200 baud, Chocolate handshake, Pro Controller |
| License | GPL-3.0, see [licenses/UARTSwitchCon.txt](../licenses/UARTSwitchCon.txt) |

Only original ESP32 chips with Bluetooth Classic (such as WROOM, WROVER, and PICO) are supported. ESP32-S2, S3, C3, and C6 are unsupported.

`PRO-UART0.bin` is compiled into the executable and verified against the pinned byte length and SHA-256 digest during build and startup. Before writing to `0x0`, the built-in `espflash` integration confirms the connected chip is an original ESP32.
