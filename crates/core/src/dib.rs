//! Format `CF_DIB` untuk clipboard: header `BITMAPINFOHEADER` + pixel BGR 24-bit.

use crate::bitmap::Bitmap;
use crate::geometry::to_i32;

const HEADER_LEN: u32 = 40;
const BITS_PER_PIXEL: u16 = 24;

/// Mengubah gambar ke `CF_DIB` 24-bit dari bawah ke atas.
///
/// Format ini dipilih karena diterima semua aplikasi Windows dan 25% lebih kecil
/// dari 32-bit. Screenshot selalu opaque, jadi tidak ada alpha yang hilang.
#[must_use]
pub fn encode(image: &Bitmap) -> Vec<u8> {
    let size = image.size();
    let row_len = size.width as usize * 3;
    let padding = row_len.next_multiple_of(4) - row_len;
    let pixels_len = (row_len + padding) * size.height as usize;

    let mut out = Vec::with_capacity(HEADER_LEN as usize + pixels_len);
    out.extend_from_slice(&HEADER_LEN.to_le_bytes());
    out.extend_from_slice(&to_i32(size.width).to_le_bytes());
    out.extend_from_slice(&to_i32(size.height).to_le_bytes()); // positif: dari bawah ke atas
    out.extend_from_slice(&1_u16.to_le_bytes()); // planes
    out.extend_from_slice(&BITS_PER_PIXEL.to_le_bytes());
    out.extend_from_slice(&0_u32.to_le_bytes()); // BI_RGB
    out.extend_from_slice(&u32::try_from(pixels_len).unwrap_or(0).to_le_bytes());
    out.extend_from_slice(&[0; 16]); // resolusi dan palet tidak dipakai

    for row in image.rows().rev() {
        for pixel in row.as_chunks::<4>().0 {
            out.extend_from_slice(&pixel[..3]);
        }
        out.extend(std::iter::repeat_n(0, padding));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::Size;

    #[test]
    fn rows_are_bottom_up_and_padded() {
        let image = Bitmap::new(Size::new(1, 2), vec![1, 2, 3, 255, 4, 5, 6, 255]).unwrap();
        let dib = encode(&image);
        assert_eq!(dib.len(), 40 + 8);
        assert_eq!(&dib[..4], &40_u32.to_le_bytes());
        assert_eq!(&dib[14..16], &24_u16.to_le_bytes());
        assert_eq!(&dib[20..24], &8_u32.to_le_bytes());
        assert_eq!(&dib[40..], &[4, 5, 6, 0, 1, 2, 3, 0]);
    }
}
