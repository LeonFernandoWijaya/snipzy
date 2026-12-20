//! Gaya anotasi: warna, ketebalan garis, ukuran huruf, dan pilihan bentuk.

use serde::{Deserialize, Serialize};

/// Warna RGB opaque. Di file pengaturan ditulis sebagai `"#RRGGBB"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Rgb {
    /// Merah.
    pub r: u8,
    /// Hijau.
    pub g: u8,
    /// Biru.
    pub b: u8,
}

impl Rgb {
    /// Warna dari nilai `0xRRGGBB`.
    #[must_use]
    pub const fn hex(value: u32) -> Self {
        let [_, r, g, b] = value.to_be_bytes();
        Self { r, g, b }
    }

    /// Luminans relatif sesuai WCAG 2.2.
    #[must_use]
    pub fn luminance(self) -> f32 {
        let linear = |channel: u8| {
            let c = f32::from(channel) / 255.0;
            if c <= 0.040_45 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(self.r) + 0.7152 * linear(self.g) + 0.0722 * linear(self.b)
    }

    /// Rasio kontras WCAG terhadap warna lain (1 sampai 21).
    #[must_use]
    pub fn contrast(self, other: Self) -> f32 {
        let (a, b) = (self.luminance(), other.luminance());
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    /// Hitam atau putih, mana yang lebih terbaca di atas warna ini. Kontrasnya selalu
    /// di atas 4,5:1.
    #[must_use]
    pub fn readable_text(self) -> Self {
        let (black, white) = (Self::hex(0), Self::hex(0xFF_FF_FF));
        if self.contrast(black) >= self.contrast(white) {
            black
        } else {
            white
        }
    }

    /// Melapisi warna ini dengan `top` sebesar `alpha` (0 sampai 1).
    #[must_use]
    pub fn blend(self, top: Self, alpha: f32) -> Self {
        let mix = |below: u8, above: u8| {
            let value = f32::from(below) * (1.0 - alpha) + f32::from(above) * alpha;
            u8::try_from(crate::geometry::round(value).clamp(0, 255)).unwrap_or(u8::MAX)
        };
        Self {
            r: mix(self.r, top.r),
            g: mix(self.g, top.g),
            b: mix(self.b, top.b),
        }
    }
}

/// Warna tidak bisa dibaca dari file pengaturan.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("warna tidak dikenal")]
pub struct ColorError;

impl TryFrom<String> for Rgb {
    type Error = ColorError;

    /// Menerima `#RRGGBB`, juga nama warna dari versi 0.1 seperti `"blue"`.
    fn try_from(text: String) -> Result<Self, Self::Error> {
        if let Some(swatch) = Swatch::ALL.into_iter().find(|s| s.name() == text) {
            return Ok(swatch.rgb());
        }
        let digits = text.strip_prefix('#').ok_or(ColorError)?;
        if digits.len() != 6 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(ColorError);
        }
        u32::from_str_radix(digits, 16)
            .map(Self::hex)
            .map_err(|_| ColorError)
    }
}

impl From<Rgb> for String {
    fn from(color: Rgb) -> Self {
        format!("#{:02X}{:02X}{:02X}", color.r, color.g, color.b)
    }
}

/// Warna siap pakai di toolbar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Swatch {
    /// Merah.
    Red,
    /// Oranye.
    Orange,
    /// Kuning.
    Yellow,
    /// Hijau.
    Green,
    /// Biru.
    Blue,
    /// Ungu.
    Purple,
    /// Hitam.
    Black,
    /// Putih.
    White,
}

impl Swatch {
    /// Semua warna sesuai urutan tampil di toolbar.
    pub const ALL: [Self; 8] = [
        Self::Red,
        Self::Orange,
        Self::Yellow,
        Self::Green,
        Self::Blue,
        Self::Purple,
        Self::Black,
        Self::White,
    ];

    /// Nilai warnanya.
    #[must_use]
    pub const fn rgb(self) -> Rgb {
        Rgb::hex(match self {
            Self::Red => 0xE5_38_3B,
            Self::Orange => 0xFF_7A_1A,
            Self::Yellow => 0xFF_C7_00,
            Self::Green => 0x2F_A8_4F,
            Self::Blue => 0x2B_7F_FF,
            Self::Purple => 0x8E_44_EF,
            Self::Black => 0x11_11_11,
            Self::White => 0xFF_FF_FF,
        })
    }

