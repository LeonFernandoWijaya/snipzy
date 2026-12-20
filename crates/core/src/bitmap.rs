//! Gambar BGRA 8-bit di memori beserta operasi pixel murni.

use crate::geometry::{Rect, Size};

/// Batas sisi gambar. Virtual screen terbesar yang realistis jauh di bawah ini.
pub const MAX_SIDE: u32 = 32_768;
/// Batas total pixel (256 megapixel = 1 GiB) agar input rusak tidak menghabiskan memori.
pub const MAX_PIXELS: u64 = 256 * 1024 * 1024;

const CHANNELS: usize = 4;

/// Gambar tidak bisa dibuat dari data yang diberikan.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum BitmapError {
    /// Salah satu sisi nol atau melewati batas.
    #[error("ukuran gambar {width}x{height} tidak didukung")]
    UnsupportedSize {
        /// Lebar yang diminta.
        width: u32,
        /// Tinggi yang diminta.
        height: u32,
    },
    /// Panjang buffer tidak cocok dengan ukuran gambar.
    #[error("data gambar berisi {actual} byte, seharusnya {expected}")]
    WrongLength {
        /// Panjang yang seharusnya.
        expected: usize,
        /// Panjang yang diterima.
        actual: usize,
    },
}

/// Gambar BGRA, baris dari atas ke bawah tanpa padding.
#[derive(Clone, PartialEq, Eq)]
pub struct Bitmap {
    size: Size,
    data: Vec<u8>,
}

// Debug manual: isi screenshot tidak boleh ikut tercetak ke log.
impl std::fmt::Debug for Bitmap {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Bitmap")
            .field("size", &self.size)
            .finish_non_exhaustive()
    }
}

/// Jumlah byte untuk gambar berukuran `size`, setelah dicek terhadap batas.
pub fn byte_len(size: Size) -> Result<usize, BitmapError> {
    let unsupported = BitmapError::UnsupportedSize {
        width: size.width,
        height: size.height,
    };
    let pixels = u64::from(size.width) * u64::from(size.height);
    if size.is_empty() || size.width > MAX_SIDE || size.height > MAX_SIDE || pixels > MAX_PIXELS {
        return Err(unsupported);
    }
    usize::try_from(pixels * 4).map_err(|_| unsupported)
}

impl Bitmap {
    /// Membungkus data BGRA yang sudah ada.
    pub fn new(size: Size, data: Vec<u8>) -> Result<Self, BitmapError> {
        let expected = byte_len(size)?;
        if data.len() != expected {
            return Err(BitmapError::WrongLength {
                expected,
                actual: data.len(),
            });
        }
        Ok(Self { size, data })
    }

    /// Ukuran gambar.
    #[must_use]
    pub const fn size(&self) -> Size {
        self.size
    }

