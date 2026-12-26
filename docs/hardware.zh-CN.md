# 硬件要求与连接排查

## 开发板要求

请使用带 USB 转串口的传统 ESP32 开发板，例如 UARTSwitchCon 1.2 支持的 WROOM、WROVER 或 PICO。内置固件使用经典蓝牙和 UART0（19200 波特率），不支持 ESP32-S2、S3、C3 和 C6。详细信息见 [firmware/README.md](../firmware/README.md) 和 [UARTSwitchCon 1.2](https://github.com/nullstalgia/UARTSwitchCon/tree/1.2)。

常见开发板直接插上数据线即可使用。自制板或外接串口模块请按上游文档确认 UART0 接线、共地和电平，不要套用 UART2 固件的接法。

## 首次烧录

按[首次绘图](../README.zh-CN.md#首次绘图)步骤操作。烧录器会先确认芯片为传统 ESP32，再以 230400 波特率把 `PRO-UART0.bin` 写入 `0x0`。只要内置固件版本没变，升级软件后不需要重刷。

## 常见问题

| 现象 | 检查方法 |
| --- | --- |
| 找不到串口 | 确认使用数据线并安装对应驱动；Linux 检查设备组权限，修改后重新登录 |
| 打不开串口 | 关闭串口监视器、Arduino IDE 或其他正在占用该端口的程序 |
| 烧录连不上设备 | 核对串口号，按住开发板上的 BOOT 键再点烧录；仍失败请保留完整日志 |
| 提示芯片不支持 | UARTSwitchCon 1.2 仅支持传统 ESP32 |
| 已连接但无法开始绘图 | 先在 Switch 完成配对，收到手柄信号后按钮才会启用 |
| 手柄报告中断 | 超过 5 秒未收到报告时绘图会自动停止。点击「断开」再「连接」重启开发板，重新配对并校准光标 |
| 提示无自动复位 | 当前串口不支持控制 DTR/RTS，配对失败时手动按一下 RST |
| 绘图位置偏移 | 停止绘图并核对游戏光标与起始行列；系统卡顿触发暂停后也请先确认光标 |
| 边缘被裁切或留白 | 只有构图视图中紫色框内的区域会参与导出和绘制，拖动、缩放或重置即可 |

Windows 可在设备管理器查看转串口芯片型号，macOS 可在系统信息查看，按需安装 [Silicon Labs CP210x 驱动](https://www.silabs.com/developer-tools/usb-to-uart-bridge-vcp-drivers) 或 [WCH CH34x 驱动](https://www.wch.cn/downloads/CH341SER_EXE.html)。Debian/Ubuntu 如果 `/dev/ttyUSB*` 或 `/dev/ttyACM*` 属于 `dialout` 组，运行 `sudo usermod -aG dialout "$USER"` 后注销重登。

## 自动复位说明

每次点击「连接」都会通过 DTR 和 RTS 控制线重启 ESP32，原有蓝牙连接会断开。该行为需要开发板具备标准的自动复位电路。
