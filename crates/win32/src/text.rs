//! Layout teks dengan DirectWrite.

mod grid;

use std::ops::Range;

use snipzy_core::geometry::{PointF, RectF, SizeF};
use snipzy_core::ports::{TextBlock, TextMetrics};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_CLUSTER_METRICS, DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL,
    DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT, DWRITE_HIT_TEST_METRICS, DWRITE_LINE_METRICS,
    DWRITE_TEXT_ALIGNMENT, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
    DWRITE_TEXT_METRICS, DWriteCreateFactory, IDWriteFactory, IDWriteTextLayout,
};
use windows::core::{BOOL, HSTRING, w};

use self::grid::{Cluster, Grid, Line};
use crate::Result;
use crate::error::Context;

/// Ketebalan huruf yang dipakai aplikasi.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Weight {
    /// Teks biasa.
    Regular,
    /// Judul dan teks anotasi.
    SemiBold,
}

/// Perataan horizontal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Align {
    /// Rata awal.
    Start,
    /// Rata tengah.
    Center,
}

/// Spesifikasi huruf.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Font {
    /// Ukuran dalam pixel.
    pub size: f32,
    /// Ketebalan.
    pub weight: Weight,
}

/// Pembuat layout teks. Murah dibuat; satu per thread sudah cukup.
#[derive(Debug, Clone)]
pub struct TextEngine {
    factory: IDWriteFactory,
    family: HSTRING,
}

/// Teks yang sudah tersusun dan siap digambar.
#[derive(Debug, Clone)]
pub struct TextLayout {
    raw: IDWriteTextLayout,
}

impl TextEngine {
    /// `family` adalah nama font sistem, lihat [`crate::system::ui_font`].
    pub fn new(family: &str) -> Result<Self> {
        // SAFETY: tidak ada prasyarat; tipe hasil sesuai dengan IID yang diminta.
        let factory = unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED) }
            .doing("menyiapkan DirectWrite")?;
        Ok(Self {
            factory,
            family: HSTRING::from(family),
        })
    }

    /// Menyusun teks dengan lebar lipat `max_width`.
    pub fn layout(
        &self,
        text: &str,
        font: Font,
        align: Align,
        max_width: f32,
    ) -> Result<TextLayout> {
        let weight = match font.weight {
            Weight::Regular => DWRITE_FONT_WEIGHT(400),
            Weight::SemiBold => DWRITE_FONT_WEIGHT(600),
        };
        let align: DWRITE_TEXT_ALIGNMENT = match align {
            Align::Start => DWRITE_TEXT_ALIGNMENT_LEADING,
            Align::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
        };
        let units: Vec<u16> = text.encode_utf16().collect();
        // SAFETY: semua string hidup selama panggilan, dan DirectWrite menyalin isinya.
        unsafe {
            let format = self
                .factory
                .CreateTextFormat(
                    &self.family,
                    None,
                    weight,
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    font.size.max(1.0),
                    w!(""),
                )
                .doing("memuat font")?;
            format
                .SetTextAlignment(align)
                .doing("mengatur perataan teks")?;
            let raw = self
                .factory
                .CreateTextLayout(&units, &format, max_width.max(1.0), f32::MAX)
                .doing("menyusun teks")?;
            Ok(TextLayout { raw })
        }
    }

    /// Layout untuk teks anotasi. Dipakai bersama oleh preview dan hasil akhir
    /// sehingga keduanya selalu identik.
    pub fn annotation(&self, block: TextBlock<'_>) -> Result<TextLayout> {
        let font = Font {
            size: f32::from(block.size.px()),
            weight: Weight::SemiBold,
        };
        self.layout(block.text, font, Align::Start, block.max_width)
    }
}

impl TextLayout {
    /// Ukuran teks, termasuk spasi di akhir baris.
    #[must_use]
    pub fn size(&self) -> SizeF {
        let mut metrics = DWRITE_TEXT_METRICS::default();
        // SAFETY: `metrics` valid untuk ditulis selama panggilan.
        if unsafe { self.raw.GetMetrics(&raw mut metrics) }.is_err() {
            return SizeF::default();
        }
        let width = metrics
            .widthIncludingTrailingWhitespace
            .min(metrics.layoutWidth);
        SizeF::new(width, metrics.height)
    }

    /// Jumlah baris.
    #[must_use]
    pub fn line_count(&self) -> u32 {
        let mut metrics = DWRITE_TEXT_METRICS::default();
        // SAFETY: `metrics` valid untuk ditulis selama panggilan.
        unsafe { self.raw.GetMetrics(&raw mut metrics) }.map_or(1, |()| metrics.lineCount)
    }

