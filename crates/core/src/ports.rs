//! Trait yang diimplementasikan crate lain: layout teks dan penyimpanan.

use std::ops::Range;
use std::path::Path;

use crate::bitmap::Bitmap;
use crate::geometry::{PointF, RectF, SizeF};
use crate::settings::Settings;
use crate::style::FontSize;

/// Satu blok teks yang akan diukur atau digambar.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextBlock<'a> {
    /// Isi teks.
    pub text: &'a str,
    /// Ukuran huruf dalam pixel gambar.
    pub size: FontSize,
    /// Lebar maksimum sebelum teks dilipat ke baris berikutnya.
    pub max_width: f32,
}

/// Pengukur teks. Koordinat relatif terhadap pojok kiri atas blok, dan indeks
/// adalah indeks byte di `text`.
pub trait TextMetrics {
    /// Ukuran blok. Teks kosong tetap setinggi satu baris.
    fn measure(&self, block: TextBlock<'_>) -> SizeF;
    /// Indeks karakter terdekat dari titik.
    fn index_at(&self, block: TextBlock<'_>, point: PointF) -> usize;
    /// Persegi tipis tempat kursor digambar.
    fn caret(&self, block: TextBlock<'_>, index: usize) -> RectF;
    /// Persegi sorotan untuk rentang yang diseleksi, satu per baris.
    fn highlights(&self, block: TextBlock<'_>, range: Range<usize>) -> Vec<RectF>;
}

/// Kegagalan penyimpanan, sudah dikelompokkan agar UI bisa memberi saran yang tepat.
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    /// Tidak punya izin menulis.
    #[error("akses ke lokasi penyimpanan ditolak")]
    PermissionDenied(#[source] std::io::Error),
    /// Disk penuh.
    #[error("ruang penyimpanan penuh")]
    DiskFull(#[source] std::io::Error),
    /// Kegagalan lain.
    #[error("gagal menulis file")]
    Other(#[source] std::io::Error),
}

/// Penyimpan gambar hasil.
pub trait ImageStore: Send + Sync {
    /// Menyimpan gambar sebagai PNG secara atomik.
    fn save_png(&self, path: &Path, image: &Bitmap) -> Result<(), StoreError>;
}

/// Hasil membaca pengaturan.
#[derive(Debug, Clone, PartialEq)]
pub enum LoadedSettings {
    /// File terbaca, atau belum ada sehingga memakai nilai default.
    Ready(Settings),
    /// File rusak. Salinannya disimpan dan nilai default dipakai.
    Recovered(Settings),
}

/// Penyimpan pengaturan.
pub trait SettingsStore: Send + Sync {
    /// Membaca pengaturan. Tidak pernah gagal: file rusak diganti nilai default.
    fn load(&self) -> LoadedSettings;
    /// Menyimpan pengaturan.
    fn save(&self, settings: &Settings) -> Result<(), StoreError>;
}
