<div align="center">

# Snipzy

**Aplikasi screenshot mungil untuk Windows. Ambil bagian layar mana pun, lalu langsung beri
teks, bentuk, panah, coretan, nomor langkah, dan sensor.**

[English](README.md) · **Bahasa Indonesia** · [简体中文](README.zh-CN.md) · [日本語](README.ja.md) · [Español](README.es.md)

[![Download untuk Windows](https://img.shields.io/badge/Download-Windows%2010%2F11%20%28x64%29-0078D4?style=for-the-badge)](https://github.com/LeonFernandoWijaya/snipzy/releases/latest/download/snipzy-windows-x64.exe)

[![Rilis terbaru](https://img.shields.io/github/v/release/LeonFernandoWijaya/snipzy?sort=semver)](https://github.com/LeonFernandoWijaya/snipzy/releases/latest)
[![CI](https://github.com/LeonFernandoWijaya/snipzy/actions/workflows/ci.yml/badge.svg)](https://github.com/LeonFernandoWijaya/snipzy/actions/workflows/ci.yml)
[![Lisensi: MIT](https://img.shields.io/badge/license-MIT-blue)](LICENSE)
![Platform: Windows](https://img.shields.io/badge/platform-Windows-0078D4)

</div>

## Kenapa Snipzy

- **Ringan.** Satu file `.exe` portabel sekitar 1 MB. Tanpa installer, tanpa runtime, dan tanpa
  service di background. Tidak memakai CPU selama menunggu.
- **Langsung edit setelah mengambil layar.** Begitu tombol mouse dilepas, editor terbuka dan
  gambarnya sudah ada di clipboard.
- **Privat.** Sepenuhnya offline: tanpa akses internet, telemetry, atau akun.
- **Menyatu dengan Windows.** Tampilan kaca buram (frosted glass) yang mengikuti tema, warna
  aksen, font, skala layar, dan ukuran teks. Bisa dipakai dengan keyboard dan pembaca layar.

## Fitur

| Alat                 | Fungsi                                                                                                  |
| -------------------- | ------------------------------------------------------------------------------------------------------- |
| **Pilih**            | Memilih, memindah, dan mengubah ukuran anotasi, atau mengganti gayanya setelah dibuat                   |
| **Pena**             | Coretan bebas dengan garis yang dihaluskan                                                              |
| **Stabilo**          | Penanda lebar dan transparan, dengan warna dan ketebalan sendiri                                        |
| **Teks**             | Mengetik langsung di gambar. Mendukung banyak baris, emoji, dan IME                                     |
| **Bentuk**           | Persegi panjang, persegi sudut bulat, elips, segitiga, segitiga siku-siku, belah ketupat, jajar genjang, segi lima, segi enam, segi delapan, bintang, dan balon teks. Garis tepi saja, isi transparan, atau isi penuh, dengan garis utuh atau putus-putus |
| **Garis dan panah**  | Garis biasa, panah, atau panah dua arah, utuh atau putus-putus                                          |
| **Nomor langkah**    | Lingkaran bernomor (1, 2, 3…) untuk panduan langkah demi langkah. Nomornya naik sendiri                 |
| **Sensor**           | Menyamarkan password dan data pribadi. Pixel aslinya tidak ikut tersimpan di gambar yang disalin atau disimpan |
| **Penghapus**        | Klik atau seret melewati anotasi untuk menghapusnya                                                     |

Semua alat memakai 8 warna siap pakai ditambah pemilih warna bebas, 5 tingkat ketebalan, dan
sampai 200 langkah urungkan. Snipzy mengingat alat dan gaya terakhir yang Anda pakai.

Ambil satu area, satu jendela, atau seluruh layar. Salin ke clipboard atau simpan sebagai PNG.

## Instalasi

1. [Download `snipzy-windows-x64.exe`](https://github.com/LeonFernandoWijaya/snipzy/releases/latest/download/snipzy-windows-x64.exe).
2. Taruh di folder yang hanya bisa ditulis oleh Anda, misalnya
   `%LOCALAPPDATA%\Programs\Snipzy`.
3. Klik dua kali. Agar Snipzy berjalan saat Windows mulai, klik kanan ikon tray-nya lalu pilih
   **Jalankan saat Windows mulai**.

> [!NOTE]
> File `.exe` belum ditandatangani (code signing), jadi Windows SmartScreen mungkin menampilkan
> "Windows protected your PC". Pilih **More info**, lalu **Run anyway**. Untuk memeriksa file,
> bandingkan hash-nya dengan file `.sha256` di
> [halaman rilis](https://github.com/LeonFernandoWijaya/snipzy/releases/latest):
>
> ```powershell
> Get-FileHash .\snipzy-windows-x64.exe -Algorithm SHA256
> ```

**Kebutuhan sistem:** Windows 10 atau 11, 64-bit. Efek kaca butuh Windows 11 22H2 atau lebih
baru. Di versi lebih lama latarnya solid.

## Cara pakai

1. Tekan <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>S</kbd> dari aplikasi mana pun, atau klik **Baru**.
2. Tarik untuk memilih area, klik satu jendela, atau tekan <kbd>Enter</kbd> untuk seluruh layar.
3. Editor terbuka otomatis dan screenshot sudah tersalin.
4. Pilih alat lalu tandai gambarnya. Baris kedua toolbar menampilkan pilihan untuk alat yang
   aktif atau untuk anotasi yang dipilih.
5. Tekan **Salin** atau **Simpan**.

### Berjalan di tray

Menutup window membuat Snipzy tetap berjalan di area notifikasi (tray), sehingga
<kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>S</kbd> tetap bisa dipakai dari aplikasi mana pun. Anotasi
yang belum disimpan juga tetap ada. Klik kanan ikon tray untuk mengambil screenshot, membuka
Snipzy, menyalakan atau mematikan **Jalankan saat Windows mulai**, atau **Keluar**.

### Pintasan keyboard

| Tombol                                                                 | Fungsi                                          |
| ---------------------------------------------------------------------- | ----------------------------------------------- |
| <kbd>Ctrl</kbd>+<kbd>Alt</kbd>+<kbd>S</kbd>                            | Ambil screenshot dari aplikasi mana pun         |
| <kbd>Ctrl</kbd>+<kbd>N</kbd>                                           | Screenshot baru                                 |
| <kbd>V</kbd> <kbd>P</kbd> <kbd>H</kbd> <kbd>T</kbd> <kbd>R</kbd> <kbd>A</kbd> <kbd>N</kbd> <kbd>B</kbd> <kbd>E</kbd> | Pilih, Pena, Stabilo, Teks, Bentuk, Garis dan panah, Nomor langkah, Sensor, Penghapus |
| <kbd>Shift</kbd> sambil menggambar                                     | Sisi bentuk sama panjang, sudut garis kelipatan 45° |
| <kbd>Ctrl</kbd>+<kbd>C</kbd> / <kbd>Ctrl</kbd>+<kbd>S</kbd>            | Salin / simpan gambar                           |
| <kbd>Ctrl</kbd>+<kbd>Z</kbd> / <kbd>Ctrl</kbd>+<kbd>Y</kbd>            | Urungkan / ulangi                               |
| <kbd>Delete</kbd>                                                      | Hapus anotasi yang dipilih                      |
| Panah, <kbd>Shift</kbd>+panah                                          | Geser anotasi yang dipilih 1 px atau 10 px      |
| <kbd>Enter</kbd> atau <kbd>F2</kbd>                                    | Ubah teks yang dipilih                          |
| <kbd>Esc</kbd> atau <kbd>Ctrl</kbd>+<kbd>Enter</kbd>                   | Selesai mengetik (<kbd>Enter</kbd> membuat baris baru) |
| <kbd>Tab</kbd>, lalu <kbd>Enter</kbd> (saat mengambil layar)           | Pilih jendela dengan keyboard                   |

### Baris perintah

| Opsi     | Fungsi                                                                    |
| -------- | ------------------------------------------------------------------------- |
| `--snip` | Langsung mulai mengambil layar. Cocok untuk shortcut key di desktop       |
| `--tray` | Mulai diam-diam di tray. Dipakai oleh **Jalankan saat Windows mulai**     |

Jika Snipzy sudah berjalan, perintah dari peluncuran kedua diteruskan ke Snipzy yang sudah
berjalan itu.

## Privasi dan data

Snipzy tidak pernah terhubung ke internet. Screenshot hanya ada di memori sampai Anda
menyalin atau menyimpannya. Tidak ada file sementara dan tidak ada riwayat. Log tidak berisi
gambar maupun teks.

| Isi                          | Lokasi                                                                  |
| ---------------------------- | ----------------------------------------------------------------------- |
| Pengaturan                   | `%APPDATA%\Snipzy\config\settings.json`                                 |
| Log (disimpan 7 hari)        | `%LOCALAPPDATA%\Snipzy\data\logs`                                       |
| Jalankan saat Windows mulai  | Nilai `Snipzy` di `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, hanya jika dinyalakan |

Bahasa tampilan mengikuti bahasa Windows (Indonesia atau Inggris). Untuk mengubahnya, keluar
dari Snipzy lalu ubah `"language"` di `settings.json` menjadi `"id"` atau `"en"`.

**Untuk menghapus:** matikan **Jalankan saat Windows mulai**, pilih **Keluar** di menu tray,
lalu hapus `snipzy.exe` serta folder `%APPDATA%\Snipzy` dan `%LOCALAPPDATA%\Snipzy`.

## Build dari source

Versi Rust dikunci di `rust-toolchain.toml` dan dipasang otomatis oleh `rustup`.

**Di Windows**, dengan [rustup](https://rustup.rs) dan Visual Studio Build Tools (workload
_Desktop development with C++_):

```powershell
cargo run                                   # versi development
cargo test --workspace
cargo build --release --package snipzy      # hasil: target\release\snipzy.exe
```

**Di macOS atau Linux**, cross-compile lewat Docker:

```bash
docker run --rm -v "$PWD":/src -w /src rust:1.100.1-slim-trixie sh -c '
  apt-get update -qq && apt-get install -y -qq gcc-mingw-w64-x86-64 &&
  rustup target add x86_64-pc-windows-gnu &&
  cargo build --release --package snipzy --target x86_64-pc-windows-gnu --locked &&
  mkdir -p dist && cp target/x86_64-pc-windows-gnu/release/snipzy.exe dist/'
```

Sebelum mengirim perubahan, jalankan:

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo deny check
```

### Struktur proyek

```text
crates/
  core/      Dokumen, anotasi, editor, undo, geometri, pengolahan gambar. Tanpa I/O dan tanpa OS.
  storage/   Simpan PNG dan pengaturan secara atomik.
  win32/     Pembungkus aman untuk Win32, Direct2D, DirectWrite, DWM, dan tray. Satu-satunya crate dengan `unsafe`.
  ui/        Window utama, toolbar, preview, overlay pengambilan layar, tema, dan terjemahan (`locales/`).
  app/       Titik masuk: merakit semuanya, log, dan crash report.
```

Catatan desain ada di [`docs/`](docs): [design system](docs/design-system.md),
[threat model](docs/threat-model.md), dan [keputusan arsitektur (ADR)](docs/adr).

### Rilis

1. Naikkan `version` di `Cargo.toml`, perbarui `Cargo.lock` dan [`CHANGELOG.md`](CHANGELOG.md).
2. Push tag `v*`. Workflow `release.yml` membangun `snipzy-windows-x64.exe` beserta checksum
   `.sha256` sebagai draft rilis.
3. Publikasikan draft itu. Tombol download di atas selalu mengarah ke rilis terbaru yang sudah
   dipublikasikan.

## Kontribusi

Laporan bug dan pull request dipersilakan. Sertakan versi Windows dan langkah untuk
mengulanginya. Teks baru di antarmuka perlu ditambahkan di `crates/ui/locales/en.txt` dan
`crates/ui/locales/id.txt`.

## Lisensi

[MIT](LICENSE) © 2026 Leon Fernando Wijaya