    /// Data BGRA.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        &self.data
    }

    /// Panjang satu baris dalam byte.
    #[must_use]
    pub fn stride(&self) -> usize {
        self.size.width as usize * CHANNELS
    }

    /// Iterator per baris.
    pub fn rows(&self) -> impl DoubleEndedIterator<Item = &[u8]> + ExactSizeIterator {
        self.data.chunks_exact(self.stride())
    }

    /// Memotong area. Area dijepit ke batas gambar; `None` jika tidak beririsan.
    #[must_use]
    pub fn crop(&self, area: Rect) -> Option<Self> {
        crop_pixels(&self.data, self.size, area)
    }

    /// Mengecilkan gambar dengan rata-rata area, sehingga teks kecil tetap terbaca.
    ///
    /// Ukuran yang lebih besar dari aslinya dijepit: fungsi ini tidak memperbesar.
    #[must_use]
    pub fn downscale(&self, target: Size) -> Self {
        let target = Size::new(
            target.width.clamp(1, self.size.width),
            target.height.clamp(1, self.size.height),
        );
        if target == self.size {
            return self.clone();
        }
        let columns = spans(self.size.width, target.width);
        let lines = spans(self.size.height, target.height);
        let out_stride = target.width as usize * CHANNELS;

        let mut data = Vec::with_capacity(out_stride * target.height as usize);
        // Baris sumber yang sudah diperkecil horizontal. Dua baris hasil yang berurutan
        // berbagi paling banyak satu baris sumber, jadi cukup menyimpan yang terakhir.
        let mut narrowed = vec![0_u32; out_stride];
        let mut narrowed_row = None;
        let mut sums = vec![0_u32; out_stride];
        for line in &lines {
            sums.fill(1 << 23); // pembulatan untuk `>> 24` di bawah
            for (offset, weight) in line.weights.iter().enumerate() {
                let row = line.start + offset;
                if narrowed_row != Some(row) {
                    let start = row * self.stride();
                    narrow_row(
                        &self.data[start..start + self.stride()],
                        &columns,
                        &mut narrowed,
                    );
                    narrowed_row = Some(row);
                }
                for (sum, value) in sums.iter_mut().zip(&narrowed) {
                    // Maksimum 65280 * 65536 + 2^23 < 2^32: bobot satu baris berjumlah 65536.
                    *sum = sum.wrapping_add(value.wrapping_mul(*weight));
                }
            }
            data.extend(sums.iter().map(|sum| top_byte(*sum)));
        }
        Self { size: target, data }
    }

    /// Rata-rata tiap kotak `block` x `block` di dalam `area`, satu pixel per kotak, dimulai
    /// dari pojok kiri atas area. Kotak di tepi kanan dan bawah boleh lebih kecil.
    ///
    /// Hasilnya digambar diperbesar tanpa penghalusan untuk menyamarkan isi area. Karena
    /// pixel asli diganti rata-ratanya, isi itu tidak ikut tersimpan di gambar akhir.
    /// `None` jika area di luar gambar.
    #[must_use]
    pub fn pixelate(&self, area: Rect, block: u32) -> Option<Self> {
        let area = area.intersect(Rect::from_size(self.size))?;
        let block = block.max(1) as usize;
        let (width, height) = (area.width() as usize, area.height() as usize);
        let (columns, rows) = (width.div_ceil(block), height.div_ceil(block));
        let mut sums = vec![[0_u64; CHANNELS]; columns * rows];
        let left = usize::try_from(area.left).unwrap_or(0);
        let top = usize::try_from(area.top).unwrap_or(0);
        for y in 0..height {
            let start = (top + y) * self.stride() + left * CHANNELS;
            let line = &self.data[start..start + width * CHANNELS];
            let cells = &mut sums[(y / block) * columns..][..columns];
            for (x, pixel) in line.as_chunks::<CHANNELS>().0.iter().enumerate() {
                let cell = &mut cells[x / block];
                for (sum, value) in cell.iter_mut().zip(pixel) {
                    *sum += u64::from(*value);
                }
            }
        }
        let mut data = Vec::with_capacity(columns * rows * CHANNELS);
        for (index, cell) in sums.iter().enumerate() {
            let (column, row) = (index % columns, index / columns);
            let cell_width = block.min(width - column * block);
            let cell_height = block.min(height - row * block);
            let count = u64::try_from(cell_width * cell_height).unwrap_or(1).max(1);
            data.extend(
                cell[..3]
                    .iter()
                    .map(|sum| u8::try_from((sum + count / 2) / count).unwrap_or(u8::MAX)),
            );
            data.push(u8::MAX);
        }
        let size = Size::new(u32::try_from(columns).ok()?, u32::try_from(rows).ok()?);
        Self::new(size, data).ok()
    }

    /// Versi kaca buram dari area: blur kuat lalu dilapisi warna `tint` (BGR) sebesar `alpha`.
    #[must_use]
    pub fn frosted(&self, area: Rect, radius: u32, tint: [u8; 3], alpha: u8) -> Option<Self> {
        let mut glass = self.crop(area)?;
        // Tiga kali box blur mendekati Gaussian.
        for _ in 0..3 {
            glass = glass
                .blur_rows(radius)
                .transpose()
                .blur_rows(radius)
                .transpose();
        }
        let (a, inverse) = (u16::from(alpha), u16::from(255 - alpha));
        for pixel in glass.data.as_chunks_mut::<CHANNELS>().0 {
            for (channel, tint) in pixel.iter_mut().zip(tint) {
                let mixed = (u16::from(tint) * a + u16::from(*channel) * inverse + 127) / 255;
                *channel = u8::try_from(mixed).unwrap_or(u8::MAX);
            }
            pixel[3] = u8::MAX;
        }
        Some(glass)
    }

    fn blur_rows(&self, radius: u32) -> Self {
        let width = self.size.width as usize;
        let radius = (radius as usize).min(width.saturating_sub(1));
        let window = u32::try_from(radius * 2 + 1).unwrap_or(u32::MAX);
        let mut data = Vec::with_capacity(self.data.len());
        for row in self.rows() {
            // Pixel di luar tepi memakai nilai pixel tepi.
            let at = |x: isize, channel: usize| {
                let x = x.clamp(0, width.cast_signed() - 1).cast_unsigned();
                u32::from(row[x * CHANNELS + channel])
            };
            let reach = radius.cast_signed();
            let mut sums = [0_u32; CHANNELS];
            for (channel, sum) in sums.iter_mut().enumerate() {
                *sum = (-reach..=reach).map(|x| at(x, channel)).sum();
            }
            for x in 0..width.cast_signed() {
                for (channel, sum) in sums.iter_mut().enumerate() {
                    data.push(u8::try_from(*sum / window).unwrap_or(u8::MAX));
                    *sum += at(x + reach + 1, channel);
                    *sum -= at(x - reach, channel);
                }
            }
        }
        Self {
            size: self.size,
            data,
        }
    }

    fn transpose(&self) -> Self {
        let (width, height) = (self.size.width as usize, self.size.height as usize);
        let mut data = Vec::with_capacity(self.data.len());
        for x in 0..width {
            for y in 0..height {
                let start = (y * width + x) * CHANNELS;
                data.extend_from_slice(&self.data[start..start + CHANNELS]);
            }
        }
        Self {
            size: Size::new(self.size.height, self.size.width),
            data,
        }
    }
}