    pub(crate) const fn raw(&self) -> &IDWriteTextLayout {
        &self.raw
    }

    fn unit_at(&self, p: PointF) -> u32 {
        self.native_unit_at(p)
            .unwrap_or_else(|| self.grid().unit_at(p))
    }

    fn caret(&self, unit: u32) -> RectF {
        self.native_caret(unit)
            .unwrap_or_else(|| self.grid().caret(unit))
    }

    fn highlights(&self, units: Range<u32>) -> Vec<RectF> {
        self.native_highlights(units.clone())
            .unwrap_or_else(|| self.grid().highlights(units))
    }

    fn native_unit_at(&self, p: PointF) -> Option<u32> {
        let (mut trailing, mut inside) = (BOOL(0), BOOL(0));
        let mut hit = DWRITE_HIT_TEST_METRICS::default();
        // SAFETY: ketiga pointer keluaran valid selama panggilan.
        unsafe {
            self.raw
                .HitTestPoint(p.x, p.y, &raw mut trailing, &raw mut inside, &raw mut hit)
        }
        .ok()?;
        Some(if trailing.as_bool() {
            hit.textPosition + hit.length
        } else {
            hit.textPosition
        })
    }

    fn native_caret(&self, unit: u32) -> Option<RectF> {
        let (mut x, mut y) = (0.0, 0.0);
        let mut hit = DWRITE_HIT_TEST_METRICS::default();
        // SAFETY: ketiga pointer keluaran valid selama panggilan.
        unsafe {
            self.raw
                .HitTestTextPosition(unit, false, &raw mut x, &raw mut y, &raw mut hit)
        }
        .ok()?;
        Some(RectF::new(x, y, 0.0, hit.height))
    }

    fn native_highlights(&self, units: Range<u32>) -> Option<Vec<RectF>> {
        let (start, length) = (units.start, units.end.saturating_sub(units.start));
        let mut count = 0;
        // SAFETY: panggilan pertama tanpa buffer hanya mengisi jumlah yang dibutuhkan, dan
        // memang mengembalikan ERROR_INSUFFICIENT_BUFFER. Panggilan kedua memakai buffer
        // sebesar jumlah itu.
        let hits = unsafe {
            _ = self
                .raw
                .HitTestTextRange(start, length, 0.0, 0.0, None, &raw mut count);
            let mut hits = vec![DWRITE_HIT_TEST_METRICS::default(); count as usize];
            let buffer = Some(hits.as_mut_slice());
            self.raw
                .HitTestTextRange(start, length, 0.0, 0.0, buffer, &raw mut count)
                .ok()?;
            hits
        };
        Some(
            hits.iter()
                .map(|hit| RectF::new(hit.left, hit.top, hit.width, hit.height))
                .collect(),
        )
    }

    fn grid(&self) -> Grid {
        let (mut cluster_count, mut line_count) = (0, 0);
        // SAFETY: panggilan pertama tanpa buffer hanya mengisi jumlah; panggilan kedua memakai
        // buffer sebesar jumlah itu. Jika gagal, isinya tetap nol dari nilai default.
        let (clusters, lines) = unsafe {
            _ = self.raw.GetClusterMetrics(None, &raw mut cluster_count);
            let mut clusters = vec![DWRITE_CLUSTER_METRICS::default(); cluster_count as usize];
            _ = self
                .raw
                .GetClusterMetrics(Some(&mut clusters), &raw mut cluster_count);
            _ = self.raw.GetLineMetrics(None, &raw mut line_count);
            let mut lines = vec![DWRITE_LINE_METRICS::default(); line_count as usize];
            _ = self
                .raw
                .GetLineMetrics(Some(&mut lines), &raw mut line_count);
            (clusters, lines)
        };
        let clusters = clusters
            .iter()
            .map(|cluster| Cluster {
                units: cluster.length.into(),
                width: cluster.width,
            })
            .collect();
        let lines: Vec<Line> = lines
            .iter()
            .map(|line| Line {
                units: line.length,
                newline: line.newlineLength,
                height: line.height,
            })
            .collect();
        Grid::new(clusters, &lines)
    }
}

/// Indeks byte UTF-8 ke posisi UTF-16.
fn to_unit(text: &str, index: usize) -> u32 {
    let units = text.get(..index).unwrap_or(text).encode_utf16().count();
    u32::try_from(units).unwrap_or(u32::MAX)
}

