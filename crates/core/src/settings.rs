//! Preferensi yang diingat antar sesi.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::editor::Tool;
use crate::style::{Rgb, Styles};

/// Versi skema file pengaturan.
pub const VERSION: u32 = 2;

/// Jumlah warna kustom yang diingat dialog warna Windows.
pub const CUSTOM_COLORS: usize = 16;

/// Bahasa antarmuka.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Language {
    /// Mengikuti bahasa Windows.
    #[default]
    System,
    /// Bahasa Indonesia.
    #[serde(rename = "id")]
    Indonesian,
    /// Bahasa Inggris.
    #[serde(rename = "en")]
    English,
}

/// Posisi window terakhir. Posisi dalam pixel fisik, ukuran dalam pixel logis (96 DPI).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowPlacement {
    /// Sisi kiri.
    pub x: i32,
    /// Sisi atas.
    pub y: i32,
    /// Lebar.
    pub width: u32,
    /// Tinggi.
    pub height: u32,
    /// Apakah window dimaksimalkan.
    pub maximized: bool,
}

/// Pengaturan aplikasi.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// Versi skema.
    pub version: u32,
    /// Bahasa antarmuka.
    pub language: Language,
    /// Gaya anotasi terakhir. Ditulis rata di tingkat atas agar file versi 1
    /// (`textInk`, `textSize`) tetap terbaca.
    #[serde(flatten)]
    pub styles: Styles,
    /// Alat terakhir.
    pub tool: Tool,
    /// Warna kustom di dialog warna.
    pub custom_colors: Vec<Rgb>,
    /// Pemberitahuan bahwa Snipzy tetap berjalan di tray sudah pernah ditampilkan.
    pub tray_notice_shown: bool,
    /// Posisi window terakhir.
    pub window: Option<WindowPlacement>,
    /// Folder penyimpanan terakhir.
    pub last_save_dir: Option<PathBuf>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: VERSION,
            language: Language::default(),
            styles: Styles::default(),
            tool: Tool::default(),
            custom_colors: Vec::new(),
            tray_notice_shown: false,
            window: None,
            last_save_dir: None,
        }
    }
}

impl Settings {
    /// Merapikan nilai dari file yang mungkin diedit manual.
    #[must_use]
    pub fn validated(mut self) -> Self {
        self.version = VERSION;
        self.custom_colors.truncate(CUSTOM_COLORS);
        self.window = self
            .window
            .filter(|w| (1..=32_768).contains(&w.width) && (1..=32_768).contains(&w.height));
        self.last_save_dir = self.last_save_dir.filter(|dir| dir.is_absolute());
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::{FontSize, ShapeKind, Swatch};

    #[test]
    fn version_one_file_keeps_its_text_style() {
        let settings: Settings =
            serde_json::from_str(r#"{"version":1,"textInk":"blue","textSize":64}"#).unwrap();
        assert_eq!(settings.styles.color, Swatch::Blue.rgb());
        assert_eq!(settings.styles.text_size, FontSize::nearest(64));
        assert_eq!(settings.styles.shape, ShapeKind::default());
        assert_eq!(settings.tool, Tool::Select);
    }

    #[test]
    fn unknown_fields_from_newer_version_are_ignored() {
        let settings: Settings = serde_json::from_str(r#"{"version":9,"future":true}"#).unwrap();
        assert_eq!(settings.validated(), Settings::default());
    }

    #[test]
    fn bad_color_resets_the_file_instead_of_guessing() {
        assert!(serde_json::from_str::<Settings>(r##"{"color":"#zzzzzz"}"##).is_err());
    }

    #[test]
    fn validation_drops_nonsense() {
        let settings = Settings {
            window: Some(WindowPlacement {
                x: 0,
                y: 0,
                width: 0,
                height: 9,
                maximized: false,
            }),
            last_save_dir: Some(PathBuf::from("../relatif")),
            custom_colors: vec![Rgb::hex(0); 40],
            ..Settings::default()
        };
        let validated = settings.validated();
        assert_eq!(validated.custom_colors.len(), CUSTOM_COLORS);
        assert_eq!(
            Settings {
                custom_colors: Vec::new(),
                ..validated
            },
            Settings::default()
        );
    }

    #[test]
    fn round_trips_through_json() {
        let mut settings = Settings {
            language: Language::Indonesian,
            tool: Tool::Highlighter,
            custom_colors: vec![Rgb::hex(0x12_34_56)],
            tray_notice_shown: true,
            window: Some(WindowPlacement {
                x: -5,
                y: 9,
                width: 800,
                height: 600,
                maximized: true,
            }),
            ..Settings::default()
        };
        settings.styles.shape = ShapeKind::Star;
        settings.styles.dashed = true;
        let json = serde_json::to_string(&settings).unwrap();
        assert!(json.contains(r#""language":"id""#));
        assert!(json.contains(r##""color":"#E5383B""##));
        assert!(json.contains(r#""shape":"star""#));
        assert_eq!(serde_json::from_str::<Settings>(&json).unwrap(), settings);
    }
}
