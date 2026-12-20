# Changelog

Format mengikuti [Keep a Changelog](https://keepachangelog.com/) dan versi mengikuti
[SemVer](https://semver.org/).

## [Unreleased]

## [0.2.0] - 2026-12-20

### Added

- Alat anotasi baru: pilih, pena, stabilo, bentuk, garis dan panah, nomor langkah, sensor
  (pixelate), dan penghapus. Semua anotasi bisa dipilih, dipindah, diubah ukurannya, diganti
  gayanya, dan diurungkan.
- 12 bentuk (persegi panjang, persegi sudut bulat, elips, segitiga, segitiga siku-siku, belah
  ketupat, jajar genjang, segi lima, segi enam, segi delapan, bintang, balon teks) dengan
  pilihan garis tepi saja, isi transparan, atau isi penuh.
- 8 warna siap pakai, pemilih warna bebas, 5 tingkat ketebalan, dan garis putus-putus.
- Baris kedua toolbar yang menampilkan pilihan gaya untuk alat atau anotasi yang dipilih.
- Pintasan satu huruf untuk alat (`V P H T R A N B E`) dan `Shift` untuk sisi sama atau sudut
  45 derajat.
- Ikon tray: menutup window membiarkan Snipzy tetap berjalan, sehingga `Ctrl+Alt+S` selalu
  tersedia. Menu tray berisi ambil screenshot, buka, jalankan saat Windows mulai, dan keluar.
- Argumen `--tray` untuk mulai diam-diam di tray.
- README dalam bahasa Inggris, Indonesia, Mandarin, Jepang, dan Spanyol, dengan tombol download.
- Lisensi MIT.

### Changed

- Alat dan gaya terakhir diingat untuk screenshot berikutnya. Pengaturan versi 1 dibaca tanpa
  kehilangan warna dan ukuran teks.
- Rilis memakai nama file tetap `snipzy-windows-x64.exe`.
- Garis putus-putus dipotong sendiri oleh aplikasi, bukan oleh gaya garis Direct2D, agar hasilnya
  sama di semua mesin.

### Fixed

- Area preview kini bergeser saat baris gaya toolbar muncul, sehingga tidak tertutup toolbar.

## [0.1.0] - 2026-12-17

### Added

- Ambil screenshot area, satu window, atau satu layar penuh.
- Tambah teks di preview: ketik langsung di atas gambar, lalu pindah, ubah, ganti warna
  dan ukuran, atau hapus. Semua bisa diurungkan.
- Salin otomatis ke clipboard setelah screenshot diambil, dan simpan sebagai PNG.
- Hotkey global `Ctrl+Alt+S` dan argumen `--snip`.
- Tampilan frosted glass (Acrylic) yang mengikuti tema, aksen, font, dan skala Windows.
- Bahasa Indonesia dan Inggris.

[Unreleased]: https://github.com/LeonFernandoWijaya/snipzy/compare/v0.2.0...HEAD
[0.2.0]: https://github.com/LeonFernandoWijaya/snipzy/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/LeonFernandoWijaya/snipzy/releases/tag/v0.1.0
