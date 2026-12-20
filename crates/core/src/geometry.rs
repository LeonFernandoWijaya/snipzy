//! Titik, ukuran, dan persegi dalam pixel fisik (`i32`) atau koordinat pecahan (`f32`).

/// Titik dalam pixel fisik.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Point {
    /// Posisi horizontal.
    pub x: i32,
    /// Posisi vertikal.
    pub y: i32,
}

impl Point {
    /// Membuat titik baru.
    #[must_use]
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }
}

/// Ukuran dalam pixel fisik.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Size {
    /// Lebar.
    pub width: u32,
    /// Tinggi.
    pub height: u32,
}

impl Size {
    /// Membuat ukuran baru.
    #[must_use]
    pub const fn new(width: u32, height: u32) -> Self {
        Self { width, height }
    }

    /// `true` jika salah satu sisinya nol.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.width == 0 || self.height == 0
    }
}

/// Persegi setengah terbuka: `right` dan `bottom` tidak termasuk.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Rect {
    /// Sisi kiri.
    pub left: i32,
    /// Sisi atas.
    pub top: i32,
    /// Sisi kanan (eksklusif).
    pub right: i32,
    /// Sisi bawah (eksklusif).
    pub bottom: i32,
}

impl Rect {
    /// Membuat persegi dari keempat sisinya.
    #[must_use]
    pub const fn new(left: i32, top: i32, right: i32, bottom: i32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    /// Persegi berukuran `size` yang berawal di (0, 0).
    #[must_use]
    pub fn from_size(size: Size) -> Self {
        Self::new(0, 0, to_i32(size.width), to_i32(size.height))
    }

    /// Persegi yang memuat kedua titik, termasuk pixel di kedua ujungnya.
    #[must_use]
    pub fn spanning(a: Point, b: Point) -> Self {
        Self::new(
            a.x.min(b.x),
            a.y.min(b.y),
            a.x.max(b.x).saturating_add(1),
            a.y.max(b.y).saturating_add(1),
        )
    }

    /// Lebar; nol jika persegi terbalik.
    #[must_use]
    pub fn width(self) -> u32 {
        u32::try_from(self.right.saturating_sub(self.left)).unwrap_or(0)
    }

    /// Tinggi; nol jika persegi terbalik.
    #[must_use]
    pub fn height(self) -> u32 {
        u32::try_from(self.bottom.saturating_sub(self.top)).unwrap_or(0)
    }

    /// Ukuran persegi.
    #[must_use]
    pub fn size(self) -> Size {
        Size::new(self.width(), self.height())
    }

    /// `true` jika tidak memuat pixel apa pun.
    #[must_use]
    pub fn is_empty(self) -> bool {
        self.size().is_empty()
    }

    /// Apakah titik berada di dalam persegi.
    #[must_use]
    pub const fn contains(self, p: Point) -> bool {
        p.x >= self.left && p.x < self.right && p.y >= self.top && p.y < self.bottom
    }

    /// Irisan dua persegi, `None` jika tidak beririsan.
    #[must_use]
    pub fn intersect(self, other: Self) -> Option<Self> {
        let r = Self::new(
            self.left.max(other.left),
            self.top.max(other.top),
            self.right.min(other.right),
            self.bottom.min(other.bottom),
        );
        (!r.is_empty()).then_some(r)
    }

    /// Persegi terkecil yang memuat keduanya. Persegi kosong diabaikan.
    #[must_use]
    pub fn union(self, other: Self) -> Self {
        if self.is_empty() {
            return other;
        }
        if other.is_empty() {
            return self;
        }
        Self::new(
            self.left.min(other.left),
            self.top.min(other.top),
            self.right.max(other.right),
            self.bottom.max(other.bottom),
        )
    }

    /// Memperbesar (atau memperkecil jika negatif) ke semua arah.
    #[must_use]
    pub const fn inflate(self, by: i32) -> Self {
        Self::new(
            self.left.saturating_sub(by),
            self.top.saturating_sub(by),
            self.right.saturating_add(by),
            self.bottom.saturating_add(by),
        )
    }

    /// Menggeser persegi.
    #[must_use]
    pub const fn offset(self, dx: i32, dy: i32) -> Self {
        Self::new(
            self.left.saturating_add(dx),
            self.top.saturating_add(dy),
            self.right.saturating_add(dx),
            self.bottom.saturating_add(dy),
        )
    }

    /// Menggeser (dan jika perlu mengecilkan) persegi agar muat di dalam `area`.
    ///
    /// Dipakai saat memulihkan posisi window setelah monitor dilepas.
    #[must_use]
    pub fn fit_inside(self, area: Self) -> Self {
        let width = to_i32(self.width().min(area.width()));
        let height = to_i32(self.height().min(area.height()));
        let left = self
            .left
            .clamp(area.left, area.right.saturating_sub(width).max(area.left));
        let top = self
            .top
            .clamp(area.top, area.bottom.saturating_sub(height).max(area.top));
        Self::new(
            left,
            top,
            left.saturating_add(width),
            top.saturating_add(height),
        )
    }

    /// Versi pecahan untuk digambar.
    #[must_use]
    pub fn to_f32(self) -> RectF {
        RectF::new(
            to_f32(self.left),
            to_f32(self.top),
            to_f32(self.right) - to_f32(self.left),
            to_f32(self.bottom) - to_f32(self.top),
        )
    }
}

/// Titik dengan koordinat pecahan.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PointF {
    /// Posisi horizontal.
    pub x: f32,
    /// Posisi vertikal.
    pub y: f32,
}

