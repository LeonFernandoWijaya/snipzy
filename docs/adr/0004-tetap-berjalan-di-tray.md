# ADR-0004: Tetap berjalan di tray setelah window ditutup

- Status: diterima
- Tanggal: 2026-12-20
- Menggantikan: bagian "aplikasi berhenti saat window ditutup" di
  [ADR-0002](0002-win32-dan-direct2d.md)

## Konteks

Pemilik proyek ingin Snipzy bisa dipanggil dengan shortcut dari aplikasi lain kapan saja. Hotkey
global (`RegisterHotKey`) hanya hidup selama prosesnya hidup, sedangkan di versi 0.1 menutup
window berarti keluar.

| Pilihan                              | Kenapa tidak                                                                                   |
| ------------------------------------ | ---------------------------------------------------------------------------------------------- |
| Tetap seperti 0.1, plus shortcut `--snip` | User harus membuat shortcut sendiri, dan tiap pemanggilan memulai proses baru               |
| Service atau proses helper terpisah  | Dua binary, IPC tambahan, dan lebih banyak memori untuk hasil yang sama                        |
| **Ikon tray di proses yang sama**    | Dipilih                                                                                        |

## Keputusan

- Tombol tutup menyembunyikan window. Ikon tray (`Shell_NotifyIconW`, versi 4) dan hotkey tetap
  aktif. Keluar lewat menu tray.
- Pemberitahuan sekali saja menjelaskan hal ini saat window pertama kali ditutup.
- Jika tidak ada perubahan yang belum tersimpan, gambar dan render target dilepas saat window
  disembunyikan agar memori kembali ke sistem. Anotasi yang belum tersimpan tetap disimpan di
  memori, jadi menutup window tidak pernah menghilangkan pekerjaan.
- Saat menunggu tidak ada timer yang berjalan: proses hanya tidur di `GetMessageW`.
- "Jalankan saat Windows mulai" adalah pilihan user, mati secara default, berupa nilai `Snipzy`
  di `HKCU\...\Run` berisi `"<path exe>" --tray`. Tidak butuh hak administrator.
- Jika ikon tray tidak bisa dibuat (misalnya Explorer tidak berjalan), menutup window kembali
  berarti keluar agar aplikasi tidak menjadi proses tak terlihat. Ikon ditambahkan lagi saat
  Explorer dimulai ulang (`TaskbarCreated`).

## Konsekuensi

- Ada proses yang menetap. Biayanya memori proses yang diam (belum diukur di Windows asli);
  CPU tidak dipakai karena tidak ada timer yang berjalan.
- Logoff atau shutdown menyimpan pengaturan lewat `WM_ENDSESSION`.
- Titik masuk baru (pesan tray dan nilai registry) dicatat di [threat model](../threat-model.md).