/// Posisi UTF-16 ke indeks byte UTF-8.
fn to_index(text: &str, unit: u32) -> usize {
    let mut seen = 0;
    for (index, c) in text.char_indices() {
        if seen >= unit as usize {
            return index;
        }
        seen += c.len_utf16();
    }
    text.len()
}

/// Jika DirectWrite gagal, nilai di bawah tetap masuk akal sehingga editor tidak macet;
/// kegagalannya sendiri dicatat saat teks digambar.
impl TextMetrics for TextEngine {
    fn measure(&self, block: TextBlock<'_>) -> SizeF {
        self.annotation(block)
            .map_or(SizeF::new(0.0, f32::from(block.size.px())), |layout| {
                layout.size()
            })
    }

    fn index_at(&self, block: TextBlock<'_>, point: PointF) -> usize {
        self.annotation(block)
            .map_or(0, |layout| to_index(block.text, layout.unit_at(point)))
    }

    fn caret(&self, block: TextBlock<'_>, index: usize) -> RectF {
        self.annotation(block).map_or_else(
            |_| RectF::default(),
            |layout| layout.caret(to_unit(block.text, index)),
        )
    }

    fn highlights(&self, block: TextBlock<'_>, range: Range<usize>) -> Vec<RectF> {
        let units = to_unit(block.text, range.start)..to_unit(block.text, range.end);
        self.annotation(block)
            .map_or_else(|_| Vec::new(), |layout| layout.highlights(units))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use snipzy_core::style::FontSize;

    fn block(text: &str, max_width: f32) -> TextBlock<'_> {
        TextBlock {
            text,
            size: FontSize::nearest(32),
            max_width,
        }
    }

    fn engine() -> TextEngine {
        TextEngine::new(&crate::system::ui_font()).unwrap()
    }

    #[test]
    fn utf16_conversion_round_trips_over_emoji() {
        let text = "aé👍z";
        for (index, _) in text.char_indices().chain([(text.len(), ' ')]) {
            assert_eq!(to_index(text, to_unit(text, index)), index);
        }
    }

    #[test]
    fn empty_text_still_has_line_height() {
        let size = engine().measure(block("", 500.0));
        assert!(size.width.abs() < 0.01 && size.height > 20.0, "{size:?}");
    }

    #[test]
    fn caret_and_hit_test_agree() {
        let engine = engine();
        let block = block("halo 👍 dunia\nbaris dua", 900.0);
        for index in [0, 3, 5, 9, 12, 16, 20, 25] {
            let caret = engine.caret(block, index);
            let p = PointF::new(caret.x + 0.1, caret.y + caret.height / 2.0);
            assert_eq!(engine.index_at(block, p), index);
        }
    }

    /// Di Windows ini membandingkan kedua jalur; di Wine hanya cadangan yang tersedia.
    ///
    /// Hanya batas karakter yang dibandingkan. Di tengah pasangan surrogate (emoji) kursor
    /// tidak pernah berada, dan di sana DirectWrite memberi awal emoji sedangkan cadangan
    /// memberi akhirnya; dulu test ini memeriksa posisi itu juga dan gagal di Windows asli.
    #[test]
    fn fallback_grid_matches_native_hit_testing() {
        let text = "halo 👍 dunia\nbaris dua";
        let layout = engine().annotation(block(text, 900.0)).unwrap();
        let mut boundaries: Vec<usize> = text.char_indices().map(|(i, _)| i).collect();
        boundaries.push(text.len());
        for index in boundaries {
            let unit = to_unit(text, index);
            let Some(native) = layout.native_caret(unit) else {
                return;
            };
            let fallback = layout.grid().caret(unit);
            assert!(
                (native.x - fallback.x).abs() < 1.0,
                "{unit}: {native:?} {fallback:?}"
            );
            assert!(
                (native.y - fallback.y).abs() < 1.0,
                "{unit}: {native:?} {fallback:?}"
            );
        }
    }

    #[test]
    fn long_text_wraps_at_the_given_width() {
        let engine = engine();
        let wide = engine.measure(block("satu dua tiga empat lima", 5000.0));
        let narrow = engine.measure(block("satu dua tiga empat lima", 150.0));
        assert!(narrow.width <= 150.0);
        assert!(narrow.height >= wide.height * 2.0);
    }

    #[test]
    fn selection_across_lines_has_one_rect_per_line() {
        let rects = engine().highlights(block("satu\ndua", 900.0), 2..7);
        assert!(rects.len() >= 2, "{rects:?}");
    }
}
