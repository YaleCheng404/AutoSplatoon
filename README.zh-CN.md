# AutoSplatoon

[English](README.md) | 简体中文

AutoSplatoon 可以把图片转成 320 × 120 黑白斯普拉遁广场涂鸦，再通过串口控制传统 ESP32 或 ESP32-S3 模拟无线 Switch Pro 手柄自动绘制。如果只做图，构图、转黑白、逐像素修图和导出 PNG 都能在电脑上离线完成，不需要连接开发板。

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

软件自带 `espflash` 烧录器和校验过的固件：`v2.0.0` 发行包内置传统 ESP32 固件，当前 `master` 分支已内置传统 ESP32（经典蓝牙，支持 Switch 1 和 2）与 ESP32-S3（BLE，仅支持 Switch 2）两套 Rust 固件。Linux 没有 FUSE 时，可运行 `APPIMAGE_EXTRACT_AND_RUN=1 ./AutoSplatoon_2.0.0_amd64.AppImage`，也可以直接解压 `.tar.gz` 运行。

## 准备图片

把 PNG、JPG、WebP、BMP、GIF、TIFF 或 SVG 图片拖进窗口、点击导入区选文件，或者直接点选内置的三组示例图：鱿鱼集合、墨迹派对和手柄线稿。打开图片后，也能通过「导入图片」旁的下拉箭头切换示例。

![AutoSplatoon 中文示例图库，包含鱿鱼集合、墨迹派对和手柄线稿](docs/images/examples/zh-CN/sample-gallery.png)

界面提供三个视图：「预览」看最终 320 × 120 黑白画布，「构图」用拖动和滚轮调整取景范围（透明区域默认铺白底），「分屏对比」同时对照构图框和黑白结果。画布工具栏带有缩放倍率、像素网格、1 px 黑笔/橡皮和撤销重做；顶栏可以切换浅色、深色、跟随系统主题，实时切换中英文，并开关「减少动态」。

![浅色主题工作台，显示鱿鱼集合 320 × 120 线稿预览与参数面板](docs/images/examples/zh-CN/workbench-light.png)

![深色主题分屏对比，左侧为构图框，右侧为 320 × 120 黑白输出](docs/images/examples/zh-CN/workbench-split.png)

![鱿鱼集合原图与五种黑白转换风格的对比](docs/images/examples/zh-CN/squid-party-presets.png)

| 风格 | 适用场景 |
| --- | --- |
| 线稿 | 轮廓清晰、带暗部色块的插画和卡通（默认） |
| 墨水 | 用 XDoG 差分提取连续线条，杂点更少 |
| 黑白阈值 | 文字、标志和已有线稿，支持手动阈值或自动 Otsu |
| Atkinson 抖动 | 照片和渐变，高光区保留更多留白 |
| 网点 | 用规则的 Bayer 有序矩阵（`4×4` 或 `8×8`）表现灰度 |

右侧参数面板只列出当前风格用到的选项，包括细节、去噪、线条粗细、阈值、网点尺寸和黑白反色，下方可展开亮度、对比度和锐化。预览、PNG 导出和绘图计划共用同一份 320 × 120 位图。

[查看三组源图、五种风格输出、界面截图和素材署名](docs/images/README.zh-CN.md)

## 首次绘图

准备一块传统 ESP32（如 WROOM、WROVER、PICO，支持 Switch 1 和 2）或 ESP32-S3（仅支持 Switch 2）开发板、一根能传数据的 USB 线和一台 Nintendo Switch。两套固件都兼容 UARTSwitchCon 1.2 串口协议（19200 波特率），ESP32-S3 还能直接走原生 USB Serial/JTAG 通信。芯片支持范围和配对细节见 [docs/hardware.zh-CN.md](docs/hardware.zh-CN.md)。

1. 插上开发板，在右侧参数面板刷新并选中串口。
2. 首次使用点击「烧录固件」。软件会自动识别芯片是 ESP32 还是 ESP32-S3，把对应的合并固件写入 `0x0`（原有固件会被覆盖）。
3. 点击「连接」打开串口，然后在 Switch 上进入「更改握法 / 顺序」界面：
   - **ESP32-S3（Switch 2）**：进入界面后会自动通过 BLE 发现并连接，不需要手动按「L + R 配对」。
   - **传统 ESP32（Switch 1 和 2）**：打开「手动控制 / 配对」，按住「L + R 配对」直到软件提示手柄已连接。
   两套固件都不保存历史配对记录，每次上电或断开都会回到全新配对状态。
4. 导入图片或选择示例，调好构图和风格，检查眼睛、细线和小字是否清楚，必要时用黑笔或橡皮修补像素。
5. 进入游戏涂鸦界面，清空画布，选最小画笔并把光标停在 `(0, 0)`，关闭 Switch 自动休眠后点击「开始绘图」。默认按键间隔为 40 ms（按下和释放各 40 ms，可在参数面板 20–500 ms 范围内调整）。绘制过程中可以查看实时 `(行, 列)`，随时暂停、继续或停止，结束后也可自动按 `−` 保存。

![烧录 ESP32 固件弹窗，显示 UARTSwitchCon 1.2 和串口 COM4](docs/images/examples/zh-CN/flash-dialog.png)

配对或烧录遇到问题时，见[常见问题排查](docs/hardware.zh-CN.md#常见问题)。

## 手动控制

用方向键和手柄按键图标测试按键、核对光标位置。传统 ESP32 配对时在这里按住「L + R 配对」，ESP32-S3 在 Switch 2 上一般无需手动按配对。

![手动控制与配对弹窗，包含 Switch Pro 手柄常用按键](docs/images/examples/zh-CN/manual-control.png)

按键只在鼠标按住期间有效；松开鼠标、切走窗口、关闭弹窗或断开串口都会立刻释放输入。需要重新校准光标时，先停止绘图再打开手动控制。

## 本地开发

反馈问题或提建议请前往 [GitHub Issues](https://github.com/YaleCheng404/AutoSplatoon/issues/new/choose)。硬件问题请附上开发板型号、系统、Switch 固件、游戏版本和完整日志。

编译环境见 [docs/building.md](docs/building.md)，CI 构建状态见 [GitHub Actions](https://github.com/YaleCheng404/AutoSplatoon/actions/workflows/build.yml)。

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
