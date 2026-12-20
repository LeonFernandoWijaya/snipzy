//! Buffer gambar yang bisa diisi GDI, Direct2D, maupun kode Rust biasa.

use std::ptr::NonNull;

use snipzy_core::bitmap::{self, Bitmap};
use snipzy_core::geometry::{Point, Rect, Size, to_i32};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CreateDIBSection, DIB_RGB_COLORS, DeleteObject,
    GdiFlush, HBITMAP, HDC, SRCCOPY,
};

use crate::error::Context;
use crate::gdi::MemoryDc;
use crate::{Error, Result};

/// DIB section 32-bit BGRA premultiplied, baris dari atas ke bawah.
#[derive(Debug)]
pub struct Surface {
    bitmap: HBITMAP,
    bits: NonNull<u8>,
    len: usize,
    size: Size,
}

// SAFETY: HBITMAP dan memori DIB section tidak terikat ke thread pembuatnya (yang terikat
// hanya DC, dan DC di crate ini selalu dibuat sesaat di thread pemakai). `Surface` tidak
// `Sync` dan tidak bisa di-clone, jadi tidak pernah diakses dua thread sekaligus.
unsafe impl Send for Surface {}

impl Surface {
    /// Membuat buffer kosong (transparan penuh).
    pub fn new(size: Size) -> Result<Self> {
        let action = "membuat buffer gambar";
        let len = bitmap::byte_len(size).map_err(|_| Error::last(action))?;
        let header = BITMAPINFOHEADER {
            biSize: u32::try_from(size_of::<BITMAPINFOHEADER>()).unwrap_or(0),
            biWidth: to_i32(size.width),
            biHeight: -to_i32(size.height), // negatif: baris pertama di atas
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        };
        let info = BITMAPINFO {
            bmiHeader: header,
            ..Default::default()
        };
        let mut bits = std::ptr::null_mut();
        // SAFETY: `info` valid selama panggilan dan `bits` menerima pointer milik bitmap.
        let bitmap = unsafe {
            CreateDIBSection(
                None,
                &raw const info,
                DIB_RGB_COLORS,
                &raw mut bits,
                None,
                0,
            )
        }
        .doing(action)?;
        let Some(bits) = NonNull::new(bits.cast()) else {
            return Err(Error::last(action));
        };
        Ok(Self {
            bitmap,
            bits,
            len,
            size,
        })
    }

    /// Ukuran buffer.
    #[must_use]
    pub const fn size(&self) -> Size {
        self.size
    }

    /// Pixel BGRA.
    #[must_use]
    pub fn pixels(&self) -> &[u8] {
        // SAFETY: GDI menunda operasi; flush memastikan memori sudah berisi hasil akhirnya.
        // `bits` menunjuk ke `len` byte yang hidup selama bitmap belum dihapus di `Drop`,
        // dan CreateDIBSection menginisialisasi semuanya dengan nol.
        unsafe {
            _ = GdiFlush();
            std::slice::from_raw_parts(self.bits.as_ptr(), self.len)
        }
    }

    /// Pixel BGRA yang bisa diubah.
    pub fn pixels_mut(&mut self) -> &mut [u8] {
        // SAFETY: sama seperti `pixels`, dan `&mut self` menjamin akses eksklusif.
        unsafe {
            _ = GdiFlush();
            std::slice::from_raw_parts_mut(self.bits.as_ptr(), self.len)
        }
    }

    /// Menyalin gambar ke posisi `at`. Bagian di luar buffer dibuang.
    pub fn draw_bitmap(&mut self, image: &Bitmap, at: Point) {
        self.copy_rows(image.as_bytes(), image.size(), at, <[u8]>::copy_from_slice);
    }

    /// Menyalin isi `source` sehingga titik `origin` miliknya jatuh di (0, 0).
    pub fn draw_surface(&mut self, source: &Self, origin: Point) {
        let at = Point::new(-origin.x, -origin.y);
        self.copy_rows(source.pixels(), source.size, at, <[u8]>::copy_from_slice);
    }

    /// Seperti [`Self::draw_surface`], tetapi digelapkan.
    pub fn draw_surface_dimmed(&mut self, source: &Self, origin: Point) {
        let at = Point::new(-origin.x, -origin.y);
        self.copy_rows(source.pixels(), source.size, at, |to, from| {
            bitmap::copy_dimmed(from, to);
        });
    }