/// Memotong area dari buffer BGRA mentah tanpa menyalin seluruh gambar lebih dulu.
///
/// `None` jika area tidak beririsan dengan gambar atau panjang buffer tidak cocok.
#[must_use]
pub fn crop_pixels(pixels: &[u8], size: Size, area: Rect) -> Option<Bitmap> {
    if byte_len(size).ok()? != pixels.len() {
        return None;
    }
    let area = area.intersect(Rect::from_size(size))?;
    let stride = size.width as usize * CHANNELS;
    let left = usize::try_from(area.left).ok()? * CHANNELS;
    let top = usize::try_from(area.top).ok()?;
    let (width, height) = (area.width() as usize * CHANNELS, area.height() as usize);
    let mut data = Vec::with_capacity(width * height);
    for row in pixels.chunks_exact(stride).skip(top).take(height) {
        data.extend_from_slice(&row[left..left + width]);
    }
    Some(Bitmap {
        size: area.size(),
        data,
    })
}

/// Menyalin pixel sambil menggelapkannya menjadi sekitar 45% terang aslinya.
///
/// Dipakai overlay pemilihan area, yang menggambar ulang setiap kali mouse bergerak.
pub fn copy_dimmed(source: &[u8], target: &mut [u8]) {
    let source = source.as_chunks::<CHANNELS>().0;
    for (from, to) in source.iter().zip(target.as_chunks_mut::<CHANNELS>().0) {
        let dim = |channel: u8| (u16::from(channel) * 115).to_be_bytes()[0];
        *to = [dim(from[0]), dim(from[1]), dim(from[2]), u8::MAX];
    }
}

/// Pixel sumber yang membentuk satu pixel hasil. Jumlah bobotnya selalu 65536.
struct Span {
    start: usize,
    weights: Vec<u32>,
}

