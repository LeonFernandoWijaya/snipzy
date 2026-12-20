# ADR-0003: `unsafe` hanya di crate `snipzy-win32`

- Status: diterima
- Tanggal: 2026-12-17

## Konteks

Panduan mewajibkan `unsafe_code = "forbid"`. Memanggil Win32, Direct2D, dan DWM (ADR-0002) tidak
mungkin dilakukan tanpa `unsafe`.

## Keputusan

- Workspace tetap memakai `unsafe_code = "forbid"`. Satu-satunya pengecualian adalah
  `crates/win32`, yang mendefinisikan lint-nya sendiri.
- `crates/win32` hanya mengekspor API yang aman. Handle dibungkus tipe yang melepasnya di `Drop`.
- Setiap blok `unsafe` punya komentar `// SAFETY:`. Lint `undocumented_unsafe_blocks = "deny"`
  menggagalkan build jika ada yang terlewat.
- Handler window tidak pernah dipanggil bersarang. Event yang datang saat handler bekerja masuk
  antrean, dialog modal dijalankan setelah handler selesai, dan permintaan gambar ulang
  dijadwalkan lagi.

## Konsekuensi

- Tinjauan keamanan memori cukup difokuskan ke satu crate.
- Miri tidak bisa dipakai karena tidak mendukung panggilan Win32. Gantinya, test di crate ini
  membuat window, buffer, dan teks sungguhan.
