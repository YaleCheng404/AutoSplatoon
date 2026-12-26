# AutoSplatoon

[English](README.md) | 简体中文

AutoSplatoon 把图片转成 320 × 120 黑白斯普拉遁广场涂鸦，再通过串口驱动刷有 UARTSwitchCon 1.2 固件的传统 ESP32，模拟 Switch Pro 手柄自动绘制。

## 主要功能

- 内置五种黑白转换模式：线稿、墨水（XDoG）、黑白阈值（带自动 Otsu）、Atkinson 抖动、Bayer 网点（4×4 和 8×8）。
- 支持亮度、对比度、锐化、去噪、线条粗细和黑白反色调整。
- 提供预览、构图和分屏对比三种视图，支持拖拽导入、像素网格、1 px 黑笔与橡皮修图以及撤销重做。
- 内置 UARTSwitchCon 1.2 固件烧录功能，构建和启动时都会校验 `PRO-UART0.bin` 的 SHA-256。
- 提供手动手柄按钮用于配对与校准光标；自动绘图时实时显示当前 `(行, 列)`，支持暂停继续、超限保护和结束后按 `−` 保存。
- 支持浅色、深色、跟随系统主题，中英文随时切换，可开启减少动态效果。
- 支持 Windows（NSIS 安装包与便携 ZIP）、macOS arm64（DMG）和 Linux x64（AppImage 与 `.tar.gz`）。

## 首次绘图

1. 用支持数据传输的 USB 线连接传统 ESP32 开发板（如 WROOM、WROVER、PICO），在右侧参数面板刷新并选中串口。
2. 首次使用点击「烧录固件」。软件确认芯片型号后将 `PRO-UART0.bin` 写入 `0x0`。
3. 点击「连接」重启开发板，打开「手动控制 / 配对」，在 Switch 的「更改握法 / 顺序」界面按住 `L + R`。
4. 导入本地图片或选择示例，调好构图和黑白风格，必要时手动修补像素。
5. 打开游戏涂鸦界面，清空画布，切到最小画笔并将光标停在 `(0, 0)`，关闭 Switch 自动休眠后点击「开始绘图」。

接线说明与故障排查见 [docs/hardware.zh-CN.md](docs/hardware.zh-CN.md)。

## 本地开发

环境要求见 [docs/building.md](docs/building.md)。

```bash
pnpm install
pnpm typecheck
cargo test --workspace
pnpm tauri dev
```

打包发布版本：

```bash
pnpm build
pnpm tauri build
```

## 协议

项目使用 [GPL-3.0](LICENSE) 协议，第三方组件与素材声明见 [licenses/THIRD_PARTY.md](licenses/THIRD_PARTY.md)。