fn spans(source: u32, target: u32) -> Vec<Span> {
    let (source, target) = (u64::from(source), u64::from(target));
    (0..target)
        .map(|i| {
            // Batas area dalam satuan 1/target pixel sumber, sehingga semuanya bilangan bulat.
            let (from, to) = (i * source, (i + 1) * source);
            let (first, last) = (from / target, (to - 1) / target);
            let mut weights = Vec::new();
            let mut assigned = 0;
            for pixel in first..=last {
                let covered_to = to.min((pixel + 1) * target);
                // Bobot dihitung dari jumlah kumulatif agar totalnya tepat 65536.
                let cumulative = (covered_to - from) * 65_536 / source;
                weights.push(u32::try_from(cumulative - assigned).unwrap_or(0));
                assigned = cumulative;
            }
            Span {
                start: usize::try_from(first).unwrap_or(0),
                weights,
            }
        })
        .collect()
}

fn narrow_row(row: &[u8], columns: &[Span], out: &mut [u32]) {
    for (span, out) in columns.iter().zip(out.as_chunks_mut::<CHANNELS>().0) {
        let mut sums = [0_u32; CHANNELS];
        let pixels = row[span.start * CHANNELS..]
            .as_chunks::<CHANNELS>()
            .0
            .iter();
        for (pixel, weight) in pixels.zip(&span.weights) {
            for (sum, channel) in sums.iter_mut().zip(pixel) {
                // Maksimum 255 * 65536 < 2^24.
                *sum = sum.wrapping_add(u32::from(*channel).wrapping_mul(*weight));
            }
        }
        for (out, sum) in out.iter_mut().zip(sums) {
            *out = sum >> 8;
        }
    }
}

