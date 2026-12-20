# ADR-0001: Mode offline, khusus Windows

- Status: diterima
- Tanggal: 2026-12-17

## Konteks

Snipzy mengambil screenshot, menambahkan teks, lalu menyalin atau menyimpannya. Tidak ada
langkah yang membutuhkan server. Screenshot sering berisi data pribadi.

Pemilik proyek memilih Windows sebagai satu-satunya target.

## Keputusan

- Mode **offline**. Tidak ada kode jaringan, telemetry, akun, atau pemeriksa update.
- Screenshot hanya ada di memori sampai user menyalin atau menyimpannya.
- Hanya Windows 10 dan 11 64-bit yang didukung.

## Konsekuensi

- Tidak ada permukaan serangan jaringan, dan tidak ada yang perlu disetujui user.
- Update dipasang manual dengan mengganti file `.exe`.
- CI berjalan di Windows saja, bukan di tiga OS seperti anjuran umum di panduan. Crate
  `snipzy-core` dan `snipzy-storage` tidak bergantung pada Windows dan tetap bisa dites di OS lain.