impl PointF {
    /// Membuat titik baru.
    #[must_use]
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

/// Ukuran dengan nilai pecahan.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct SizeF {
    /// Lebar.
    pub width: f32,
    /// Tinggi.
    pub height: f32,
}

impl SizeF {
    /// Membuat ukuran baru.
    #[must_use]
    pub const fn new(width: f32, height: f32) -> Self {
        Self { width, height }
    }
}

/// Persegi dengan koordinat pecahan.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct RectF {
    /// Sisi kiri.
    pub x: f32,
    /// Sisi atas.
    pub y: f32,
    /// Lebar.
    pub width: f32,
    /// Tinggi.
    pub height: f32,
}

impl RectF {
    /// Membuat persegi baru.
    #[must_use]
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// Persegi dari titik asal dan ukuran.
    #[must_use]
    pub const fn at(origin: PointF, size: SizeF) -> Self {
        Self::new(origin.x, origin.y, size.width, size.height)
    }

    /// Sisi kanan.
    #[must_use]
    pub fn right(self) -> f32 {
        self.x + self.width
    }

    /// Sisi bawah.
    #[must_use]
    pub fn bottom(self) -> f32 {
        self.y + self.height
    }

    /// Titik tengah.
    #[must_use]
    pub fn center(self) -> PointF {
        PointF::new(self.x + self.width / 2.0, self.y + self.height / 2.0)
    }

    /// Apakah titik berada di dalam persegi.
    #[must_use]
    pub fn contains(self, p: PointF) -> bool {
        p.x >= self.x && p.x < self.right() && p.y >= self.y && p.y < self.bottom()
    }

    /// Memperbesar (atau memperkecil jika negatif) ke semua arah.
    #[must_use]
    pub fn inflate(self, by: f32) -> Self {
        Self::new(
            self.x - by,
            self.y - by,
            self.width + by * 2.0,
            self.height + by * 2.0,
        )
    }
}

/// `u32` ke `i32`, dijepit di `i32::MAX`.
#[must_use]
pub fn to_i32(value: u32) -> i32 {
    i32::try_from(value).unwrap_or(i32::MAX)
}

/// Koordinat pixel ke `f32`. Eksak untuk semua ukuran layar (di bawah 2^24 pixel).
#[must_use]
#[allow(clippy::cast_precision_loss)]
pub const fn to_f32(value: i32) -> f32 {
    value as f32
}

/// Membulatkan ke pixel terdekat. NaN menjadi 0 dan nilai di luar jangkauan dijepit.
#[must_use]
#[allow(clippy::cast_possible_truncation)]
pub fn round(value: f32) -> i32 {
    value.round() as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spanning_includes_both_corners_in_any_direction() {
        let r = Rect::spanning(Point::new(10, 20), Point::new(4, 5));
        assert_eq!(r, Rect::new(4, 5, 11, 21));
        assert!(r.contains(Point::new(10, 20)));
        assert!(!r.contains(Point::new(11, 20)));
    }

    #[test]
    fn intersect_of_disjoint_rects_is_none() {
        let a = Rect::new(0, 0, 10, 10);
        assert_eq!(a.intersect(Rect::new(10, 0, 20, 10)), None);
        assert_eq!(
            a.intersect(Rect::new(5, 5, 20, 20)),
            Some(Rect::new(5, 5, 10, 10))
        );
    }

    #[test]
    fn inverted_rect_is_empty_not_negative() {
        let r = Rect::new(10, 10, 0, 0);
        assert!(r.is_empty());
        assert_eq!(r.width(), 0);
    }

    #[test]
    fn fit_inside_brings_offscreen_window_back() {
        let area = Rect::new(0, 0, 1920, 1040);
        let lost = Rect::new(4000, -900, 4800, -300);
        let r = lost.fit_inside(area);
        assert_eq!(r, Rect::new(1120, 0, 1920, 600));
    }

    #[test]
    fn fit_inside_shrinks_window_larger_than_monitor() {
        let area = Rect::new(0, 0, 800, 600);
        assert_eq!(Rect::new(-50, -50, 2000, 2000).fit_inside(area), area);
    }

    #[test]
    fn round_handles_extremes() {
        assert_eq!(round(f32::NAN), 0);
        assert_eq!(round(f32::INFINITY), i32::MAX);
        assert_eq!(round(-1.5), -2);
    }
}
