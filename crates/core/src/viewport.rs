//! Pemetaan antara koordinat gambar dan koordinat layar.

use crate::geometry::{Point, PointF, Rect, RectF, Size, round, to_f32, to_i32};

/// Letak gambar di dalam area tampil, dengan skala yang seragam.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Viewport {
    scale: f32,
    frame: Rect,
}

impl Viewport {
    /// Menengahkan gambar di `area` dan mengecilkannya jika tidak muat.
    ///
    /// Gambar tidak pernah diperbesar agar pixel screenshot tetap tajam.
    #[must_use]
    pub fn fit(image: Size, area: Rect) -> Self {
        let (image_w, image_h) = (to_f32(to_i32(image.width)), to_f32(to_i32(image.height)));
        let area_f = area.to_f32();
        let scale = (area_f.width / image_w.max(1.0)).min(area_f.height / image_h.max(1.0));
        let scale = scale.clamp(0.01, 1.0);
        let width = round(image_w * scale).max(1);
        let height = round(image_h * scale).max(1);
        let left = area.left + (to_i32(area.width()) - width) / 2;
        let top = area.top + (to_i32(area.height()) - height) / 2;
        Self {
            scale,
            frame: Rect::new(left, top, left + width, top + height),
        }
    }

    /// Skala gambar ke layar (maksimum 1).
    #[must_use]
    pub const fn scale(&self) -> f32 {
        self.scale
    }

    /// Area layar yang ditempati gambar.
    #[must_use]
    pub const fn frame(&self) -> Rect {
        self.frame
    }

    /// Titik layar ke koordinat gambar.
    #[must_use]
    pub fn to_image(&self, p: Point) -> PointF {
        PointF::new(
            to_f32(p.x - self.frame.left) / self.scale,
            to_f32(p.y - self.frame.top) / self.scale,
        )
    }

    /// Titik gambar ke koordinat layar.
    #[must_use]
    pub fn to_view(&self, p: PointF) -> PointF {
        PointF::new(
            p.x.mul_add(self.scale, to_f32(self.frame.left)),
            p.y.mul_add(self.scale, to_f32(self.frame.top)),
        )
    }

    /// Persegi gambar ke koordinat layar.
    #[must_use]
    pub fn rect_to_view(&self, r: RectF) -> RectF {
        let origin = self.to_view(PointF::new(r.x, r.y));
        RectF::new(
            origin.x,
            origin.y,
            r.width * self.scale,
            r.height * self.scale,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_image_is_centered_at_full_size() {
        let view = Viewport::fit(Size::new(100, 50), Rect::new(0, 0, 300, 250));
        assert!((view.scale() - 1.0).abs() < f32::EPSILON);
        assert_eq!(view.frame(), Rect::new(100, 100, 200, 150));
    }

    #[test]
    fn large_image_shrinks_to_fit() {
        let view = Viewport::fit(Size::new(4000, 1000), Rect::new(10, 10, 1010, 1010));
        assert_eq!(view.frame(), Rect::new(10, 385, 1010, 635));
    }

    #[test]
    fn mapping_round_trips() {
        let view = Viewport::fit(Size::new(3000, 2000), Rect::new(7, 13, 907, 713));
        let image = view.to_image(Point::new(321, 234));
        let back = view.to_view(image);
        assert!((back.x - 321.0).abs() < 0.01 && (back.y - 234.0).abs() < 0.01);
    }

    #[test]
    fn degenerate_area_does_not_divide_by_zero() {
        let view = Viewport::fit(Size::new(100, 100), Rect::new(0, 0, 0, 0));
        assert!(view.scale() > 0.0);
        assert!(view.to_image(Point::new(5, 5)).x.is_finite());
    }
}
