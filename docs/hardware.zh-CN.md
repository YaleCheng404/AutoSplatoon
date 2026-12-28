# 硬件要求与连接排查

## 支持的开发板

AutoSplatoon 内置两套无线 Rust 固件，开发板的 USB 口都留给电脑发送串口指令。

| 开发板 | 无线方式 | 适配主机 | 串口通道 |
| --- | --- | --- | --- |
| 传统 ESP32（WROOM、WROVER、PICO） | 经典蓝牙（BR/EDR） | Switch 1 和 Switch 2 | UART0（19200 波特率） |
| ESP32-S3 | BLE | 仅 Switch 2 | UART0（19200 波特率）或原生 USB Serial/JTAG |

Switch 1 的无线 Pro 手柄需要经典蓝牙（BR/EDR）。ESP32-S3、C3、C6 和 H2 只有 BLE 射频，ESP32-S2 没有蓝牙硬件，因此这些型号都无法无线配对 Switch 1。仓库目前不提供 ESP32-S2、C3、C6 和 H2 的固件。

Switch 2 同时兼容经典蓝牙和自己的 BLE 手柄协议。因此传统 ESP32 可以用于两代主机，ESP32-S3 则可以通过原生 BLE 连接 Switch 2。

常见开发板直接插上数据线即可使用。如果 ESP32-S3 开发板带两个 USB 口，原生 USB 口会枚举为乐鑫 USB Serial/JTAG（`303A:1001`），另一个口接外部转串口芯片（如 CP210x、CH340），两个口都能正常通信。

## 首次烧录

按[首次绘图](../README.zh-CN.md#首次绘图)步骤操作。烧录器会自动识别传统 ESP32 或 ESP32-S3，再以 230400 波特率把对应的合并固件写入 `0x0`。校验值、源码目录和协议说明见 [firmware/README.md](../firmware/README.md)。只要内置固件没有变化，升级软件后不需要重刷。

## 配对、自动回连与按键

已配对的开发板会把绑定信息保存在 NVS Flash 中，上电后自动回连主机。首次配对时点击「连接」，打开「手动控制 / 配对」，在 Switch 的「更改握法 / 顺序」界面按住「L + R 配对」。

长按板载 `BOOT` 键（`GPIO 0`）3 秒可以清除配对信息。传统 ESP32 清除后还会在任天堂 OUI 范围内更换蓝牙 MAC 地址并重启。ESP32-S3 在已配对但未连接的状态下，短按 `BOOT` 键（小于 1 秒）会向 Switch 2 发送唤醒广播。

## 自动复位与重同步

连接 CP210x、CH340 等外部转串口芯片时，AutoSplatoon 会通过 DTR 和 RTS 控制线重启开发板再握手，兼容旧版 UARTSwitchCon 1.2 固件。

连接 ESP32-S3 原生 USB Serial/JTAG（`303A:1001`）时，拨动 DTR 和 RTS 会复位芯片并导致 USB 断开重枚举。因此软件会保持两条控制线为低电平，直接发送 `0xFF` 重同步序列完成握手。

## 常见问题

| 现象 | 检查方法 |
| --- | --- |
| 找不到串口 | 确认使用数据线。ESP32-S3 原生 USB 通常免驱，外接转串口芯片需安装 CP210x 或 CH340 驱动；Linux 检查设备组权限，修改后重新登录 |
| 打不开串口 | 关闭串口监视器、Arduino IDE 或其他正在占用该端口的程序 |
| 烧录连不上设备 | 核对串口号，按住开发板上的 BOOT 键再点烧录；仍失败请保留完整日志 |
| 提示芯片不支持 | 仅内置传统 ESP32 和 ESP32-S3 固件 |
| 已连接但无法开始绘图 | 先在 Switch 完成配对，收到手柄信号后按钮才会启用 |
| 手柄报告中断 | 超过 5 秒未收到报告时绘图会自动停止。点击「断开」再「连接」重同步或重启开发板，重新配对并校准光标 |
| 想换一台主机配对 | 长按板载 BOOT 键（GPIO 0）3 秒清除 NVS 配对信息，再重新配对 |
| 提示无自动复位 | 当前串口不支持控制 DTR/RTS，配对失败时手动按一下 RST |
| 绘图位置偏移 | 停止绘图并核对游戏光标与起始行列；系统卡顿触发暂停后也请先确认光标 |
| 边缘被裁切或留白 | 只有构图视图中紫色框内的区域会参与导出和绘制，拖动、缩放或重置即可 |

Windows 可在设备管理器查看转串口芯片型号，macOS 可在系统信息查看，按需安装 [Silicon Labs CP210x 驱动](https://www.silabs.com/developer-tools/usb-to-uart-bridge-vcp-drivers) 或 [WCH CH34x 驱动](https://www.wch.cn/downloads/CH341SER_EXE.html)。Debian/Ubuntu 如果 `/dev/ttyUSB*` 或 `/dev/ttyACM*` 属于 `dialout` 组，运行 `sudo usermod -aG dialout "$USER"` 后注销重登。
