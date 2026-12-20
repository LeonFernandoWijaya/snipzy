# Design System

Sumber kebenaran di kode: `crates/ui/src/theme.rs`. Widget tidak boleh menulis warna atau
ukuran sendiri.

## Keputusan pemilik proyek

| Pertanyaan  | Jawaban                                                                                                                                                                    |
| ----------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Target OS   | Windows saja                                                                                                                                                               |
| Gaya glass  | Frosted: kaca buram dengan blur kuat di seluruh window                                                                                                                     |
| Tema        | Ikut sistem (light dan dark otomatis)                                                                                                                                      |
| Detail lain | Aksen dan font ikut sistem, toolbar ringkas, sudut membulat dengan bayangan lembut, ikon garis tipis, animasi halus, tampilan native, tanpa logo brand                      |
| Shortcut    | Tetap berjalan di tray setelah window ditutup, agar `Ctrl+Alt+S` selalu bisa dipakai dari aplikasi lain ([ADR-0004](adr/0004-tetap-berjalan-di-tray.md)) |

## Lapisan kaca

1. **Blur**: Acrylic dari DWM (`DWMSBT_TRANSIENTWINDOW`), Windows 11 22H2 ke atas. Blur
   dikerjakan Windows, jadi aplikasi tidak menghitungnya.
2. **base**: pewarna tipis di seluruh window.
3. **panel**: kaca toolbar dan kartu, lebih pekat agar teks terbaca.
4. **rim**: garis tepi 1 px.

Toast dan petunjuk di overlay berada di atas gambar, di luar jangkauan Acrylic, jadi blurnya
dihitung sendiri (`Bitmap::frosted`) untuk area sekecil toast.

Jika Windows tidak menyediakan Acrylic, `base` menjadi opaque. Jika efek transparansi
dimatikan user, Windows sendiri yang menggantinya dengan warna solid.

## Warna

| Token        | Light                            | Dark                 |
| ------------ | -------------------------------- | -------------------- |
| `base`       | `#EEF0F5` 40%                    | `#1A1B1F` 50%        |
| `panel`      | `#FFFFFF` 60%                    | `#2B2D33` 65%        |
| `rim`        | `#FFFFFF` 75%                    | `#FFFFFF` 12%        |
| `text`       | `#1B1B1F`                        | `#F3F4F6`            |
| `text_muted` | `#45464D`                        | `#C8CBD2`            |
| `hover`      | `#000000` 7%                     | `#FFFFFF` 9%         |
| `pressed`    | `#000000` 13%                    | `#FFFFFF` 5%         |
| `accent`     | Aksen Windows                    | Aksen Windows        |
| `on_accent`  | Hitam atau putih, mana yang lebih kontras | sama        |
| `shadow`     | `#000000` 22%                    | `#000000` 45%        |
| `frost`      | `#FAFAFC`                        | `#26272C`            |

- Mode kontras tinggi memakai warna sistem dan mematikan semua transparansi.
- Test `theme::tests` memastikan teks di atas kaca minimal 4.5:1 (WCAG AA) untuk latar apa pun.

**Warna anotasi** (`snipzy_core::style::Swatch`): merah `#E5383B`, oranye `#FF7A1A`, kuning
`#FFC700`, hijau `#2FA84F`, biru `#2B7FFF`, ungu `#8E44EF`, hitam `#111111`, putih `#FFFFFF`,
ditambah warna bebas dari dialog warna Windows (16 warna kustom diingat). Warna terpilih
ditandai cincin dan centang, bukan hanya warna. Angka di nomor langkah memakai hitam atau putih,
mana yang lebih kontras (`Rgb::readable_text`, test memastikan minimal 4.5:1).

Pena, teks, bentuk, garis, dan nomor langkah berbagi satu warna. Stabilo punya warna dan
ketebalan sendiri karena dipakai berbeda (kepekatan 42%).

## Toolbar

Dua baris kaca:

1. **Perintah dan alat**: Baru | Pilih, Pena, Stabilo, Teks, Bentuk, Garis, Nomor, Sensor,
   Penghapus | Urungkan, Ulangi … Salin, Simpan.
2. **Gaya**, untuk alat aktif atau anotasi terpilih. Selalu ada selama ada gambar, sehingga
   mengganti alat tidak membuat preview melompat.

| Kelompok           | Isi baris gaya                                                     |
| ------------------ | ------------------------------------------------------------------ |
| Bentuk             | Jenis bentuk ▾, isi ▾ · warna · ketebalan ▾, putus-putus           |
| Garis dan panah    | Ujung garis ▾ · warna · ketebalan ▾, putus-putus                   |
| Pena dan stabilo   | Warna · ketebalan ▾                                                |
| Teks dan nomor     | Warna · perkecil, ukuran, perbesar                                 |
| Pilih, sensor, penghapus | Petunjuk singkat                                             |

Pilihan dengan ▾ membuka menu Windows biasa (bisa dipakai dengan keyboard dan pembaca layar).
Alat aktif ditandai garis bawah aksen. Mengubah gaya saat ada anotasi terpilih mengubah anotasi
itu sekaligus gaya untuk anotasi berikutnya.

**Ketebalan** (`Thickness`): 2, 3, 5, 8, 12 px untuk pena, bentuk, dan garis; 8, 12, 18, 26,
36 px untuk stabilo. Garis putus-putus: garis 1× tebal, jarak 2,5× tebal, ujung bulat.

**Pegangan seleksi**: kotak putih 8 px bertepi aksen di 8 titik bentuk dan sensor, dan di kedua
ujung garis.

## Ukuran (pixel logis)

| Token            | Nilai | Dipakai untuk                         |
| ---------------- | ----- | ------------------------------------- |
| `FONT_BODY`      | 13    | Tombol dan teks biasa                 |
| `FONT_TITLE`     | 18    | Judul                                 |
| `RADIUS_CONTROL` | 8     | Tombol                                |
| `RADIUS_PANEL`   | 14    | Toolbar dan kartu                     |
| `RADIUS_FRAME`   | 4     | Bayangan gambar                       |
| `MARGIN`         | 12    | Jarak dari tepi window                |
| `PANEL_PADDING`  | 6     | Isi ke tepi panel                     |
| `GAP`            | 4     | Antar tombol                          |
| `ICON`           | 18    | Ikon, garis 1.5 dengan ujung membulat |
| `FOCUS_RING`     | 2     | Penanda fokus keyboard                |
| `SWATCH`         | 27    | Lebar tombol warna                    |
| `CHEVRON`        | 12    | Tanda menu ▾ di tombol pilihan        |
| `HANDLE`         | 8     | Pegangan ubah ukuran                  |

Semua dikalikan skala DPI monitor. Huruf, ikon, dan tinggi tombol juga mengikuti ukuran teks
di pengaturan Aksesibilitas Windows. Di window sempit, label toolbar hilang dan tersisa ikon.

## Gerak

| Token         | Nilai                                         |
| ------------- | --------------------------------------------- |
| `TRANSITION`  | 140 ms (hover dan toast)                      |
| `TOAST_INFO`  | 2,4 detik                                     |
| `TOAST_ERROR` | 7 detik, karena berisi langkah berikutnya     |

Animasi mati jika user mematikan efek animasi di Windows.
