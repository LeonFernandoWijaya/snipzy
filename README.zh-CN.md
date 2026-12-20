<div align="center">

# Snipzy

**小巧的 Windows 截图工具。截取屏幕任意部分后，立即添加文字、形状、箭头、画笔、步骤编号和马赛克。**

[English](README.md) · [Bahasa Indonesia](README.id.md) · **简体中文** · [日本語](README.ja.md) · [Español](README.es.md)

[![下载 Windows 版](https://img.shields.io/badge/%E4%B8%8B%E8%BD%BD-Windows%2010%2F11%20%28x64%29-0078D4?style=for-the-badge)](https://github.com/LeonFernandoWijaya/snipzy/releases/latest/download/snipzy-windows-x64.exe)

[![最新版本](https://img.shields.io/github/v/release/LeonFernandoWijaya/snipzy?sort=semver)](https://github.com/LeonFernandoWijaya/snipzy/releases/latest)
[![CI](https://github.com/LeonFernandoWijaya/snipzy/actions/workflows/ci.yml/badge.svg)](https://github.com/LeonFernandoWijaya/snipzy/actions/workflows/ci.yml)
[![许可证: MIT](https://img.shields.io/badge/license-MIT-blue)](LICENSE)
![平台: Windows](https://img.shields.io/badge/platform-Windows-0078D4)

</div>

> 界面目前提供英文和印度尼西亚文。下文中的按钮名称使用英文界面上的文字。

## 为什么选择 Snipzy

- **轻量。** 单个便携 `.exe`，约 1 MB。无需安装程序、运行库或后台服务，等待时不占用 CPU。
- **截图后立即编辑。** 松开鼠标时编辑器就会打开，图片也已复制到剪贴板。
- **注重隐私。** 完全离线运行，不联网、不收集遥测数据、无需账号。
- **与 Windows 融为一体。** 毛玻璃风格，跟随系统主题、强调色、字体、显示缩放和文字大小。支持键盘操作和屏幕阅读器。

## 功能

| 工具                                | 作用                                                                                       |
| ----------------------------------- | ------------------------------------------------------------------------------------------ |
| **选择**（Select）                  | 选择、移动、调整任意标注的大小，或在创建后修改其样式                                       |
| **画笔**（Pen）                     | 自由绘制，线条自动平滑                                                                     |
| **荧光笔**（Highlighter）           | 宽而半透明的标记，拥有独立的颜色和粗细                                                     |
| **文字**（Text）                    | 直接在图片上输入。支持多行文字、表情符号和输入法                                           |
| **形状**（Shapes）                  | 矩形、圆角矩形、椭圆、三角形、直角三角形、菱形、平行四边形、五边形、六边形、八边形、星形和对话气泡。可选仅轮廓、浅色填充或实心填充，以及实线或虚线 |
| **直线和箭头**（Line and arrow）    | 普通直线、单向箭头或双向箭头，实线或虚线                                                   |
| **步骤编号**（Step number）         | 带编号的圆圈（1、2、3…），适合制作操作步骤说明。编号自动递增                               |
| **马赛克**（Pixelate）              | 隐藏密码和个人信息。复制或保存的图片中不会保留原始像素                                     |
| **橡皮擦**（Eraser）                | 单击或拖过标注即可删除                                                                     |

所有工具共用 8 种预设颜色和自定义取色器、5 档线条粗细，最多可撤销 200 步。Snipzy 会记住你上次使用的工具和样式。

可截取一个区域、单个窗口或整个屏幕。可复制到剪贴板或保存为 PNG。

## 安装

1. [下载 `snipzy-windows-x64.exe`](https://github.com/LeonFernandoWijaya/snipzy/releases/latest/download/snipzy-windows-x64.exe)。
2. 放到只有你自己能写入的文件夹，例如 `%LOCALAPPDATA%\Programs\Snipzy`。
3. 双击运行。如需开机自动启动，右键单击托盘图标并选择 **Start with Windows**。

> [!NOTE]
> 该 `.exe` 尚未进行代码签名，因此 Windows SmartScreen 可能会提示“Windows 已保护你的电脑”。请选择 **更多信息**，然后选择 **仍要运行**。如需校验文件，可将其哈希值与[发布页面](https://github.com/LeonFernandoWijaya/snipzy/releases/latest)上的 `.sha256` 文件进行比对：
>
> ```powershell
> Get-FileHash .\snipzy-windows-x64.exe -Algorithm SHA256
> ```

**系统要求：** Windows 10 或 11，64 位。毛玻璃效果需要 Windows 11 22H2 或更高版本，较旧版本会显示纯色背景。

## 使用方法

1. 在任意应用中按 <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>S</kbd>，或单击 **New**。
2. 拖动选择区域，单击选择某个窗口，或按 <kbd>Enter</kbd> 截取整个屏幕。
3. 编辑器会自动打开，截图也已复制好。
4. 选择工具并在图片上标注。工具栏第二行会显示当前工具或所选标注的选项。
5. 单击 **Copy** 或 **Save**。

### 在托盘中运行

关闭窗口后，Snipzy 会继续在通知区域（托盘）中运行，因此 <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>S</kbd> 在任何应用中都可以使用，尚未保存的标注也会保留。右键单击托盘图标可以截图、打开 Snipzy、开启或关闭 **Start with Windows**，或选择 **Quit** 退出。

### 键盘快捷键

| 按键                                                                   | 作用                                            |
| ---------------------------------------------------------------------- | ----------------------------------------------- |
| <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>S</kbd>                            | 在任意应用中截图                                |
| <kbd>Ctrl</kbd>+<kbd>N</kbd>                                           | 新建截图                                        |
| <kbd>V</kbd> <kbd>P</kbd> <kbd>H</kbd> <kbd>T</kbd> <kbd>R</kbd> <kbd>A</kbd> <kbd>N</kbd> <kbd>B</kbd> <kbd>E</kbd> | 选择、画笔、荧光笔、文字、形状、直线和箭头、步骤编号、马赛克、橡皮擦 |
| 绘制时按住 <kbd>Shift</kbd>                                           | 形状保持等边，直线按 45° 对齐                   |
| <kbd>Ctrl</kbd>+<kbd>C</kbd> / <kbd>Ctrl</kbd>+<kbd>S</kbd>            | 复制 / 保存图片                                 |
| <kbd>Ctrl</kbd>+<kbd>Z</kbd> / <kbd>Ctrl</kbd>+<kbd>Y</kbd>            | 撤销 / 重做                                     |
| <kbd>Delete</kbd>                                                      | 删除所选标注                                    |
| 方向键，<kbd>Shift</kbd>+方向键                                        | 将所选标注移动 1 px 或 10 px                    |
| <kbd>Enter</kbd> 或 <kbd>F2</kbd>                                      | 编辑所选文字                                    |
| <kbd>Esc</kbd> 或 <kbd>Ctrl</kbd>+<kbd>Enter</kbd>                     | 结束输入（<kbd>Enter</kbd> 用于换行）           |
| <kbd>Tab</kbd>，然后 <kbd>Enter</kbd>（截图时）                        | 用键盘选择窗口                                  |

### 命令行

| 选项     | 作用                                                   |
| -------- | ------------------------------------------------------ |
| `--snip` | 立即开始截图，适合配合桌面快捷方式的快捷键使用         |
| `--tray` | 在托盘中静默启动，供 **Start with Windows** 使用       |

如果 Snipzy 已经在运行，再次启动时会把命令转交给正在运行的实例。

## 隐私与数据

Snipzy 从不连接互联网。截图只保存在内存中，直到你复制或保存它。没有临时文件，也没有历史记录。日志中不包含任何图片或文字内容。

| 内容                   | 位置                                                                    |
| ---------------------- | ----------------------------------------------------------------------- |
| 设置                   | `%APPDATA%\Snipzy\config\settings.json`                                 |
| 日志（保留 7 天）      | `%LOCALAPPDATA%\Snipzy\data\logs`                                       |
| 开机启动               | `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` 中的 `Snipzy` 值，仅在开启时存在 |

Windows 显示语言为印度尼西亚文时，界面显示印度尼西亚文，其他情况显示英文。如需更改，请先退出 Snipzy，再将 `settings.json` 中的 `"language"` 改为 `"en"` 或 `"id"`。

**卸载方法：** 关闭 **Start with Windows**，在托盘菜单中选择 **Quit**，然后删除 `snipzy.exe` 以及 `%APPDATA%\Snipzy` 和 `%LOCALAPPDATA%\Snipzy` 文件夹。

## 从源码构建

Rust 版本固定在 `rust-toolchain.toml` 中，由 `rustup` 自动安装。

**在 Windows 上**，需要 [rustup](https://rustup.rs) 和 Visual Studio Build Tools（工作负载 _Desktop development with C++_）：

```powershell
cargo run                                   # 开发版本
cargo test --workspace
cargo build --release --package snipzy      # 输出：target\release\snipzy.exe
```

**在 macOS 或 Linux 上**，通过 Docker 交叉编译：

```bash
docker run --rm -v "$PWD":/src -w /src rust:1.100.1-slim-trixie sh -c '
  apt-get update -qq && apt-get install -y -qq gcc-mingw-w64-x86-64 &&
  rustup target add x86_64-pc-windows-gnu &&
  cargo build --release --package snipzy --target x86_64-pc-windows-gnu --locked &&
  mkdir -p dist && cp target/x86_64-pc-windows-gnu/release/snipzy.exe dist/'
```

提交更改前请运行：

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo deny check
```

项目结构、设计文档和发布流程请参阅[英文 README](README.md#build-from-source)。

## 参与贡献

欢迎提交问题报告和拉取请求。请注明 Windows 版本和复现步骤。界面中的新文字需要同时添加到 `crates/ui/locales/en.txt` 和 `crates/ui/locales/id.txt`。

## 许可证

[MIT](LICENSE) © 2026 Leon Fernando Wijaya
