# Threat Model

Terakhir diperbarui: 2026-12-20, versi 0.2.0.

## Aset

1. **Isi screenshot**: bisa memuat password, chat, atau dokumen rahasia.
2. **File milik user** di folder tujuan penyimpanan.
3. **Teks di clipboard** yang ditempel ke anotasi.

Snipzy tidak menyimpan kredensial, token, atau kunci apa pun.

## Penyerang yang diperhitungkan

- Program lain di akun user yang sama, tanpa hak administrator.
- User lain di komputer yang sama.
- Pembuat konten yang membuat user menempel teks berbahaya atau memakai file pengaturan rusak.
- Pihak yang menyusupi dependency.

Di luar cakupan: malware dengan hak administrator atau program di akun yang sama yang sudah bisa
mengambil screenshot sendiri.

## Titik masuk dan mitigasi

| Titik masuk                     | Risiko                                        | Mitigasi                                                                                                                                                         |
| ------------------------------- | --------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Layar                           | Data rahasia bocor lewat file atau log        | Gambar hanya di memori sampai user menyimpan. Tidak ada file sementara, riwayat, atau isi gambar dan teks di log                                                 |
| Clipboard saat diambil          | Screenshot terbaca program lain               | Perilaku ini setara Snipping Tool dan diberitahukan lewat toast. Tercatat sebagai risiko yang diterima                                                            |
| Clipboard saat ditempel         | Teks sangat besar atau karakter kontrol       | Dibatasi 64 Ki unit UTF-16, lalu 8 KiB per anotasi. Karakter kontrol dibuang                                                                                      |
| `settings.json`                 | File rusak, sangat besar, atau nilai ngawur   | Dibaca maksimal 64 KiB, di-parse ke enum, posisi window dicek terhadap monitor. File rusak disalin ke `settings.corrupt.json` lalu diganti nilai bawaan            |
| Lokasi simpan                   | File lama rusak jika penulisan gagal          | Path hanya dari dialog Windows. Penulisan atomik: file sementara di folder yang sama lalu rename                                                                  |
| Argumen program                 | Injeksi                                       | Hanya `--snip` dan `--tray` yang dikenali, sisanya diabaikan                                                                                                     |
| Pesan ikon tray (`WM_APP+5`)    | Program lain memunculkan window atau menu     | Hanya memunculkan window atau menu Snipzy sendiri; setiap aksi tetap butuh klik user. Dampaknya terbatas pada gangguan                                           |
| Nilai registry `HKCU\...\Run`   | Program lain mengganti path agar menjalankan program lain saat login | Ditulis hanya jika user menyalakannya, berisi path `snipzy.exe` saat itu dalam tanda kutip. Program di akun yang sama memang bisa menulis kunci ini sendiri, jadi tidak ada hak tambahan yang terbuka |
| Pesan antar instance (`WM_APP`) | Program lain memicu snip atau memunculkan window | Pesan hanya membawa dua perintah tanpa data. Dampaknya terbatas pada gangguan, dan teks yang belum disimpan tetap meminta konfirmasi                            |
| Mutex single instance           | Program lain membuat nama yang sama lebih dulu | Snipzy menolak berjalan dan menampilkan pesan. Dampaknya hanya ketersediaan                                                                                      |
| Ukuran gambar                   | Overflow atau kehabisan memori                | Maksimal 32.768 pixel per sisi dan 256 Mi pixel total. Aritmetika ukuran dicek, dan `overflow-checks` aktif di rilis                                              |
| DLL di folder aplikasi          | DLL hijacking                                 | Hanya memakai DLL sistem. Simpan `snipzy.exe` di folder yang tidak bisa ditulis user lain                                                                        |
| Dependency                      | Kode berbahaya                                | `Cargo.lock` di-commit, `cargo deny` di CI, jeda 7 hari untuk versi baru, action CI di-pin ke commit                                                              |
| File rilis                      | `.exe` diganti pihak lain                     | Checksum SHA-256 di halaman rilis. Code signing belum ada                                                                                                        |

## Risiko tersisa

- **`.exe` belum ditandatangani.** User belum bisa memverifikasi pembuatnya, dan SmartScreen akan
  memberi peringatan. Wajib diselesaikan sebelum rilis publik.
- **Riwayat clipboard Windows** (`Win+V`) dan sinkronisasi clipboard bisa menyimpan screenshot jika
  user mengaktifkannya.
- **Sensor (pixelate) bukan penghapusan mutlak.** Di gambar akhir, pixel asli diganti rata-rata
  kotak minimal 12 px, jadi isinya tidak tersimpan. Namun teks pendek yang dipixelate dengan
  kotak kecil kadang masih bisa ditebak dengan mencoba-coba font. Untuk data yang sangat rahasia,
  sarankan bentuk dengan isi penuh. Selama Snipzy masih terbuka, sensor bisa diurungkan karena
  gambar asli masih ada di memori.
- **Proses menetap di tray** (ADR-0004): screenshot yang belum disimpan tetap di memori sampai
  user keluar atau mengambil screenshot baru.