    /// Menyalin hanya bagian `area` (koordinat `source`) dari `source`.
    pub fn draw_surface_area(&mut self, source: &Self, origin: Point, area: Rect) {
        let visible = Rect::from_size(self.size).offset(origin.x, origin.y);
        let Some(area) = area.intersect(visible) else {
            return;
        };
        if let Some(part) = source.crop(area) {
            self.draw_bitmap(&part, Point::new(area.left - origin.x, area.top - origin.y));
        }
    }

    /// Memaksa semua pixel menjadi opaque. Hasil `BitBlt` dari layar punya alpha nol.
    pub fn make_opaque(&mut self) {
        for pixel in self.pixels_mut().as_chunks_mut::<4>().0 {
            pixel[3] = u8::MAX;
        }
    }

    /// Memotong area menjadi gambar biasa.
    #[must_use]
    pub fn crop(&self, area: Rect) -> Option<Bitmap> {
        bitmap::crop_pixels(self.pixels(), self.size, area)
    }

    fn copy_rows(
        &mut self,
        source: &[u8],
        source_size: Size,
        at: Point,
        copy: impl Fn(&mut [u8], &[u8]),
    ) {
        let target_size = self.size;
        let placed = Rect::from_size(source_size).offset(at.x, at.y);
        let Some(visible) = placed.intersect(Rect::from_size(target_size)) else {
            return;
        };
        let index = |x: i32, y: i32, width: u32| {
            let (x, y) = (
                usize::try_from(x).unwrap_or(0),
                usize::try_from(y).unwrap_or(0),
            );
            (y * width as usize + x) * 4
        };
        let len = visible.width() as usize * 4;
        let target = self.pixels_mut();
        for y in visible.top..visible.bottom {
            let from = index(visible.left - at.x, y - at.y, source_size.width);
            let to = index(visible.left, y, target_size.width);
            copy(&mut target[to..to + len], &source[from..from + len]);
        }
    }

    /// Mengirim seluruh buffer ke DC tujuan. Alpha ikut tersalin, sehingga DWM bisa
    /// menampilkan backdrop di bagian yang transparan.
    pub(crate) fn present(&self, target: HDC, at: Point) -> Result<()> {
        let source = MemoryDc::new(self.bitmap)?;
        let (width, height) = (to_i32(self.size.width), to_i32(self.size.height));
        // SAFETY: kedua DC valid selama panggilan ini.
        unsafe {
            BitBlt(
                target,
                at.x,
                at.y,
                width,
                height,
                Some(source.raw()),
                0,
                0,
                SRCCOPY,
            )
        }
        .doing("menampilkan gambar ke window")
    }

    pub(crate) const fn raw(&self) -> HBITMAP {
        self.bitmap
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        // SAFETY: bitmap dimiliki struct ini dan tidak sedang terpilih di DC mana pun,
        // karena `MemoryDc` selalu berumur lebih pendek dari peminjaman `Surface`.
        unsafe { _ = DeleteObject(self.bitmap.into()) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bitmap_is_clipped_to_the_surface() {
        let mut surface = Surface::new(Size::new(2, 2)).unwrap();
        let image = Bitmap::new(Size::new(2, 2), (1..=16).collect()).unwrap();
        surface.draw_bitmap(&image, Point::new(1, 1));
        assert_eq!(&surface.pixels()[..12], &[0; 12]);
        assert_eq!(&surface.pixels()[12..], &[1, 2, 3, 4]);
        surface.draw_bitmap(&image, Point::new(-1, -1));
        assert_eq!(&surface.pixels()[..4], &[13, 14, 15, 16]);
        surface.draw_bitmap(&image, Point::new(50, -50));
    }

    #[test]
    fn surface_copy_uses_source_origin() {
        let mut source = Surface::new(Size::new(3, 1)).unwrap();
        source
            .pixels_mut()
            .copy_from_slice(&[1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3]);
        let mut target = Surface::new(Size::new(2, 1)).unwrap();
        target.draw_surface(&source, Point::new(1, 0));
        assert_eq!(target.pixels(), [2, 2, 2, 2, 3, 3, 3, 3]);
    }

    #[test]
    fn empty_surface_is_rejected() {
        assert!(Surface::new(Size::new(0, 4)).is_err());
    }
}
