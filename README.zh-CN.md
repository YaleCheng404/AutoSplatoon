# AutoSplatoon（Rust + Tauri v2）

[English](README.md) | 简体中文

AutoSplatoon 将任意图片转换为 **320 × 120 黑白斯普拉遁广场涂鸦**，并通过串口驱动刷有 UARTSwitchCon 1.2 固件的**传统 ESP32**，模拟 Nintendo Switch Pro 手柄自动绘入游戏。

本分支（`feat/rust-migration`）将项目从 C++/Qt/OpenCV/esptool 全面迁移至 **纯 Rust 核心 + Tauri v2 + React/Tailwind** 现代桌面架构：

- **零 C++ / OpenCV / Python / 外部 `esptool` 依赖**，编译更快、体积更小
- **鲜明斯普拉遁涂鸦潮酷 UI**：荧光黄绿 / 电光紫 / 品红 / 青墨撞色，浅色 / 深色 / 跟随系统 / 高对比度主题，窄屏自适应滑出检查器，**中英文即时切换（无需重启）**，支持「减少动态效果」
- **精简增强的纯 Rust 滤镜引擎**（`image` + `fast_image_resize` + `imageproc` + `resvg`）：移除发糊的铅笔素描，收敛为 5 大高清晰度预设——**清晰线稿 / XDoG 墨水 / 纯黑白（含自动 Otsu）/ Atkinson 清晰抖动 / 漫画网点（Bayer 4×4、8×8）**，并增加前置**亮度 / 对比度 / 锐化**微调
- **画布工作台升级**：支持 **最终效果 / 调整构图 / 分屏对比**、拖拽直接导入、像素网格、**1px 黑笔/橡皮修图与撤销重做**（与预览、PNG 导出、绘图计划共用同一份 320×120 位图），绘图期间实时高亮 `(行, 列)` 当前笔触坐标
- **纯 Rust 内置固件烧录**：基于官方 `espflash` 库，编译期与运行期双重 SHA-256 校验 `firmware/PRO-UART0.bin`，自动校验传统 ESP32 芯片、实时回报进度并支持取消
- **三端发布支持**：Windows（NSIS 安装包 + 便携 ZIP）、macOS arm64（DMG）、Linux x64（AppImage + `.tar.gz`）

## 本地开发

完整依赖请查看 [docs/building.md](docs/building.md)。

```bash
pnpm install
pnpm typecheck
cargo test --workspace
pnpm tauri dev
```

## 打包构建

```bash
pnpm build
pnpm tauri build
```

## 硬件与许可

硬件接线与配对排障请参考 [docs/hardware.zh-CN.md](docs/hardware.zh-CN.md)。  
项目遵循 [GPL-3.0](LICENSE) 协议，第三方组件与素材声明见 [licenses/THIRD_PARTY.md](licenses/THIRD_PARTY.md)。