    /// Nama singkat dalam bahasa Inggris, dipakai sebagai kunci terjemahan.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Red => "red",
            Self::Orange => "orange",
            Self::Yellow => "yellow",
            Self::Green => "green",
            Self::Blue => "blue",
            Self::Purple => "purple",
            Self::Black => "black",
            Self::White => "white",
        }
    }

    /// Warna toolbar yang sama persis dengan `color`, jika ada.
    #[must_use]
    pub fn of(color: Rgb) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.rgb() == color)
    }
}

/// Ukuran huruf dalam pixel gambar, selalu salah satu dari [`FontSize::STEPS`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(from = "u16", into = "u16")]
pub struct FontSize(u16);

impl FontSize {
    /// Ukuran yang bisa dipilih.
    pub const STEPS: [u16; 14] = [12, 14, 16, 20, 24, 28, 32, 40, 48, 64, 80, 96, 128, 160];

    /// Ukuran terdekat yang tersedia.
    #[must_use]
    pub fn nearest(px: u16) -> Self {
        let closest = Self::STEPS.into_iter().min_by_key(|step| step.abs_diff(px));
        Self(closest.unwrap_or(28))
    }

    /// Nilai dalam pixel.
    #[must_use]
    pub const fn px(self) -> u16 {
        self.0
    }

    /// Satu langkah lebih besar, `None` jika sudah maksimum.
    #[must_use]
    pub fn larger(self) -> Option<Self> {
        Self::STEPS
            .into_iter()
            .find(|step| *step > self.0)
            .map(Self)
    }

    /// Satu langkah lebih kecil, `None` jika sudah minimum.
    #[must_use]
    pub fn smaller(self) -> Option<Self> {
        Self::STEPS
            .into_iter()
            .rev()
            .find(|step| *step < self.0)
            .map(Self)
    }
}

impl Default for FontSize {
    fn default() -> Self {
        Self(28)
    }
}

impl From<u16> for FontSize {
    fn from(px: u16) -> Self {
        Self::nearest(px)
    }
}

impl From<FontSize> for u16 {
    fn from(size: FontSize) -> Self {
        size.0
    }
}

/// Ketebalan garis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Thickness {
    /// Sangat tipis.
    ExtraThin,
    /// Tipis.
    Thin,
    /// Sedang.
    #[default]
    Medium,
    /// Tebal.
    Thick,
    /// Sangat tebal.
    ExtraThick,
}

impl Thickness {
    /// Semua pilihan dari yang paling tipis.
    pub const ALL: [Self; 5] = [
        Self::ExtraThin,
        Self::Thin,
        Self::Medium,
        Self::Thick,
        Self::ExtraThick,
    ];

    /// Tebal pena, garis bentuk, dan panah dalam pixel gambar.
    #[must_use]
    pub const fn px(self) -> f32 {
        match self {
            Self::ExtraThin => 2.0,
            Self::Thin => 3.0,
            Self::Medium => 5.0,
            Self::Thick => 8.0,
            Self::ExtraThick => 12.0,
        }
    }

    /// Tebal stabilo dalam pixel gambar.
    #[must_use]
    pub const fn marker_px(self) -> f32 {
        match self {
            Self::ExtraThin => 8.0,
            Self::Thin => 12.0,
            Self::Medium => 18.0,
            Self::Thick => 26.0,
            Self::ExtraThick => 36.0,
        }
    }
}

/// Jenis bentuk.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ShapeKind {
    /// Persegi panjang.
    #[default]
    Rectangle,
    /// Persegi bersudut bulat.
    RoundedRectangle,
    /// Elips atau lingkaran.
    Ellipse,
    /// Segitiga sama kaki.
    Triangle,
    /// Segitiga siku-siku.
    RightTriangle,
    /// Belah ketupat.
    Diamond,
    /// Jajar genjang.
    Parallelogram,
    /// Segi lima.
    Pentagon,
    /// Segi enam.
    Hexagon,
    /// Segi delapan.
    Octagon,
    /// Bintang lima sudut.
    Star,
    /// Balon kata.
    Callout,
}

impl ShapeKind {
    /// Semua bentuk sesuai urutan di menu.
    pub const ALL: [Self; 12] = [
        Self::Rectangle,
        Self::RoundedRectangle,
        Self::Ellipse,
        Self::Triangle,
        Self::RightTriangle,
        Self::Diamond,
        Self::Parallelogram,
        Self::Pentagon,
        Self::Hexagon,
        Self::Octagon,
        Self::Star,
        Self::Callout,
    ];
}

/// Cara bentuk diisi.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Fill {
    /// Hanya garis tepi.
    #[default]
    Outline,
    /// Garis tepi dengan isi transparan.
    Tinted,
    /// Terisi penuh.
    Solid,
}

