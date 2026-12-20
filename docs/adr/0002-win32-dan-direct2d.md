# ADR-0002: UI dengan Win32 dan Direct2D langsung

- Status: diterima, bagian tentang tray digantikan [ADR-0004](0004-tetap-berjalan-di-tray.md)
- Tanggal: 2026-12-17

## Konteks

Syarat utama dari pemilik proyek adalah aplikasi **seringan mungkin** dengan tampilan frosted
glass, dan hanya untuk Windows.

| Pilihan                   | Kenapa tidak                                                                                                              |
| ------------------------- | ------------------------------------------------------------------------------------------------------------------------- |
| Tauri atau WebView        | Menjalankan proses WebView2 (Chromium) terpisah, jauh lebih besar dari aplikasinya sendiri                                |
| Slint, egui, Iced         | Membawa renderer, font shaping, dan backend window sendiri; binary lebih besar dan input teks (IME) tidak sepenuhnya native |
| **Win32 + Direct2D**      | Dipilih: semua yang dibutuhkan sudah ada di Windows                                                                       |

## Keputusan

- Window, tombol, dialog, dan tooltip memakai Win32 asli, sehingga navigasi keyboard dan pembaca
  layar bekerja lewat kontrol `BUTTON` standar.
- Gambar memakai Direct2D dengan render target software, teks memakai DirectWrite. UI hampir
  selalu diam, jadi GPU swapchain hanya menambah memori dan waktu start.
- Blur dikerjakan DWM (Acrylic), bukan aplikasi.
- ~~Aplikasi berhenti saat window ditutup. Tidak ada proses yang menetap di tray.~~ Diganti
  [ADR-0004](0004-tetap-berjalan-di-tray.md).
- Profil rilis mengutamakan ukuran (`opt-level = "s"`, LTO, `panic = "abort"`), kecuali
  `snipzy-core` yang memproses pixel (`opt-level = 3`).
- `tracing-subscriber` dipakai tanpa `env-filter` supaya crate `regex` tidak ikut. `RUST_LOG`
  tetap didukung dalam format dasar, misalnya `info` atau `snipzy_ui=debug`.

## Konsekuensi

- Hasil build adalah satu file `.exe` sekitar 1 MB yang hanya memakai DLL bawaan Windows.
- Butuh `unsafe` untuk memanggil Win32. Lihat [ADR-0003](0003-unsafe-hanya-di-crate-win32.md).
- Pindah ke OS lain berarti menulis ulang `snipzy-win32` dan `snipzy-ui`. Aturan bisnis di
  `snipzy-core` tetap bisa dipakai.
- Hotkey global hanya aktif selama Snipzy berjalan. Sejak ADR-0004 Snipzy tetap berjalan di tray
  setelah window ditutup, dan `snipzy.exe --snip` tetap tersedia untuk shortcut.
