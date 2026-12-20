//! Design tokens. Satu-satunya tempat warna dan ukuran didefinisikan; keputusannya
//! tercatat di `docs/design-system.md`.

use std::time::Duration;

use snipzy_core::geometry::round;
use snipzy_core::style::Rgb;
use snipzy_win32::canvas::Color;
use snipzy_win32::system::{Appearance, HighContrast};

/// Durasi transisi hover dan toast.
pub const TRANSITION: Duration = Duration::from_millis(140);
/// Lama toast informasi tampil.
pub const TOAST_INFO: Duration = Duration::from_millis(2_400);
/// Lama toast error tampil; lebih panjang karena berisi langkah selanjutnya.
pub const TOAST_ERROR: Duration = Duration::from_secs(7);

/// Warna antarmuka untuk keadaan sistem saat ini.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Theme {
    /// Lapisan paling bawah, di atas blur milik DWM.
    pub base: Color,
    /// Kaca toolbar dan kartu.
    pub panel: Color,
    /// Garis tepi kaca yang menangkap cahaya.
    pub rim: Color,
    /// Teks utama dan ikon.
    pub text: Color,
    /// Teks pendukung.
    pub text_muted: Color,
    /// Lapisan saat pointer di atas tombol.
    pub hover: Color,
    /// Lapisan saat tombol ditekan.
    pub pressed: Color,
    /// Warna aksen sistem.
    pub accent: Color,
    /// Teks di atas aksen.
    pub on_accent: Color,
    /// Bayangan gambar dan toast.
    pub shadow: Color,
    /// Pewarna kaca buram yang dihitung sendiri (toast).
    pub frost: Rgb,
}

/// Seberapa pekat `frost` menutupi gambar di belakangnya (0 sampai 255).
pub const FROST_ALPHA: u8 = 190;
/// Kaca di overlay: selalu gelap karena berada di atas layar yang digelapkan.
pub const OVERLAY_FROST: Rgb = Rgb::hex(0x18_18_1C);
/// Teks di atas kaca overlay.
pub const OVERLAY_TEXT: Color = Color::opaque(Rgb::hex(0xFF_FF_FF));
/// Kepekatan kaca overlay.
pub const OVERLAY_FROST_ALPHA: u8 = 168;

const WHITE: Rgb = Rgb::hex(0xFF_FF_FF);
const BLACK: Rgb = Rgb::hex(0);

impl Theme {
    /// `glass` bernilai `false` jika Windows tidak menyediakan Acrylic; latar lalu opaque.
    pub fn new(appearance: &Appearance, glass: bool) -> Self {
        if let Some(colors) = appearance.high_contrast {
            return Self::high_contrast(colors);
        }
        let mut theme = if appearance.dark {
            Self::DARK
        } else {
            Self::LIGHT
        };
        if !glass {
            theme.base.alpha = 1.0;
        }
        theme.accent = Color::opaque(appearance.accent);
        theme.on_accent = Color::opaque(appearance.accent.readable_text());
        theme
    }

    const LIGHT: Self = Self {
        base: Color::new(Rgb::hex(0xEE_F0_F5), 0.40),
        panel: Color::new(WHITE, 0.60),
        rim: Color::new(WHITE, 0.75),
        text: Color::opaque(Rgb::hex(0x1B_1B_1F)),
        text_muted: Color::opaque(Rgb::hex(0x45_46_4D)),
        hover: Color::new(BLACK, 0.07),
        pressed: Color::new(BLACK, 0.13),
        accent: Color::opaque(Rgb::hex(0x00_67_C0)),
        on_accent: Color::opaque(WHITE),
        shadow: Color::new(BLACK, 0.22),
        frost: Rgb::hex(0xFA_FA_FC),
    };

    const DARK: Self = Self {
        base: Color::new(Rgb::hex(0x1A_1B_1F), 0.50),
        panel: Color::new(Rgb::hex(0x2B_2D_33), 0.65),
        rim: Color::new(WHITE, 0.12),
        text: Color::opaque(Rgb::hex(0xF3_F4_F6)),
        text_muted: Color::opaque(Rgb::hex(0xC8_CB_D2)),
        hover: Color::new(WHITE, 0.09),
        pressed: Color::new(WHITE, 0.05),
        accent: Color::opaque(Rgb::hex(0x4C_C2_FF)),
        on_accent: Color::opaque(BLACK),
        shadow: Color::new(BLACK, 0.45),
        frost: Rgb::hex(0x26_27_2C),
    };

    const fn high_contrast(colors: HighContrast) -> Self {
        Self {
            base: Color::opaque(colors.background),
            panel: Color::opaque(colors.background),
            rim: Color::opaque(colors.text),
            text: Color::opaque(colors.text),
            text_muted: Color::opaque(colors.text),
            hover: Color::new(colors.highlight, 0.25),
            pressed: Color::new(colors.highlight, 0.4),
            accent: Color::opaque(colors.highlight),
            on_accent: Color::opaque(colors.highlight_text),
            shadow: Color::TRANSPARENT,
            frost: colors.background,
        }
    }
}

