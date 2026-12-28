# AutoSplatoon

[English](README.md) | 简体中文

AutoSplatoon 把图片转成 320 × 120 黑白斯普拉遁广场涂鸦，再通过串口驱动传统 ESP32 或 ESP32-S3 开发板，以无线 Switch Pro 手柄的方式自动绘制。构图、转换黑白、逐像素修图和导出 PNG 都可以在电脑上离线完成。

[下载](#下载) · [准备图片](#准备图片) · [首次绘图](#首次绘图) · [硬件与排查](docs/hardware.zh-CN.md) · [本地开发](#本地开发)

![鱿鱼集合彩色源图与 320 × 120 线稿输出对比](docs/images/examples/zh-CN/squid-party-before-after.png)

## 下载

**v2.0.0** · [GitHub 官方发行页](https://github.com/YaleCheng404/AutoSplatoon/releases/latest)

| 系统 | 下载 | 使用条件 |
| --- | --- | --- |
| Windows | [安装包 (NSIS)](https://github.com/YaleCheng404/AutoSplatoon/releases/download/v2.0.0/AutoSplatoon_2.0.0_x64-setup.exe) · [便携 ZIP](https://github.com/YaleCheng404/AutoSplatoon/releases/download/v2.0.0/AutoSplatoon-2.0.0-Windows-x64.zip) | Windows 10/11 x64。ZIP 包需完整解压后再运行。 |
| macOS | [DMG](https://github.com/YaleCheng404/AutoSplatoon/releases/download/v2.0.0/AutoSplatoon_2.0.0_aarch64.dmg) | macOS 14.0 或更新版本，Apple Silicon |
| Linux | [AppImage](https://github.com/YaleCheng404/AutoSplatoon/releases/download/v2.0.0/AutoSplatoon_2.0.0_amd64.AppImage) · [压缩包 (.tar.gz)](https://github.com/YaleCheng404/AutoSplatoon/releases/download/v2.0.0/AutoSplatoon-2.0.0-linux-x64.tar.gz) | x64 |

[SHA-256 校验清单](https://github.com/YaleCheng404/AutoSplatoon/releases/download/v2.0.0/SHA256SUMS.txt) · [v2.0.0 更新说明（英文）](docs/release-notes/v2.0.0.md)

所有发行包都内置了校验后的传统 ESP32（经典蓝牙，支持 Switch 1 和 2）与 ESP32-S3（BLE，仅支持 Switch 2）Rust 固件以及 `espflash` 烧录器。Linux 上没有 FUSE 时，可运行 `APPIMAGE_EXTRACT_AND_RUN=1 ./AutoSplatoon_2.0.0_amd64.AppImage`，也可以解压 `.tar.gz` 后运行。

## 准备图片

把 PNG、JPG、WebP、BMP、GIF、TIFF 或 SVG 图片拖进窗口、点击导入区选择文件，或者直接点选内置的三组示例图：鱿鱼集合、墨迹派对和手柄线稿。打开图片后，点「导入图片」旁边的下拉箭头也能切换示例。

![AutoSplatoon 中文示例图库，包含鱿鱼集合、墨迹派对和手柄线稿](docs/images/examples/zh-CN/sample-gallery.png)

用「预览」查看 320 × 120 黑白画布，切到「构图」可以拖动平移、滚轮缩放（透明区域会叠到白底），切到「分屏对比」可以同时看原图构图和黑白结果。工具栏带缩放倍率、像素网格、1 px 黑笔与橡皮以及撤销重做。顶部栏可随时切换浅色、深色、跟随系统主题，实时切换中英文，并支持开启「减少动态」。

![浅色主题工作台，显示鱿鱼集合 320 × 120 线稿预览与参数面板](docs/images/examples/zh-CN/workbench-light.png)

![深色主题分屏对比，左侧为构图框，右侧为 320 × 120 黑白输出](docs/images/examples/zh-CN/workbench-split.png)

![鱿鱼集合原图与五种黑白转换风格的对比](docs/images/examples/zh-CN/squid-party-presets.png)

| 风格 | 适合用在哪些图上 |
| --- | --- |
| 线稿 | 插画、卡通等轮廓清晰且带暗部色块的图，默认使用 |
| 墨水 | 使用 XDoG 差分提取连续线条，杂点较少 |
| 黑白阈值 | 文字、标志和已有线稿，支持手动阈值或自动 Otsu |
| Atkinson 抖动 | 照片和渐变，高光部分保留较多留白 |
| 网点 | 用规则的 Bayer 有序矩阵（`4×4` 或 `8×8`）表现明暗 |

右侧参数面板只显示当前风格用到的滑块，包括细节、去噪、线条粗细、阈值、网点尺寸和黑白反色，还可展开亮度、对比度和锐化调整。预览、PNG 导出和绘图计划使用同一份 320 × 120 位图。

[查看三组源图、五种风格输出、界面截图和素材署名](docs/images/README.zh-CN.md)

## 首次绘图

准备一块传统 ESP32 开发板（如 WROOM、WROVER、PICO，支持 Switch 1 和 2）或 ESP32-S3 开发板（仅支持 Switch 2）、一根支持数据传输的 USB 线以及一台 Nintendo Switch 主机。两套固件都兼容 UARTSwitchCon 1.2 串口协议（19200 波特率），ESP32-S3 同时监听 UART0 和原生 USB Serial/JTAG。芯片支持范围和配对细节见 [docs/hardware.zh-CN.md](docs/hardware.zh-CN.md)。

1. 插上开发板，在右侧参数面板刷新并选中串口。
2. 首次使用点击「烧录固件」。软件会自动识别芯片为 ESP32 或 ESP32-S3，并将对应合并固件写入 `0x0`，原有固件会被覆盖。
3. 点击「连接」打开串口，已配对的开发板会自动重连。首次配对可打开「手动控制 / 配对」，在 Switch 的「更改握法 / 顺序」界面按住「L + R 配对」，等待软件提示手柄已连接。长按板载 `BOOT` 键（`GPIO 0`）3 秒可清除配对信息。
4. 导入图片或选择示例，调好构图和风格，检查眼睛、细线和小字是否清楚，必要时用黑笔或橡皮修补像素。
5. 打开游戏涂鸦界面，清空画布，切到最小画笔并将光标停在 `(0, 0)`，关闭 Switch 自动休眠后点击「开始绘图」。默认按下和释放各 70 ms。绘图过程中可实时查看 `(行, 列)`，随时暂停、继续或停止，结束后可自动按 `−` 保存。

![烧录 ESP32 固件弹窗，显示 UARTSwitchCon 1.2 和串口 COM4](docs/images/examples/zh-CN/flash-dialog.png)

配对或烧录遇到问题时，见[常见问题排查](docs/hardware.zh-CN.md#常见问题)。

## 手动控制

方向键用来核对光标移动，「L + R 配对」用来连接 Switch。

![手动控制与配对弹窗，包含 Switch Pro 手柄常用按键](docs/images/examples/zh-CN/manual-control.png)

按键只在鼠标按住期间生效。松开鼠标、切换窗口、关闭弹窗或断开串口都会立刻释放输入。需要重新校准光标时，先停止绘图再打开手动控制。

## 本地开发

提交问题或建议请前往 [GitHub Issues](https://github.com/YaleCheng404/AutoSplatoon/issues/new/choose)。硬件相关反馈请附上开发板型号、系统、Switch 固件、游戏版本和完整日志。

环境要求见 [docs/building.md](docs/building.md)，CI 构建状态见 [GitHub Actions](https://github.com/YaleCheng404/AutoSplatoon/actions/workflows/build.yml)。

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

项目基于 [jiangotto/AutoSplatoon](https://github.com/jiangotto/AutoSplatoon) 等上游工作继续开发。代码采用 [GPL-3.0](LICENSE) 协议，第三方组件、固件、字体与素材声明见 [licenses/THIRD_PARTY.md](licenses/THIRD_PARTY.md)。Splatoon 相关角色版权归 Nintendo 所有。