impl Fill {
    /// Semua pilihan sesuai urutan di menu.
    pub const ALL: [Self; 3] = [Self::Outline, Self::Tinted, Self::Solid];

    /// Kepekatan isi (0 berarti tanpa isi).
    #[must_use]
    pub const fn alpha(self) -> f32 {
        match self {
            Self::Outline => 0.0,
            Self::Tinted => 0.28,
            Self::Solid => 1.0,
        }
    }
}

/// Ujung panah pada garis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Heads {
    /// Garis biasa.
    None,
    /// Panah di ujung.
    #[default]
    End,
    /// Panah di kedua ujung.
    Both,
}

impl Heads {
    /// Semua pilihan sesuai urutan di menu.
    pub const ALL: [Self; 3] = [Self::None, Self::End, Self::Both];
}

/// Kepekatan stabilo.
pub const MARKER_ALPHA: f32 = 0.42;

/// Gaya untuk anotasi berikutnya, diingat antar sesi.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Styles {
    /// Warna pena, teks, bentuk, garis, dan nomor.
    #[serde(alias = "textInk")]
    pub color: Rgb,
    /// Warna stabilo.
    pub marker_color: Rgb,
    /// Ketebalan pena, bentuk, dan garis.
    pub width: Thickness,
    /// Ketebalan stabilo.
    pub marker_width: Thickness,
    /// Ukuran teks.
    pub text_size: FontSize,
    /// Ukuran nomor langkah.
    pub step_size: FontSize,
    /// Bentuk yang digambar.
    pub shape: ShapeKind,
    /// Isi bentuk.
    pub fill: Fill,
    /// Garis putus-putus untuk bentuk dan garis.
    pub dashed: bool,
    /// Ujung garis.
    pub heads: Heads,
}

impl Default for Styles {
    fn default() -> Self {
        Self {
            color: Swatch::Red.rgb(),
            marker_color: Swatch::Yellow.rgb(),
            width: Thickness::default(),
            marker_width: Thickness::default(),
            text_size: FontSize::default(),
            step_size: FontSize::nearest(24),
            shape: ShapeKind::default(),
            fill: Fill::default(),
            dashed: false,
            heads: Heads::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contrast_matches_wcag_reference_values() {
        let (black, white) = (Rgb::hex(0), Rgb::hex(0xFF_FF_FF));
        assert!((black.contrast(white) - 21.0).abs() < 0.01);
        assert!((Rgb::hex(0x77_77_77).contrast(white) - 4.48).abs() < 0.01);
    }

    #[test]
    fn readable_text_passes_aa_on_every_gray() {
        for level in 0..=255 {
            let gray = Rgb {
                r: level,
                g: level,
                b: level,
            };
            assert!(gray.contrast(gray.readable_text()) >= 4.5);
        }
    }

    #[test]
    fn readable_text_passes_aa_on_every_swatch() {
        for swatch in Swatch::ALL {
            let rgb = swatch.rgb();
            assert!(rgb.contrast(rgb.readable_text()) >= 4.5, "{swatch:?}");
        }
    }

    #[test]
    fn font_size_steps_stop_at_both_ends() {
        assert_eq!(FontSize::nearest(0).px(), 12);
        assert_eq!(FontSize::nearest(u16::MAX).px(), 160);
        assert_eq!(FontSize::nearest(12).smaller(), None);
        assert_eq!(FontSize::nearest(160).larger(), None);
        assert_eq!(FontSize::nearest(28).larger().map(FontSize::px), Some(32));
    }

    #[test]
    fn font_size_from_file_is_always_valid() {
        let size: FontSize = serde_json::from_str("9999").unwrap();
        assert_eq!(size.px(), 160);
    }

    #[test]
    fn colors_round_trip_as_hex_and_accept_old_names() {
        let json = serde_json::to_string(&Rgb::hex(0x0A_BC_DE)).unwrap();
        assert_eq!(json, r##""#0ABCDE""##);
        assert_eq!(
            serde_json::from_str::<Rgb>(&json).unwrap(),
            Rgb::hex(0x0A_BC_DE)
        );
        assert_eq!(
            serde_json::from_str::<Rgb>(r#""blue""#).unwrap(),
            Swatch::Blue.rgb()
        );
        for bad in [
            r##""#12345""##,
            r#""123456""#,
            r##""#GGGGGG""##,
            r##""#+12345""##,
        ] {
            assert!(serde_json::from_str::<Rgb>(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn thicker_steps_are_always_wider() {
        for pair in Thickness::ALL.windows(2) {
            assert!(pair[0].px() < pair[1].px());
            assert!(pair[0].marker_px() < pair[1].marker_px());
        }
    }
}