/// Ukuran dalam pixel fisik, sudah memperhitungkan DPI dan ukuran teks sistem.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Metrics {
    scale: f32,
    text_scale: f32,
}

impl Metrics {
    pub const fn new(scale: f32, text_scale: f32) -> Self {
        Self { scale, text_scale }
    }

    /// Pixel logis ke pixel fisik.
    pub fn px(self, dip: f32) -> f32 {
        dip * self.scale
    }

    /// Seperti [`Self::px`], dibulatkan untuk tata letak.
    pub fn whole(self, dip: f32) -> i32 {
        round(self.px(dip))
    }

    /// Ukuran huruf.
    pub fn font(self, dip: f32) -> f32 {
        dip * self.scale * self.text_scale
    }

    /// Tinggi tombol, bertambah jika user memperbesar teks sistem.
    pub fn control_height(self) -> i32 {
        round(self.px(14.0) + self.font(18.0))
    }
}

/// Token ukuran dalam pixel logis.
pub mod size {
    /// Huruf tombol dan teks biasa.
    pub const FONT_BODY: f32 = 13.0;
    /// Huruf judul.
    pub const FONT_TITLE: f32 = 18.0;
    /// Sudut tombol.
    pub const RADIUS_CONTROL: f32 = 8.0;
    /// Sudut toolbar dan kartu.
    pub const RADIUS_PANEL: f32 = 14.0;
    /// Sudut gambar.
    pub const RADIUS_FRAME: f32 = 4.0;
    /// Jarak dari tepi window.
    pub const MARGIN: f32 = 12.0;
    /// Jarak antara isi dan tepi panel.
    pub const PANEL_PADDING: f32 = 6.0;
    /// Jarak antar tombol.
    pub const GAP: f32 = 4.0;
    /// Sisi ikon.
    pub const ICON: f32 = 18.0;
    /// Tebal garis ikon.
    pub const ICON_STROKE: f32 = 1.5;
    /// Tebal penanda fokus keyboard.
    pub const FOCUS_RING: f32 = 2.0;
    /// Pegangan untuk memindah dan mengubah ukuran anotasi.
    pub const HANDLE: f32 = 8.0;
    /// Lebar tombol warna.
    pub const SWATCH: f32 = 27.0;
    /// Tanda menu di tombol pilihan.
    pub const CHEVRON: f32 = 12.0;
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Kontras terburuk jika di belakang kaca ada hitam atau putih polos, tanpa
    /// memperhitungkan pewarna bawaan Acrylic yang sebenarnya membantu.
    fn worst_contrast(text: Color, layers: &[Color]) -> f32 {
        [BLACK, WHITE]
            .into_iter()
            .map(|behind| {
                let surface = layers
                    .iter()
                    .fold(behind, |below, l| below.blend(l.rgb, l.alpha));
                text.rgb.contrast(surface)
            })
            .fold(f32::MAX, f32::min)
    }

    #[test]
    fn text_on_glass_passes_wcag_aa_over_any_backdrop() {
        for theme in [Theme::LIGHT, Theme::DARK] {
            let layers = [theme.base, theme.panel];
            for text in [theme.text, theme.text_muted] {
                let ratio = worst_contrast(text, &layers);
                assert!(ratio >= 4.5, "{text:?}: {ratio}");
            }
            let hovered = [theme.base, theme.panel, theme.hover];
            assert!(worst_contrast(theme.text, &hovered) >= 4.5);
        }
    }

    #[test]
    fn text_on_frosted_toast_and_hint_passes_aa() {
        let alpha = |value: u8| f32::from(value) / 255.0;
        for theme in [Theme::LIGHT, Theme::DARK] {
            let frost = Color::new(theme.frost, alpha(FROST_ALPHA));
            assert!(worst_contrast(theme.text, &[frost]) >= 4.5);
        }
        let frost = Color::new(OVERLAY_FROST, alpha(OVERLAY_FROST_ALPHA));
        assert!(worst_contrast(OVERLAY_TEXT, &[frost]) >= 4.5);
    }

    #[test]
    fn missing_acrylic_gives_an_opaque_window() {
        let appearance = Appearance {
            dark: false,
            accent: Rgb::hex(0xFF_FF_00),
            high_contrast: None,
            text_scale: 1.0,
            animations: true,
        };
        let theme = Theme::new(&appearance, false);
        assert!((theme.base.alpha - 1.0).abs() < f32::EPSILON);
        assert_eq!(theme.on_accent.rgb, BLACK);
    }
}
