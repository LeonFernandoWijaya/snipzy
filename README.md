<div align="center">

# Snipzy

**A tiny screenshot tool for Windows. Grab any part of the screen, then mark it up right away
with text, shapes, arrows, pens, step numbers and pixelation.**

**English** · [Bahasa Indonesia](README.id.md) · [简体中文](README.zh-CN.md) · [日本語](README.ja.md) · [Español](README.es.md)

[![Download for Windows](https://img.shields.io/badge/Download-Windows%2010%2F11%20%28x64%29-0078D4?style=for-the-badge)](https://github.com/LeonFernandoWijaya/snipzy/releases/latest/download/snipzy-windows-x64.exe)

[![Latest release](https://img.shields.io/github/v/release/LeonFernandoWijaya/snipzy?sort=semver)](https://github.com/LeonFernandoWijaya/snipzy/releases/latest)
[![CI](https://github.com/LeonFernandoWijaya/snipzy/actions/workflows/ci.yml/badge.svg)](https://github.com/LeonFernandoWijaya/snipzy/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue)](LICENSE)
![Platform: Windows](https://img.shields.io/badge/platform-Windows-0078D4)

</div>

<!-- Add a screenshot taken on real Windows here, for example: ![Snipzy](docs/screenshot.png) -->

## Why Snipzy

- **Light.** One portable `.exe` of about 1 MB. No installer, no runtime and no background
  service. It uses no CPU while it waits.
- **Edit straight after the capture.** When you let go of the mouse, the editor opens and the
  image is already on your clipboard.
- **Private.** It works fully offline, with no network access, telemetry or account.
- **Fits Windows.** Frosted-glass look that follows your theme, accent color, font, display
  scaling and text size. Works with the keyboard and with screen readers.

## Features

| Tool                | What it does                                                                                          |
| ------------------- | ----------------------------------------------------------------------------------------------------- |
| **Select**          | Select, move and resize any annotation, or change its style afterwards                                |
| **Pen**             | Freehand drawing with smoothed strokes                                                                 |
| **Highlighter**     | Wide, see-through marker with its own color and thickness                                             |
| **Text**            | Type on the image. Multi-line text, emoji and IME input are supported                                 |
| **Shapes**          | Rectangle, rounded rectangle, ellipse, triangle, right triangle, diamond, parallelogram, pentagon, hexagon, octagon, star and speech bubble. Outline, light fill or solid fill, and solid or dashed lines |
| **Line and arrow**  | Plain line, arrow or double arrow, solid or dashed                                                     |
| **Step number**     | Numbered circles (1, 2, 3…) for walkthroughs. The number goes up by itself                            |
| **Pixelate**        | Hides passwords and personal data. The original pixels are not kept in the copied or saved image      |
| **Eraser**          | Click or drag across annotations to remove them                                                       |

All tools share 8 preset colors plus a custom color picker, 5 line thicknesses, and up to 200
undo steps. Snipzy remembers your last tool and style.

Capture an area, a single window or the whole screen. Copy to the clipboard or save as PNG.

## Install

1. [Download `snipzy-windows-x64.exe`](https://github.com/LeonFernandoWijaya/snipzy/releases/latest/download/snipzy-windows-x64.exe).
2. Put it in a folder that only you can write to, for example
   `%LOCALAPPDATA%\Programs\Snipzy`.
3. Double-click it. To start Snipzy with Windows, right-click its tray icon and choose
   **Start with Windows**.

> [!NOTE]
> The `.exe` is not code-signed yet, so Windows SmartScreen may say "Windows protected your PC".
> Choose **More info**, then **Run anyway**. To check the file, compare its hash with the
> `.sha256` file on the [release page](https://github.com/LeonFernandoWijaya/snipzy/releases/latest):
>
> ```powershell
> Get-FileHash .\snipzy-windows-x64.exe -Algorithm SHA256
> ```

**Requirements:** Windows 10 or 11, 64-bit. The glass effect needs Windows 11 22H2 or newer.
On older versions the background is solid.

## How to use

1. Press <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>S</kbd> from any app, or click **New**.
2. Drag to select an area, click a window, or press <kbd>Enter</kbd> for the whole screen.
3. The editor opens by itself and the screenshot is already copied.
4. Pick a tool and mark up the image. The second toolbar row shows the options for the current
   tool or for the selected annotation.
5. Press **Copy** or **Save**.

### Runs in the tray

Closing the window keeps Snipzy in the notification area (tray), so
<kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>S</kbd> keeps working from any app. Your unsaved
annotations are kept too. Right-click the tray icon to take a screenshot, open Snipzy, turn
**Start with Windows** on or off, or **Quit**.

### Keyboard shortcuts

| Keys                                                                   | Action                                          |
| ---------------------------------------------------------------------- | ----------------------------------------------- |
| <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>S</kbd>                            | Take a screenshot from any app                  |
| <kbd>Ctrl</kbd>+<kbd>N</kbd>                                           | New screenshot                                  |
| <kbd>V</kbd> <kbd>P</kbd> <kbd>H</kbd> <kbd>T</kbd> <kbd>R</kbd> <kbd>A</kbd> <kbd>N</kbd> <kbd>B</kbd> <kbd>E</kbd> | Select, Pen, Highlighter, Text, Shapes, Line and arrow, Step number, Pixelate, Eraser |
| <kbd>Shift</kbd> while drawing                                         | Equal sides for shapes, 45° steps for lines     |
| <kbd>Ctrl</kbd>+<kbd>C</kbd> / <kbd>Ctrl</kbd>+<kbd>S</kbd>            | Copy / save the image                           |
| <kbd>Ctrl</kbd>+<kbd>Z</kbd> / <kbd>Ctrl</kbd>+<kbd>Y</kbd>            | Undo / redo                                     |
| <kbd>Delete</kbd>                                                      | Delete the selected annotation                  |
| Arrow keys, <kbd>Shift</kbd>+arrow keys                                | Move the selected annotation by 1 px or 10 px   |
| <kbd>Enter</kbd> or <kbd>F2</kbd>                                      | Edit the selected text                          |
| <kbd>Esc</kbd> or <kbd>Ctrl</kbd>+<kbd>Enter</kbd>                     | Finish typing (<kbd>Enter</kbd> adds a new line) |
| <kbd>Tab</kbd>, then <kbd>Enter</kbd> (while capturing)                | Choose a window with the keyboard               |

### Command line

| Option   | What it does                                                         |
| -------- | -------------------------------------------------------------------- |
| `--snip` | Start capturing right away. Handy for a desktop shortcut key         |
| `--tray` | Start quietly in the tray. Used by **Start with Windows**            |

If Snipzy is already running, a second launch passes the command to it.

## Privacy and data

Snipzy never connects to the internet. Screenshots stay in memory until you copy or save them.
There are no temporary files and no history. Logs contain no image or text content.

| What               | Where                                                                   |
| ------------------ | ----------------------------------------------------------------------- |
| Settings           | `%APPDATA%\Snipzy\config\settings.json`                                 |
| Logs (kept 7 days) | `%LOCALAPPDATA%\Snipzy\data\logs`                                       |
| Start with Windows | Value `Snipzy` in `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, only when turned on |

The interface follows the Windows display language (English or Indonesian). To change it,
quit Snipzy and set `"language"` in `settings.json` to `"en"` or `"id"`.

**To uninstall:** turn off **Start with Windows**, choose **Quit** in the tray menu, then delete
`snipzy.exe` and the folders `%APPDATA%\Snipzy` and `%LOCALAPPDATA%\Snipzy`.

## Build from source

The Rust version is pinned in `rust-toolchain.toml` and installed by `rustup`.

**On Windows**, with [rustup](https://rustup.rs) and Visual Studio Build Tools (workload
_Desktop development with C++_):

```powershell
cargo run                                   # development build
cargo test --workspace
cargo build --release --package snipzy      # output: target\release\snipzy.exe
```

**On macOS or Linux**, cross-compile with Docker:

```bash
docker run --rm -v "$PWD":/src -w /src rust:1.100.1-slim-trixie sh -c '
  apt-get update -qq && apt-get install -y -qq gcc-mingw-w64-x86-64 &&
  rustup target add x86_64-pc-windows-gnu &&
  cargo build --release --package snipzy --target x86_64-pc-windows-gnu --locked &&
  mkdir -p dist && cp target/x86_64-pc-windows-gnu/release/snipzy.exe dist/'
```

Before sending a change, run:

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo deny check
```

### Project layout

```text
crates/
  core/      Documents, annotations, editor, undo, geometry, image processing. No I/O, no OS calls.
  storage/   Atomic saving of PNG files and settings.
  win32/     Safe wrappers for Win32, Direct2D, DirectWrite, DWM and the tray. The only crate with `unsafe`.
  ui/        Main window, toolbar, preview, capture overlay, theme and translations (`locales/`).
  app/       Entry point: wiring, logging and crash reports.
```

Design notes are in [`docs/`](docs) (in Indonesian): [design system](docs/design-system.md),
[threat model](docs/threat-model.md) and the [architecture decisions](docs/adr).

### Releasing

1. Update `version` in `Cargo.toml`, `Cargo.lock` and [`CHANGELOG.md`](CHANGELOG.md).
2. Push a `v*` tag. The `release.yml` workflow builds `snipzy-windows-x64.exe` and its
   `.sha256` checksum into a draft release.
3. Publish the draft. The download button above always points to the newest published release.

## Contributing

Bug reports and pull requests are welcome. Please describe the Windows version and steps to
reproduce. New text in the interface needs an entry in both `crates/ui/locales/en.txt` and
`crates/ui/locales/id.txt`.

## License

[MIT](LICENSE) © 2026 Leon Fernando Wijaya
