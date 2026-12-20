<div align="center">

# Snipzy

**Windows 用の小さなスクリーンショットツール。画面のどこでもキャプチャして、すぐにテキスト、図形、矢印、ペン、ステップ番号、モザイクを書き込めます。**

[English](README.md) · [Bahasa Indonesia](README.id.md) · [简体中文](README.zh-CN.md) · **日本語** · [Español](README.es.md)

[![Windows 版をダウンロード](https://img.shields.io/badge/%E3%83%80%E3%82%A6%E3%83%B3%E3%83%AD%E3%83%BC%E3%83%89-Windows%2010%2F11%20%28x64%29-0078D4?style=for-the-badge)](https://github.com/LeonFernandoWijaya/snipzy/releases/latest/download/snipzy-windows-x64.exe)

[![最新リリース](https://img.shields.io/github/v/release/LeonFernandoWijaya/snipzy?sort=semver)](https://github.com/LeonFernandoWijaya/snipzy/releases/latest)
[![CI](https://github.com/LeonFernandoWijaya/snipzy/actions/workflows/ci.yml/badge.svg)](https://github.com/LeonFernandoWijaya/snipzy/actions/workflows/ci.yml)
[![ライセンス: MIT](https://img.shields.io/badge/license-MIT-blue)](LICENSE)
![プラットフォーム: Windows](https://img.shields.io/badge/platform-Windows-0078D4)

</div>

> 現在、画面表示は英語とインドネシア語に対応しています。以下のボタン名は英語表示のものです。

## Snipzy の特長

- **軽量。** 約 1 MB のポータブルな `.exe` ひとつだけ。インストーラー、ランタイム、常駐サービスは不要で、待機中は CPU を使いません。
- **キャプチャ後すぐに編集。** マウスを離すとエディターが開き、画像はすでにクリップボードにコピーされています。
- **プライバシー重視。** 完全オフラインで動作し、ネットワーク通信、テレメトリ、アカウントはありません。
- **Windows になじむデザイン。** すりガラス風の外観が、テーマ、アクセントカラー、フォント、表示スケール、文字サイズに合わせて変わります。キーボード操作とスクリーンリーダーにも対応しています。

## 機能

| ツール                                  | できること                                                                                 |
| --------------------------------------- | ------------------------------------------------------------------------------------------ |
| **選択**（Select）                      | 注釈の選択、移動、サイズ変更。作成後にスタイルを変えることもできます                       |
| **ペン**（Pen）                         | 自由に描画。線は自動でなめらかになります                                                   |
| **蛍光ペン**（Highlighter）             | 幅広で半透明のマーカー。色と太さはペンとは別に設定できます                                 |
| **テキスト**（Text）                    | 画像に直接入力。複数行、絵文字、IME に対応                                                 |
| **図形**（Shapes）                      | 四角形、角丸四角形、楕円、三角形、直角三角形、ひし形、平行四辺形、五角形、六角形、八角形、星形、吹き出し。枠線のみ、薄い塗り、塗りつぶしと、実線または破線を選べます |
| **直線と矢印**（Line and arrow）        | 直線、矢印、両矢印。実線または破線                                                         |
| **ステップ番号**（Step number）         | 番号付きの円（1、2、3…）。手順の説明に便利で、番号は自動で増えます                         |
| **モザイク**（Pixelate）                | パスワードや個人情報を隠します。コピーまたは保存した画像には元のピクセルが残りません       |
| **消しゴム**（Eraser）                  | 注釈をクリックするか、なぞると削除できます                                                 |

すべてのツールで 8 色のプリセットとカスタムカラー、5 段階の線の太さが使え、最大 200 回まで元に戻せます。最後に使ったツールとスタイルは記憶されます。

範囲、ウィンドウ、画面全体のいずれかをキャプチャし、クリップボードへのコピーまたは PNG での保存ができます。

## インストール

1. [`snipzy-windows-x64.exe` をダウンロード](https://github.com/LeonFernandoWijaya/snipzy/releases/latest/download/snipzy-windows-x64.exe)します。
2. 自分だけが書き込めるフォルダーに置きます。例：`%LOCALAPPDATA%\Programs\Snipzy`
3. ダブルクリックで起動します。Windows の起動時に自動で起動するには、トレイアイコンを右クリックして **Start with Windows** を選びます。

> [!NOTE]
> この `.exe` にはまだコード署名がないため、Windows SmartScreen に「Windows によって PC が保護されました」と表示されることがあります。**詳細情報** を選び、**実行** を選んでください。ファイルを確認するには、[リリースページ](https://github.com/LeonFernandoWijaya/snipzy/releases/latest)の `.sha256` ファイルとハッシュ値を比較します。
>
> ```powershell
> Get-FileHash .\snipzy-windows-x64.exe -Algorithm SHA256
> ```

**動作環境：** Windows 10 または 11（64 ビット）。すりガラス効果には Windows 11 22H2 以降が必要です。それより古いバージョンでは単色の背景になります。

## 使い方

1. どのアプリからでも <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>S</kbd> を押すか、**New** をクリックします。
2. ドラッグで範囲を選ぶか、ウィンドウをクリックするか、<kbd>Enter</kbd> で画面全体をキャプチャします。
3. エディターが自動で開き、スクリーンショットはすでにコピーされています。
4. ツールを選んで画像に書き込みます。ツールバーの 2 行目には、使用中のツールまたは選択中の注釈のオプションが表示されます。
5. **Copy** または **Save** をクリックします。

### トレイで常駐

ウィンドウを閉じても Snipzy は通知領域（トレイ）で動き続けるため、どのアプリからでも <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>S</kbd> が使えます。保存していない注釈も残ります。トレイアイコンを右クリックすると、スクリーンショットの撮影、Snipzy を開く、**Start with Windows** のオン・オフ、**Quit**（終了）を選べます。

### キーボードショートカット

| キー                                                                   | 動作                                            |
| ---------------------------------------------------------------------- | ----------------------------------------------- |
| <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>S</kbd>                            | どのアプリからでもスクリーンショット            |
| <kbd>Ctrl</kbd>+<kbd>N</kbd>                                           | 新しいスクリーンショット                        |
| <kbd>V</kbd> <kbd>P</kbd> <kbd>H</kbd> <kbd>T</kbd> <kbd>R</kbd> <kbd>A</kbd> <kbd>N</kbd> <kbd>B</kbd> <kbd>E</kbd> | 選択、ペン、蛍光ペン、テキスト、図形、直線と矢印、ステップ番号、モザイク、消しゴム |
| 描画中に <kbd>Shift</kbd>                                              | 図形の縦横をそろえる、直線を 45° 単位にする     |
| <kbd>Ctrl</kbd>+<kbd>C</kbd> / <kbd>Ctrl</kbd>+<kbd>S</kbd>            | 画像をコピー / 保存                             |
| <kbd>Ctrl</kbd>+<kbd>Z</kbd> / <kbd>Ctrl</kbd>+<kbd>Y</kbd>            | 元に戻す / やり直し                             |
| <kbd>Delete</kbd>                                                      | 選択中の注釈を削除                              |
| 矢印キー、<kbd>Shift</kbd>+矢印キー                                    | 選択中の注釈を 1 px または 10 px 移動           |
| <kbd>Enter</kbd> または <kbd>F2</kbd>                                  | 選択中のテキストを編集                          |
| <kbd>Esc</kbd> または <kbd>Ctrl</kbd>+<kbd>Enter</kbd>                 | 入力を終了（<kbd>Enter</kbd> は改行）           |
| <kbd>Tab</kbd> のあと <kbd>Enter</kbd>（キャプチャ中）                 | キーボードでウィンドウを選択                    |

### コマンドライン

| オプション | 動作                                                                  |
| ---------- | --------------------------------------------------------------------- |
| `--snip`   | すぐにキャプチャを開始。デスクトップのショートカットキーに便利        |
| `--tray`   | トレイで静かに起動。**Start with Windows** が使用します               |

Snipzy がすでに起動している場合、2 回目の起動で渡したコマンドは実行中の Snipzy に引き継がれます。

## プライバシーとデータ

Snipzy がインターネットに接続することはありません。スクリーンショットはコピーまたは保存するまでメモリ上にだけ存在し、一時ファイルや履歴は作られません。ログに画像やテキストの内容は含まれません。

| 内容                       | 場所                                                                    |
| -------------------------- | ----------------------------------------------------------------------- |
| 設定                       | `%APPDATA%\Snipzy\config\settings.json`                                 |
| ログ（7 日間保存）         | `%LOCALAPPDATA%\Snipzy\data\logs`                                       |
| Windows 起動時に実行       | `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` の値 `Snipzy`（オンにしたときのみ） |

Windows の表示言語がインドネシア語ならインドネシア語、それ以外は英語で表示されます。変更するには、Snipzy を終了してから `settings.json` の `"language"` を `"en"` または `"id"` にします。

**アンインストール：** **Start with Windows** をオフにし、トレイメニューで **Quit** を選んでから、`snipzy.exe` と `%APPDATA%\Snipzy`、`%LOCALAPPDATA%\Snipzy` フォルダーを削除します。

## ソースからビルド

Rust のバージョンは `rust-toolchain.toml` で固定され、`rustup` が自動でインストールします。

**Windows では**、[rustup](https://rustup.rs) と Visual Studio Build Tools（ワークロード _Desktop development with C++_）が必要です。

```powershell
cargo run                                   # 開発版
cargo test --workspace
cargo build --release --package snipzy      # 出力：target\release\snipzy.exe
```

**macOS または Linux では**、Docker でクロスコンパイルします。

```bash
docker run --rm -v "$PWD":/src -w /src rust:1.100.1-slim-trixie sh -c '
  apt-get update -qq && apt-get install -y -qq gcc-mingw-w64-x86-64 &&
  rustup target add x86_64-pc-windows-gnu &&
  cargo build --release --package snipzy --target x86_64-pc-windows-gnu --locked &&
  mkdir -p dist && cp target/x86_64-pc-windows-gnu/release/snipzy.exe dist/'
```

変更を送る前に、次を実行してください。

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo deny check
```

プロジェクト構成、設計資料、リリース手順は[英語版 README](README.md#build-from-source) を参照してください。

## コントリビュート

バグ報告やプルリクエストを歓迎します。Windows のバージョンと再現手順を添えてください。画面に新しい文言を追加する場合は、`crates/ui/locales/en.txt` と `crates/ui/locales/id.txt` の両方に追加してください。

## ライセンス

[MIT](LICENSE) © 2026 Leon Fernando Wijaya