const fn top_byte(value: u32) -> u8 {
    value.to_be_bytes()[0]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(width: u32, height: u32, pixel: [u8; 4]) -> Bitmap {
        let count = width as usize * height as usize;
        Bitmap::new(Size::new(width, height), pixel.repeat(count)).unwrap()
    }

    #[test]
    fn rejects_bad_sizes_and_lengths() {
        assert!(matches!(
            Bitmap::new(Size::new(0, 5), vec![]),
            Err(BitmapError::UnsupportedSize { .. })
        ));
        assert!(byte_len(Size::new(MAX_SIDE + 1, 1)).is_err());
        assert!(byte_len(Size::new(MAX_SIDE, MAX_SIDE)).is_err());
        assert_eq!(
            Bitmap::new(Size::new(2, 2), vec![0; 15]),
            Err(BitmapError::WrongLength {
                expected: 16,
                actual: 15
            })
        );
    }

    #[test]
    fn crop_clamps_to_image_and_keeps_pixels() {
        let data: Vec<u8> = (0..4 * 3).flat_map(|i| [i, i, i, 255]).collect();
        let image = Bitmap::new(Size::new(4, 3), data).unwrap();
        let part = image.crop(Rect::new(2, 1, 99, 99)).unwrap();
        assert_eq!(part.size(), Size::new(2, 2));
        let blues: Vec<u8> = part
            .as_bytes()
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| p[0])
            .collect();
        assert_eq!(blues, [6, 7, 10, 11]);
        assert_eq!(image.crop(Rect::new(50, 50, 60, 60)), None);
        assert_eq!(
            image.crop(Rect::new(-9, -9, 1, 1)).unwrap().size(),
            Size::new(1, 1)
        );
    }

    #[test]
    fn downscale_preserves_flat_colors_at_awkward_ratios() {
        let image = solid(97, 61, [255, 128, 1, 255]);
        for target in [Size::new(96, 60), Size::new(31, 7), Size::new(1, 1)] {
            let small = image.downscale(target);
            assert_eq!(small.size(), target);
            assert!(
                small
                    .as_bytes()
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .all(|p| *p == [255, 128, 1, 255])
            );
        }
    }

    #[test]
    fn downscale_averages_neighbours() {
        let image = Bitmap::new(Size::new(2, 1), vec![0, 0, 0, 255, 200, 100, 50, 255]).unwrap();
        assert_eq!(
            image.downscale(Size::new(1, 1)).as_bytes(),
            [100, 50, 25, 255]
        );
    }

    #[test]
    fn downscale_never_enlarges() {
        let image = solid(3, 3, [1, 2, 3, 255]);
        assert_eq!(image.downscale(Size::new(90, 90)), image);
    }

    #[test]
    fn span_weights_always_sum_to_one() {
        for (source, target) in [(1920, 1279), (3840, 777), (5, 5), (7, 1), (11_520, 900)] {
            for span in spans(source, target) {
                assert_eq!(span.weights.iter().sum::<u32>(), 65_536);
                assert!(span.start + span.weights.len() <= source as usize);
            }
        }
    }

    #[test]
    fn frosted_smooths_detail_and_applies_tint() {
        let data: Vec<u8> = (0..32 * 32)
            .flat_map(|i| if i % 2 == 0 { [0, 0, 0, 255] } else { [255; 4] })
            .collect();
        let image = Bitmap::new(Size::new(32, 32), data).unwrap();
        let glass = image
            .frosted(Rect::new(0, 0, 32, 32), 4, [0, 0, 0], 0)
            .unwrap();
        // Tepi memakai ulang pixel terluar, jadi yang diperiksa hanya bagian tengah.
        let center = glass.crop(Rect::new(14, 14, 18, 18)).unwrap();
        assert!(
            center
                .as_bytes()
                .as_chunks::<4>()
                .0
                .iter()
                .all(|p| (110..=145).contains(&p[0]))
        );
        let tinted = image
            .frosted(Rect::new(0, 0, 32, 32), 6, [10, 20, 30], 255)
            .unwrap();
        assert!(
            tinted
                .as_bytes()
                .as_chunks::<4>()
                .0
                .iter()
                .all(|p| *p == [10, 20, 30, 255])
        );
    }

    #[test]
    fn dimming_darkens_but_stays_opaque() {
        let mut target = [0; 8];
        copy_dimmed(&[255, 100, 0, 255, 255, 255, 255, 0], &mut target);
        assert_eq!(target, [114, 44, 0, 255, 114, 114, 114, 255]);
    }

    #[test]
    fn pixelate_averages_each_block_and_keeps_partial_edges() {
        // Kiri hitam, kanan putih; garis batas di x = 3.
        let mut data = Vec::new();
        for _ in 0..5 {
            for x in 0..6 {
                let value = if x < 3 { 0 } else { 255 };
                data.extend([value, value, value, 255]);
            }
        }
        let image = Bitmap::new(Size::new(6, 5), data).unwrap();
        let tiles = image.pixelate(Rect::new(0, 0, 6, 5), 4).unwrap();
        assert_eq!(tiles.size(), Size::new(2, 2));
        let pixels = tiles.as_bytes().as_chunks::<4>().0;
        // Kotak pertama: 3 hitam + 1 putih per baris.
        assert_eq!(pixels[0], [64, 64, 64, 255]);
        // Kotak kanan hanya selebar 2 pixel, semuanya putih.
        assert_eq!(pixels[1], [255, 255, 255, 255]);
        assert_eq!(pixels[3], [255, 255, 255, 255]);
    }

    #[test]
    fn pixelate_outside_the_image_is_none_and_block_zero_is_safe() {
        let image = solid(4, 4, [9, 9, 9, 255]);
        assert!(image.pixelate(Rect::new(10, 10, 20, 20), 4).is_none());
        let tiles = image.pixelate(Rect::new(-5, -5, 2, 2), 0).unwrap();
        assert_eq!(tiles.size(), Size::new(2, 2));
        assert_eq!(tiles.as_bytes()[..4], [9, 9, 9, 255]);
    }

    #[test]
    fn debug_output_hides_pixels() {
        let text = format!("{:?}", solid(2, 2, [77, 77, 77, 255]));
        assert!(!text.contains("77"));
    }
}
